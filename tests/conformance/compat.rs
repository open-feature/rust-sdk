//! Adapters between the step definitions in `main.rs` and the SDK's API.
//!
//! Where the SDK has no API for something a scenario checks, the adapter returns `None` or an
//! error, and the step fails with a message that names the missing API. Each function says
//! which API it stands in for.

use std::sync::{Arc, Mutex};

use open_feature::{
    provider::{
        FeatureProvider, ProviderError, ProviderMetadata, ProviderStatus, ResolutionDetails,
    },
    Client, EvaluationContext, EvaluationContextFieldValue, EvaluationDetails, EvaluationError,
    EvaluationErrorCode, EvaluationOptions, EvaluationResult, EventDetails, OpenFeature,
    ProviderEvent, ProviderEventEmitter, StructValue, Value,
};

use crate::provider::{FlagType, InMemoryFlags, Resolution};
use crate::Outcome;

// ------------------------------------------------------------
//  Values
// ------------------------------------------------------------

pub fn field_to_cel(value: &EvaluationContextFieldValue) -> Option<cel_interpreter::Value> {
    match value {
        EvaluationContextFieldValue::Bool(v) => Some((*v).into()),
        EvaluationContextFieldValue::Int(v) => Some((*v).into()),
        EvaluationContextFieldValue::Float(v) => Some((*v).into()),
        EvaluationContextFieldValue::String(v) => Some(v.clone().into()),
        EvaluationContextFieldValue::DateTime(_) | EvaluationContextFieldValue::Struct(_) => None,
    }
}

/// A null context value, if the SDK can represent one. `EvaluationContextFieldValue` has no null
/// variant.
pub fn null_field() -> Option<EvaluationContextFieldValue> {
    None
}

/// Convert with the SDK's own `serde_json` support, as a JSON-backed provider would.
pub fn json_to_value(json: &serde_json::Value) -> Result<Value, EvaluationError> {
    Value::try_from(json)
}

