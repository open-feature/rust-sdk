// ============================================================
//  ProviderError
// ============================================================

use std::error::Error as StdError;
use std::fmt::{Display, Formatter};
use typed_builder::TypedBuilder;

use crate::EvaluationErrorCode;

/// The error a provider returns when its initialization terminates abnormally.
#[derive(Clone, Eq, PartialEq, TypedBuilder, Debug)]
pub struct ProviderError {
    /// The error code describing why the provider is not ready.
    pub code: EvaluationErrorCode,

    /// The custom error message returned by the provider.
    #[builder(default, setter(strip_option, into))]
    pub message: Option<String>,
}

impl Display for ProviderError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self.message {
            Some(message) => write!(f, "{}: {message}", self.code),
            None => write!(f, "{}", self.code),
        }
    }
}

impl StdError for ProviderError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_includes_message() {
        let error = ProviderError::builder()
            .code(EvaluationErrorCode::ProviderNotReady)
            .message("connection refused")
            .build();

        assert_eq!(error.to_string(), "PROVIDER_NOT_READY: connection refused");
    }

    #[test]
    fn display_without_message() {
        let error = ProviderError::builder()
            .code(EvaluationErrorCode::ProviderNotReady)
            .build();

        assert_eq!(error.to_string(), "PROVIDER_NOT_READY");
    }
}
