use std::collections::HashMap;
use std::fmt::{Display, Formatter};

use crate::{EvaluationError, EvaluationErrorCode};

use super::Value;

/// The result of evaluation.
pub type EvaluationResult<T> = Result<T, EvaluationError>;

// ============================================================
//  EvaluationDetails
// ============================================================

/// The result of the flag evaluation process, and made available in the detailed flag resolution
/// functions.
#[derive(Clone, Default, Debug)]
pub struct EvaluationDetails<T> {
    /// The flag key argument passed to the detailed flag evaluation method.
    pub flag_key: String,

    /// The value of evaluation result.
    pub value: T,

    /// The optional returned by the configured provider.
    pub reason: Option<EvaluationReason>,

    /// The optional variant returned by the configured provider.
    pub variant: Option<String>,

    /// The optional flag metadata returned by the configured provider.
    /// If the provider returns nothing, it is set to the default value.
    pub flag_metadata: FlagMetadata,

    /// The error code of the evaluation, if the evaluation failed.
    ///
    /// In cases of abnormal execution, this field MUST contain an error code (spec 1.4.8).
    /// In cases of normal execution, it is `None`.
    pub error_code: Option<EvaluationErrorCode>,

    /// The error message of the evaluation, if the evaluation failed.
    ///
    /// In cases of abnormal execution, this field MAY contain a string with additional details
    /// about the nature of the error (spec 1.4.13). In cases of normal execution, it is `None`.
    pub error_message: Option<String>,
}

impl<T> EvaluationDetails<T> {
    /// Creates a new `EvaluationDetails` instance for a failed evaluation, holding the supplied
    /// default value.
    ///
    /// The reason is [`EvaluationReason::Error`], and the error code and message are taken from
    /// `error` (spec 1.4.8, 1.4.9, 1.4.10, 1.4.13).
    pub fn error(flag_key: impl Into<String>, value: T, error: &EvaluationError) -> Self {
        Self {
            value,
            flag_key: flag_key.into(),
            reason: Some(EvaluationReason::Error),
            variant: None,
            flag_metadata: FlagMetadata::default(),
            error_code: Some(error.code.clone()),
            error_message: error.message.clone(),
        }
    }

    pub fn map_value<U>(self, map: impl FnOnce(T) -> U) -> EvaluationDetails<U> {
        EvaluationDetails {
            flag_key: self.flag_key,
            value: map(self.value),
            reason: self.reason,
            variant: self.variant,
            flag_metadata: self.flag_metadata,
            error_code: self.error_code,
            error_message: self.error_message,
        }
    }
}

impl<T> EvaluationDetails<T>
where
    T: Into<Value>,
{
    /// Convert the evaluation result of type `T` to `Value`.
    pub fn into_value(self) -> EvaluationDetails<Value> {
        self.map_value(Into::into)
    }
}

// ============================================================
//  EvaluationReason
// ============================================================

/// Reason for evaluation.
#[derive(Clone, Default, Eq, PartialEq, Debug)]
pub enum EvaluationReason {
    /// The resolved value is static (no dynamic evaluation).
    Static,

    /// The resolved value fell back to a pre-configured value (no dynamic evaluation occurred or
    /// dynamic evaluation yielded no result).
    Default,

    /// The resolved value was the result of a dynamic evaluation, such as a rule or specific
    /// user-targeting.
    TargetingMatch,

    /// The resolved value was the result of pseudorandom assignment.
    Split,

    /// The resolved value was retrieved from cache.
    Cached,

    /// The resolved value was the result of the flag being disabled in the management system.
    Disabled,

    /// The reason for the resolved value could not be determined.
    #[default]
    Unknown,

    /// The resolved value was the result of an error.
    Error,

    /// Other custom reason.
    Other(String),
}

impl Display for EvaluationReason {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let reason = match self {
            Self::Static => "STATIC",
            Self::Default => "DEFAULT",
            Self::TargetingMatch => "TARGETING_MATCH",
            Self::Split => "SPLIT",
            Self::Cached => "CACHED",
            Self::Disabled => "DISABLED",
            Self::Unknown => "UNKNOWN",
            Self::Error => "ERROR",
            Self::Other(reason) => reason.as_str(),
        };
        write!(f, "{reason}")
    }
}

// ============================================================
//  FlagMetadata
// ============================================================

/// A structure which supports definition of arbitrary properties, with keys of type string, and
/// values of type boolean, string, or number.
///
/// This structure is populated by a provider for use by an Application Author (via the Evaluation
/// API) or an Application Integrator (via hooks).
#[derive(Clone, Default, PartialEq, Debug)]
pub struct FlagMetadata {
    /// The fields of the metadata.
    pub values: HashMap<String, FlagMetadataValue>,
}

impl FlagMetadata {
    /// Append givne `key` and `value` to the fields of metadata.
    #[must_use]
    pub fn with_value(
        mut self,
        key: impl Into<String>,
        value: impl Into<FlagMetadataValue>,
    ) -> Self {
        self.add_value(key, value);
        self
    }

    /// Append givne `key` and `value` to the fields of metadata.
    pub fn add_value(&mut self, key: impl Into<String>, value: impl Into<FlagMetadataValue>) {
        self.values.insert(key.into(), value.into());
    }
}

// ============================================================
//  FlagMetadataValue
// ============================================================

/// Supported values of flag metadata fields.
#[derive(Clone, PartialEq, Debug)]
#[allow(missing_docs)]
pub enum FlagMetadataValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
}

impl From<bool> for FlagMetadataValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i8> for FlagMetadataValue {
    fn from(value: i8) -> Self {
        Self::Int(value.into())
    }
}

impl From<i16> for FlagMetadataValue {
    fn from(value: i16) -> Self {
        Self::Int(value.into())
    }
}

impl From<i32> for FlagMetadataValue {
    fn from(value: i32) -> Self {
        Self::Int(value.into())
    }
}

impl From<i64> for FlagMetadataValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<u8> for FlagMetadataValue {
    fn from(value: u8) -> Self {
        Self::Int(value.into())
    }
}

impl From<u16> for FlagMetadataValue {
    fn from(value: u16) -> Self {
        Self::Int(value.into())
    }
}

impl From<u32> for FlagMetadataValue {
    fn from(value: u32) -> Self {
        Self::Int(value.into())
    }
}

impl From<f32> for FlagMetadataValue {
    fn from(value: f32) -> Self {
        Self::Float(value.into())
    }
}

impl From<f64> for FlagMetadataValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<String> for FlagMetadataValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<&str> for FlagMetadataValue {
    fn from(value: &str) -> Self {
        Self::String(value.into())
    }
}
