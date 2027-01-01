/// Evaluation details.
mod details;
pub use details::ResolutionDetails;

/// Feature provider trait.
mod feature_provider;
pub use feature_provider::{
    FeatureProvider, MockFeatureProvider, ProviderMetadata, ProviderStatus,
};

/// The error returned by a failed provider initialization.
mod error;
pub use error::ProviderError;

/// The default no-op provider.
mod no_op_provider;
pub use no_op_provider::NoOpProvider;
