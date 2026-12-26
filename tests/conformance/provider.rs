//! An in-memory provider backed by the spec's `test-flags.json`, with CEL targeting.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use open_feature::{
    EvaluationContext, EvaluationError, EvaluationErrorCode, EvaluationReason, FlagMetadata,
};
use tokio::sync::Notify;

use crate::compat;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlagType {
    Boolean,
    String,
    Integer,
    Float,
    Object,
}

impl FlagType {
    pub fn parse(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "boolean" => Self::Boolean,
            "string" => Self::String,
            "integer" => Self::Integer,
            "float" => Self::Float,
            "object" => Self::Object,
            other => panic!("unknown flag type {other}"),
        }
    }

    fn accepts(self, value: &serde_json::Value) -> bool {
        match self {
            Self::Boolean => value.is_boolean(),
            Self::String => value.is_string(),
            Self::Integer => value.is_i64(),
            Self::Float => value.is_number(),
            Self::Object => value.is_object(),
        }
    }
}

#[derive(Debug, Clone)]
struct Flag {
    variants: serde_json::Map<String, serde_json::Value>,
    default_variant: Option<String>,
    context_evaluator: Option<String>,
    disabled: bool,
    metadata: Option<serde_json::Map<String, serde_json::Value>>,
}

/// What the provider resolved, as JSON, before conversion to the requested SDK type.
pub struct Resolution {
    pub value: serde_json::Value,
    pub variant: Option<String>,
    pub reason: EvaluationReason,
    pub metadata: Option<FlagMetadata>,
}

/// Holds a resolution open until another task releases it, to check that evaluation does not
/// block the thread it runs on.
#[derive(Debug, Clone, Default)]
pub struct Gate {
    pub started: Arc<Notify>,
    pub release: Arc<Notify>,
}

#[derive(Debug, Clone)]
pub struct InMemoryFlags {
    flags: Arc<HashMap<String, Flag>>,
    /// The merged context of the last evaluation, for the context-merging feature.
    pub seen_context: Arc<Mutex<Option<EvaluationContext>>>,
    /// Flag keys and contexts resolved before. Resolving one again returns the CACHED reason.
    resolved: Arc<Mutex<Vec<(String, EvaluationContext)>>>,
    /// When set, the next resolution waits for the gate to be released.
    pub gate: Arc<Mutex<Option<Gate>>>,
}

impl InMemoryFlags {
    pub fn load() -> Self {
        let dir = std::env::var("CONFORMANCE_FEATURES").unwrap_or_else(|_| {
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/conformance/features").to_string()
        });
        let path = std::path::Path::new(&dir).join("test-flags.json");
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let flags = json
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, flag)| {
                let flag = Flag {
                    variants: flag["variants"].as_object().cloned().unwrap_or_default(),
                    default_variant: flag
                        .get("defaultVariant")
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    context_evaluator: flag
                        .get("contextEvaluator")
                        .and_then(|v| v.as_str())
                        .map(String::from),
                    disabled: flag
                        .get("disabled")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    metadata: flag
                        .get("flagMetadata")
                        .and_then(|v| v.as_object())
                        .cloned(),
                };
                (key.clone(), flag)
            })
            .collect();

        Self {
            flags: Arc::new(flags),
            seen_context: Arc::default(),
            resolved: Arc::default(),
            gate: Arc::default(),
        }
    }

    /// Wait for the gate to be released, if one is set.
    pub async fn wait_for_gate(&self) {
        let gate = self.gate.lock().unwrap().take();
        if let Some(gate) = gate {
            gate.started.notify_one();
            gate.release.notified().await;
        }
    }

    pub fn resolve(
        &self,
        flag_key: &str,
        flag_type: FlagType,
        context: &EvaluationContext,
    ) -> Result<Resolution, EvaluationError> {
        *self.seen_context.lock().unwrap() = Some(context.clone());

        let flag = self.flags.get(flag_key).ok_or_else(|| {
            error(
                EvaluationErrorCode::FlagNotFound,
                format!("flag {flag_key} not found"),
            )
        })?;
        let metadata = flag.metadata.as_ref().map(to_metadata);

        if flag.disabled {
            // A disabled flag resolves to the caller's default, which `FeatureProvider` does not
            // receive. Fail instead of returning a value that could match the default by chance.
            return Err(error(
                EvaluationErrorCode::General("FeatureProvider receives no caller default".into()),
                format!("flag {flag_key} is disabled"),
            ));
        }

        let (variant, reason) = match &flag.context_evaluator {
            None => (flag.default_variant.clone(), EvaluationReason::Static),
            Some(expression) => match evaluate_cel(expression, context) {
                Some(variant) if flag.variants.contains_key(&variant) => {
                    (Some(variant), EvaluationReason::TargetingMatch)
                }
                _ => (flag.default_variant.clone(), EvaluationReason::Default),
            },
        };

        let variant = variant.ok_or_else(|| {
            error(
                EvaluationErrorCode::General("no default variant".into()),
                "no default variant",
            )
        })?;
        let value = flag.variants[&variant].clone();

        if !flag_type.accepts(&value) {
            return Err(error(
                EvaluationErrorCode::TypeMismatch,
                format!("flag {flag_key} is not a {flag_type:?}"),
            ));
        }

        let key = (flag_key.to_string(), context.clone());
        let mut resolved = self.resolved.lock().unwrap();
        let reason = if resolved.contains(&key) {
            EvaluationReason::Cached
        } else {
            resolved.push(key);
            reason
        };

        Ok(Resolution {
            value,
            variant: Some(variant),
            reason,
            metadata,
        })
    }
}

fn error(code: EvaluationErrorCode, message: impl Into<String>) -> EvaluationError {
    EvaluationError::builder()
        .code(code)
        .message(message.into())
        .build()
}

fn to_metadata(map: &serde_json::Map<String, serde_json::Value>) -> FlagMetadata {
    let mut metadata = FlagMetadata::default();
    for (key, value) in map {
        match value {
            serde_json::Value::Bool(v) => metadata.add_value(key, *v),
            serde_json::Value::String(v) => metadata.add_value(key, v.clone()),
            serde_json::Value::Number(v) if v.is_i64() => {
                metadata.add_value(key, v.as_i64().unwrap())
            }
            serde_json::Value::Number(v) => metadata.add_value(key, v.as_f64().unwrap()),
            _ => {}
        }
    }
    metadata
}

/// Evaluate a CEL expression over the context. `None` when the expression fails at runtime, for
/// example because it reads an attribute the context does not have.
fn evaluate_cel(expression: &str, context: &EvaluationContext) -> Option<String> {
    let program = cel_interpreter::Program::compile(expression)
        .unwrap_or_else(|e| panic!("invalid CEL in test-flags.json: {expression}: {e}"));
    let mut cel = cel_interpreter::Context::default();
    if let Some(key) = &context.targeting_key {
        cel.add_variable_from_value("targetingKey", key.clone());
    }
    for (key, value) in &context.custom_fields {
        if let Some(value) = compat::field_to_cel(value) {
            cel.add_variable_from_value(key.clone(), value);
        }
    }
    match program.execute(&cel).ok()? {
        cel_interpreter::Value::String(s) => Some(s.to_string()),
        _ => None,
    }
}
