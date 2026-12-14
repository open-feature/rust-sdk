// ============================================================
//  EvaluationError
// ============================================================

use std::error::Error as StdError;
use std::fmt::{Display, Formatter};
use typed_builder::TypedBuilder;

/// Struct representing error
#[derive(Clone, Eq, PartialEq, TypedBuilder, Debug)]
pub struct EvaluationError {
    /// The error code of abnormal evaluation.
    pub code: EvaluationErrorCode,

    /// The custom error message returned by the provider.
    #[builder(default, setter(strip_option, into))]
    pub message: Option<String>,
}

// ============================================================
//  EvaluationErrorCode
// ============================================================

/// An enumerated error code represented idiomatically in the implementation language.
#[derive(Clone, Eq, PartialEq, Debug)]
pub enum EvaluationErrorCode {
    /// The value was resolved before the provider was initialized.
    ProviderNotReady,

    /// The flag could not be found.
    FlagNotFound,

    /// An error was encountered parsing data, such as a flag configuration.
    ParseError,

    /// The type of the flag value does not match the expected type.
    TypeMismatch,

    /// The provider requires a targeting key and one was not provided in the evaluation context.
    TargetingKeyMissing,

    /// The evaluation context does not meet provider requirements.
    InvalidContext,

    /// The error was for a reason not enumerated above.
    ///
    /// The code renders as `GENERAL`, like the other codes, whatever the payload. Put the
    /// human-readable reason in [`EvaluationError::message`], which hooks and evaluation details
    /// report next to the code.
    General(String),
}

impl Display for EvaluationErrorCode {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let code = match self {
            Self::ProviderNotReady => "PROVIDER_NOT_READY",
            Self::FlagNotFound => "FLAG_NOT_FOUND",
            Self::ParseError => "PARSE_ERROR",
            Self::TypeMismatch => "TYPE_MISMATCH",
            Self::TargetingKeyMissing => "TARGETING_KEY_MISSING",
            Self::InvalidContext => "INVALID_CONTEXT",
            Self::General(_) => "GENERAL",
        };
        write!(f, "{code}")
    }
}

impl StdError for EvaluationErrorCode {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_render_as_spec_constants() {
        let codes = [
            (EvaluationErrorCode::ProviderNotReady, "PROVIDER_NOT_READY"),
            (EvaluationErrorCode::FlagNotFound, "FLAG_NOT_FOUND"),
            (EvaluationErrorCode::ParseError, "PARSE_ERROR"),
            (EvaluationErrorCode::TypeMismatch, "TYPE_MISMATCH"),
            (
                EvaluationErrorCode::TargetingKeyMissing,
                "TARGETING_KEY_MISSING",
            ),
            (EvaluationErrorCode::InvalidContext, "INVALID_CONTEXT"),
            (
                EvaluationErrorCode::General("connection reset".to_string()),
                "GENERAL",
            ),
        ];

        for (code, rendered) in codes {
            assert_eq!(code.to_string(), rendered);
        }
    }

    #[test]
    fn general_error_keeps_message_in_evaluation_error() {
        let error = EvaluationError::builder()
            .code(EvaluationErrorCode::General("connection reset".to_string()))
            .message("connection reset")
            .build();

        assert_eq!(error.code.to_string(), "GENERAL");
        assert_eq!(error.message.as_deref(), Some("connection reset"));
    }
}