/// The SDK converts JSON into `Value` but not back, so the harness converts by hand.
pub fn value_to_json(value: &Value) -> serde_json::Value {
    match value {
        Value::Bool(v) => (*v).into(),
        Value::Int(v) => (*v).into(),
        Value::Float(v) => (*v).into(),
        Value::String(v) => v.clone().into(),
        Value::Array(v) => v.iter().map(value_to_json).collect(),
        Value::Struct(v) => v
            .fields
            .iter()
            .map(|(k, v)| (k.clone(), value_to_json(v)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
    }
}

/// Whether callers cannot change the flag metadata in evaluation details (spec 1.4.15.1).
/// `FlagMetadata::values` is a public `HashMap`, so they can.
pub fn flag_metadata_is_immutable() -> bool {
    false
}

/// The SDK has no `PROVIDER_FATAL` error code.
pub fn fatal_code() -> EvaluationErrorCode {
    EvaluationErrorCode::General("Provider in fatal state".into())
}

// ------------------------------------------------------------
//  Provider
// ------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Stable,
    NotReady,
    Error,
    Fatal,
    Stale,
}

pub struct ConformanceProvider {
    metadata: ProviderMetadata,
    flags: InMemoryFlags,
    mode: Mode,
    emitter: Arc<Mutex<Option<ProviderEventEmitter>>>,
}

impl ConformanceProvider {
    pub fn new(flags: InMemoryFlags, mode: Mode) -> Self {
        Self {
            metadata: ProviderMetadata::new(format!("conformance-{mode:?}")),
            flags,
            mode,
            emitter: Arc::default(),
        }
    }

    fn resolve<T>(
        &self,
        flag_key: &str,
        flag_type: FlagType,
        context: &EvaluationContext,
        convert: impl Fn(serde_json::Value) -> Option<T>,
    ) -> EvaluationResult<ResolutionDetails<T>> {
        let failure = |code: EvaluationErrorCode, message: &str| {
            Err(EvaluationError::builder()
                .code(code)
                .message(message)
                .build())
        };
        match self.mode {
            Mode::NotReady => {
                return failure(
                    EvaluationErrorCode::ProviderNotReady,
                    "Provider in not ready state",
                )
            }
            Mode::Error => {
                return failure(
                    EvaluationErrorCode::General("Provider in error state".into()),
                    "Provider in error state",
                )
            }
            Mode::Fatal => return failure(fatal_code(), "Provider in fatal state"),
            Mode::Stable | Mode::Stale => {}
        }

        let Resolution {
            value,
            variant,
            reason,
            metadata,
        } = self.flags.resolve(flag_key, flag_type, context)?;
        let value = convert(value).ok_or_else(|| {
            EvaluationError::builder()
                .code(EvaluationErrorCode::ParseError)
                .message("cannot convert flag value")
                .build()
        })?;

        Ok(ResolutionDetails {
            value,
            variant,
            reason: Some(reason),
            flag_metadata: metadata,
        })
    }
}

fn to_struct(json: serde_json::Value) -> Option<StructValue> {
    match json_to_value(&json).ok()? {
        Value::Struct(value) => Some(value),
        _ => None,
    }
}

#[open_feature::async_trait]
impl FeatureProvider for ConformanceProvider {
    async fn initialize(&mut self, _context: &EvaluationContext) -> Result<(), ProviderError> {
        let error = |code| {
            Err(ProviderError::builder()
                .code(code)
                .message(format!("Provider in {:?} state", self.mode))
                .build())
        };
        match self.mode {
            Mode::Error => error(EvaluationErrorCode::General("error".into())),
            Mode::Fatal => error(fatal_code()),
            _ => Ok(()),
        }
    }

    fn set_event_emitter(&mut self, emitter: ProviderEventEmitter) {
        *self.emitter.lock().unwrap() = Some(emitter);
    }

    fn metadata(&self) -> &ProviderMetadata {
        &self.metadata
    }

    async fn resolve_bool_value(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
    ) -> EvaluationResult<ResolutionDetails<bool>> {
        self.flags.wait_for_gate().await;
        self.resolve(flag_key, FlagType::Boolean, context, |v| v.as_bool())
    }
    async fn resolve_int_value(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
    ) -> EvaluationResult<ResolutionDetails<i64>> {
        self.flags.wait_for_gate().await;
        self.resolve(flag_key, FlagType::Integer, context, |v| v.as_i64())
    }
    async fn resolve_float_value(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
    ) -> EvaluationResult<ResolutionDetails<f64>> {
        self.flags.wait_for_gate().await;
        self.resolve(flag_key, FlagType::Float, context, |v| v.as_f64())
    }
    async fn resolve_string_value(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
    ) -> EvaluationResult<ResolutionDetails<String>> {
        self.flags.wait_for_gate().await;
        self.resolve(flag_key, FlagType::String, context, |v| {
            v.as_str().map(String::from)
        })
    }
    async fn resolve_struct_value(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
    ) -> EvaluationResult<ResolutionDetails<StructValue>> {
        self.flags.wait_for_gate().await;
        self.resolve(flag_key, FlagType::Object, context, to_struct)
    }
}

/// Register `provider` for `domain` ("" for the default provider).
///
/// A stale provider announces it with an event once it is registered.
pub async fn register(api: &mut OpenFeature, domain: &str, provider: ConformanceProvider) {
    let (emitter, mode) = (provider.emitter.clone(), provider.mode);

    if domain.is_empty() {
        api.set_provider(provider).await;
    } else {
        api.set_named_provider(domain, provider).await;
    }

    if mode == Mode::Stale {
        let emitter = emitter.lock().unwrap().clone().unwrap();
        emitter.emit(ProviderEvent::Stale, EventDetails::default());
    }
}

/// The status of the provider bound to `domain` ("" for the default provider). `Client` has no
/// status accessor, so this asks `OpenFeature`. The SDK has no FATAL status.
pub async fn provider_status(api: &OpenFeature, domain: &str) -> Option<String> {
    let status = if domain.is_empty() {
        api.provider_status().await
    } else {
        api.named_provider_status(domain).await?
    };
    Some(
        match status {
            ProviderStatus::NotReady => "NOT_READY",
            ProviderStatus::Ready => "READY",
            ProviderStatus::Error => "ERROR",
            ProviderStatus::STALE => "STALE",
        }
        .into(),
    )
}

// ------------------------------------------------------------
//  Evaluation
// ------------------------------------------------------------

/// The error code an `EvaluationDetails` carries, if the SDK has that field. Hooks receive
/// `EvaluationDetails`, which has no error code.
pub fn details_error_code(_details: &EvaluationDetails<Value>) -> Option<String> {
    None
}

fn outcome<T>(details: EvaluationDetails<T>, value: serde_json::Value) -> Outcome {
    Outcome {
        flag_key: details.flag_key,
        value,
        variant: details.variant,
        reason: details.reason.map(|r| r.to_string()),
        metadata: details.flag_metadata,
        ..Default::default()
    }
}

/// The `get_*_details` methods take no default and return `Err` on failure, without evaluation
/// details. The outcome keeps only the error, so steps that check the default value or the
/// `ERROR` reason fail and say so.
fn failed(error: EvaluationError) -> Outcome {
    Outcome {
        error_code: Some(error.code.to_string()),
        error: Some(match error.message {
            Some(message) if message != error.code.to_string() => {
                format!("{}: {message}", error.code)
            }
            _ => error.code.to_string(),
        }),
        ..Default::default()
    }
}

pub async fn evaluate(
    client: &Client,
    flag_type: FlagType,
    key: &str,
    context: Option<&EvaluationContext>,
    options: Option<&EvaluationOptions>,
) -> Outcome {
    match flag_type {
        FlagType::Boolean => match client.get_bool_details(key, context, options).await {
            Ok(d) => {
                let v = d.value.into();
                outcome(d, v)
            }
            Err(e) => failed(e),
        },
        FlagType::Integer => match client.get_int_details(key, context, options).await {
            Ok(d) => {
                let v = d.value.into();
                outcome(d, v)
            }
            Err(e) => failed(e),
        },
        FlagType::Float => match client.get_float_details(key, context, options).await {
            Ok(d) => {
                let v = d.value.into();
                outcome(d, v)
            }
            Err(e) => failed(e),
        },
        FlagType::String => match client.get_string_details(key, context, options).await {
            Ok(d) => {
                let v = d.value.clone().into();
                outcome(d, v)
            }
            Err(e) => failed(e),
        },
        FlagType::Object => {
            match client
                .get_struct_details::<StructValue>(key, context, options)
                .await
            {
                Ok(d) => {
                    let v = value_to_json(&Value::Struct(d.value.clone()));
                    outcome(d, v)
                }
                Err(e) => failed(e),
            }
        }
    }
}
