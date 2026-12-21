use std::sync::Arc;
use std::{borrow::Borrow, collections::HashMap};

use tokio::sync::RwLock;

use crate::provider::{FeatureProvider, NoOpProvider};

use super::global_evaluation_context::GlobalEvaluationContext;

// ============================================================
//  ProviderRegistry
// ============================================================

#[derive(Clone)]
pub struct ProviderRegistry {
    global_evaluation_context: GlobalEvaluationContext,
    providers: Arc<RwLock<HashMap<String, FeatureProviderWrapper>>>,
}

impl ProviderRegistry {
    pub fn new(evaluation_context: GlobalEvaluationContext) -> Self {
        Self {
            global_evaluation_context: evaluation_context,
            providers: Arc::new(RwLock::new(Self::default_providers())),
        }
    }

    /// The providers of a new registry: only the no-op default provider.
    fn default_providers() -> HashMap<String, FeatureProviderWrapper> {
        HashMap::from([(
            String::default(),
            FeatureProviderWrapper::new(NoOpProvider::default()),
        )])
    }

    pub async fn set_default<T: FeatureProvider>(&self, mut provider: T) {
        let mut map = self.providers.write().await;
        map.remove("");

        provider
            .initialize(self.global_evaluation_context.get().await.borrow())
            .await;

        map.insert(String::default(), FeatureProviderWrapper::new(provider));
    }

    pub async fn set_named<T: FeatureProvider>(&self, name: &str, mut provider: T) {
        // Drop the already registered provider if any.
        if self.get_named(name).await.is_some() {
            self.providers.write().await.remove(name);
        }

        provider
            .initialize(self.global_evaluation_context.get().await.borrow())
            .await;

        self.providers
            .write()
            .await
            .insert(name.to_string(), FeatureProviderWrapper::new(provider));
    }

    pub async fn get(&self, name: &str) -> FeatureProviderWrapper {
        match self.get_named(name).await {
            Some(provider) => provider,
            None => self.get_default().await,
        }
    }

    pub async fn get_default(&self) -> FeatureProviderWrapper {
        self.providers.read().await.get("").unwrap().clone()
    }

    pub async fn get_named(&self, name: &str) -> Option<FeatureProviderWrapper> {
        self.providers.read().await.get(name).cloned()
    }

    /// Remove every registered provider and restore the no-op default provider, so that
    /// evaluations after a shutdown keep working.
    pub async fn clear(&self) {
        let old_providers = std::mem::replace(
            &mut *self.providers.write().await,
            Self::default_providers(),
        );
        // Drop the old providers after releasing the lock, so that their `Drop` does not block
        // evaluations.
        drop(old_providers);
    }
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new(GlobalEvaluationContext::default())
    }
}

// ============================================================
//  FeatureProviderWrapper
// ============================================================

#[derive(Clone)]
pub struct FeatureProviderWrapper(Arc<dyn FeatureProvider>);

impl FeatureProviderWrapper {
    pub fn new(provider: impl FeatureProvider) -> Self {
        Self(Arc::new(provider))
    }

    pub fn get(&self) -> Arc<dyn FeatureProvider> {
        self.0.clone()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::{
        provider::{ProviderMetadata, ResolutionDetails},
        EvaluationContext, EvaluationResult, StructValue,
    };

    /// Records whether the registry could be read while this provider was dropped.
    struct DropProbe {
        inner: NoOpProvider,
        providers: Arc<RwLock<HashMap<String, FeatureProviderWrapper>>>,
        readable_on_drop: Arc<AtomicBool>,
    }

    impl Drop for DropProbe {
        fn drop(&mut self) {
            self.readable_on_drop
                .store(self.providers.try_read().is_ok(), Ordering::SeqCst);
        }
    }

    #[async_trait::async_trait]
    impl FeatureProvider for DropProbe {
        fn metadata(&self) -> &ProviderMetadata {
            self.inner.metadata()
        }

        async fn resolve_bool_value(
            &self,
            flag_key: &str,
            context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<bool>> {
            self.inner.resolve_bool_value(flag_key, context).await
        }

        async fn resolve_int_value(
            &self,
            flag_key: &str,
            context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<i64>> {
            self.inner.resolve_int_value(flag_key, context).await
        }

        async fn resolve_float_value(
            &self,
            flag_key: &str,
            context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<f64>> {
            self.inner.resolve_float_value(flag_key, context).await
        }

        async fn resolve_string_value(
            &self,
            flag_key: &str,
            context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<String>> {
            self.inner.resolve_string_value(flag_key, context).await
        }

        async fn resolve_struct_value(
            &self,
            flag_key: &str,
            context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<StructValue>> {
            self.inner.resolve_struct_value(flag_key, context).await
        }
    }

    #[tokio::test]
    async fn clear_drops_providers_after_releasing_the_lock() {
        let registry = ProviderRegistry::default();
        let readable_on_drop = Arc::new(AtomicBool::new(false));
        registry
            .set_named(
                "probe",
                DropProbe {
                    inner: NoOpProvider::default(),
                    providers: registry.providers.clone(),
                    readable_on_drop: readable_on_drop.clone(),
                },
            )
            .await;

        registry.clear().await;

        assert!(registry.get_named("probe").await.is_none());
        assert!(readable_on_drop.load(Ordering::SeqCst));
    }
}
