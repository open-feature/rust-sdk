/// Evaluation details.
mod details;
pub use details::ResolutionDetails;

/// Feature provider trait.
mod feature_provider;
#[cfg(feature = "test-util")]
pub use feature_provider::MockFeatureProvider;
pub use feature_provider::{FeatureProvider, ProviderMetadata, ProviderStatus};

/// The default no-op provider.
mod no_op_provider;
pub use no_op_provider::NoOpProvider;
