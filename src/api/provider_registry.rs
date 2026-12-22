use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use crate::provider::{FeatureProvider, NoOpProvider, ProviderError, ProviderStatus};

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
            FeatureProviderWrapper::new(NoOpProvider::default(), ProviderStatus::NotReady),
        )])
    }

    pub async fn set_default<T: FeatureProvider>(&self, provider: T) -> Result<(), ProviderError> {
        self.set_named("", provider).await
    }

    /// Initialize `provider`, then bind it to `name` with the status the result implies.
    ///
    /// No registry lock is held while `initialize` runs, so the provider currently bound to `name`
    /// keeps serving evaluations until the new one replaces it.
    pub async fn set_named<T: FeatureProvider>(
        &self,
        name: &str,
        mut provider: T,
    ) -> Result<(), ProviderError> {
        let context = self.global_evaluation_context.get().await.clone();
        let result = provider.initialize(&context).await;

        // Until the SDK supports provider events, the status is inferred from `initialize`.
        let status = match &result {
            Ok(()) => ProviderStatus::Ready,
            Err(error) => {
                log::warn!(
                    "Provider \"{}\" failed to initialize: {error}",
                    provider.metadata().name
                );
                ProviderStatus::Error
            }
        };

        let old_provider = self.providers.write().await.insert(
            name.to_string(),
            FeatureProviderWrapper::new(provider, status),
        );
        // Drop the old provider after releasing the lock, so that its `Drop` does not block
        // evaluations.
        drop(old_provider);

        result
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
pub struct FeatureProviderWrapper {
    provider: Arc<dyn FeatureProvider>,
    status: ProviderStatus,
}

impl FeatureProviderWrapper {
    pub fn new(provider: impl FeatureProvider, status: ProviderStatus) -> Self {
        Self {
            provider: Arc::new(provider),
            status,
        }
    }

    pub fn get(&self) -> Arc<dyn FeatureProvider> {
        self.provider.clone()
    }

    /// The status the SDK recorded for this provider.
    pub fn status(&self) -> ProviderStatus {
        self.status
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    use tokio::sync::{oneshot, Notify};

    use super::*;
    use crate::{
        provider::{ProviderMetadata, ResolutionDetails},
        EvaluationContext, EvaluationResult, StructValue,
    };

    /// A provider whose `initialize` signals that it started, then waits to be released.
    struct SlowProvider {
        metadata: ProviderMetadata,
        started: Option<oneshot::Sender<()>>,
        release: Arc<Notify>,
    }

    #[async_trait::async_trait]
    impl FeatureProvider for SlowProvider {
        async fn initialize(&mut self, _context: &EvaluationContext) -> Result<(), ProviderError> {
            if let Some(started) = self.started.take() {
                let _ = started.send(());
            }
            self.release.notified().await;
            Ok(())
        }

        fn metadata(&self) -> &ProviderMetadata {
            &self.metadata
        }

        async fn resolve_bool_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<bool>> {
            unimplemented!()
        }

        async fn resolve_int_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<i64>> {
            unimplemented!()
        }

        async fn resolve_float_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<f64>> {
            unimplemented!()
        }

        async fn resolve_string_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<String>> {
            unimplemented!()
        }

        async fn resolve_struct_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &EvaluationContext,
        ) -> EvaluationResult<ResolutionDetails<StructValue>> {
            unimplemented!()
        }
    }

    #[tokio::test]
    async fn initialize_runs_without_holding_the_registry_lock() {
        let registry = ProviderRegistry::default();
        let (started, started_rx) = oneshot::channel();
        let release = Arc::new(Notify::new());

        let provider = SlowProvider {
            metadata: ProviderMetadata::new("slow"),
            started: Some(started),
            release: release.clone(),
        };

        let task = tokio::spawn({
            let registry = registry.clone();
            async move { registry.set_default(provider).await }
        });
        started_rx.await.unwrap();

        // While `initialize` runs, no registry lock is held and the previous provider is used.
        assert!(registry.providers.try_write().is_ok());
        assert_eq!(
            registry.get_default().await.get().metadata().name,
            "No-op Provider"
        );

        release.notify_one();
        task.await.unwrap().unwrap();

        let provider = registry.get_default().await;
        assert_eq!(provider.get().metadata().name, "slow");
        assert_eq!(provider.status(), ProviderStatus::Ready);
    }

    fn ready_provider(name: &'static str) -> crate::provider::MockFeatureProvider {
        let mut provider = crate::provider::MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| Ok(()));
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new(name));
        provider
    }

    fn slow_provider(name: &'static str) -> (SlowProvider, oneshot::Receiver<()>, Arc<Notify>) {
        let (started, started_rx) = oneshot::channel();
        let release = Arc::new(Notify::new());
        let provider = SlowProvider {
            metadata: ProviderMetadata::new(name),
            started: Some(started),
            release: release.clone(),
        };
        (provider, started_rx, release)
    }

    #[tokio::test]
    async fn replacing_named_provider_keeps_previous_one_during_initialize() {
        let registry = ProviderRegistry::default();
        registry
            .set_named("a", ready_provider("old"))
            .await
            .unwrap();

        let (provider, started, release) = slow_provider("new");
        let task = tokio::spawn({
            let registry = registry.clone();
            async move { registry.set_named("a", provider).await }
        });
        started.await.unwrap();

        // Clients bound to "a" keep using the previous named provider, not the default one.
        let provider = registry.get("a").await;
        assert_eq!(provider.get().metadata().name, "old");
        assert_eq!(provider.status(), ProviderStatus::Ready);

        release.notify_one();
        task.await.unwrap().unwrap();
        assert_eq!(registry.get("a").await.get().metadata().name, "new");
    }

    #[tokio::test]
    async fn failed_initialize_replaces_named_provider() {
        let registry = ProviderRegistry::default();
        registry
            .set_named("a", ready_provider("old"))
            .await
            .unwrap();

        let mut provider = crate::provider::MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {
            Err(ProviderError::builder()
                .code(crate::EvaluationErrorCode::ProviderNotReady)
                .build())
        });
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new("failing"));
        assert!(registry.set_named("a", provider).await.is_err());

        let provider = registry.get_named("a").await.unwrap();
        assert_eq!(provider.get().metadata().name, "failing");
        assert_eq!(provider.status(), ProviderStatus::Error);
    }

    #[tokio::test]
    async fn dropped_set_future_keeps_previous_provider() {
        let registry = ProviderRegistry::default();
        registry
            .set_named("a", ready_provider("old"))
            .await
            .unwrap();

        let (provider, started, _release) = slow_provider("never");
        let task = tokio::spawn({
            let registry = registry.clone();
            async move { registry.set_named("a", provider).await }
        });
        started.await.unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());

        let provider = registry.get_named("a").await.unwrap();
        assert_eq!(provider.get().metadata().name, "old");
        assert_eq!(provider.status(), ProviderStatus::Ready);
    }

    /// A logger that keeps every record, so tests can check what the SDK logged.
    struct CapturingLogger(std::sync::Mutex<Vec<(log::Level, String)>>);

    impl log::Log for CapturingLogger {
        fn enabled(&self, _metadata: &log::Metadata) -> bool {
            true
        }

        fn log(&self, record: &log::Record) {
            self.0
                .lock()
                .unwrap()
                .push((record.level(), record.args().to_string()));
        }

        fn flush(&self) {}
    }

    fn capturing_logger() -> &'static CapturingLogger {
        static LOGGER: std::sync::OnceLock<CapturingLogger> = std::sync::OnceLock::new();
        let logger = LOGGER.get_or_init(|| CapturingLogger(std::sync::Mutex::new(Vec::new())));
        if log::set_logger(logger).is_ok() {
            log::set_max_level(log::LevelFilter::Trace);
        }
        logger
    }

    #[tokio::test]
    async fn initialization_error_is_logged() {
        let logger = capturing_logger();

        let mut provider = crate::provider::MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {
            Err(ProviderError::builder()
                .code(crate::EvaluationErrorCode::ProviderNotReady)
                .message("connection refused")
                .build())
        });
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new("failing"));

        let registry = ProviderRegistry::default();
        assert!(registry.set_named("logged", provider).await.is_err());

        assert!(logger.0.lock().unwrap().contains(&(
            log::Level::Warn,
            "Provider \"failing\" failed to initialize: PROVIDER_NOT_READY: connection refused"
                .to_string()
        )));
    }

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

    fn drop_probe(registry: &ProviderRegistry) -> (DropProbe, Arc<AtomicBool>) {
        let readable_on_drop = Arc::new(AtomicBool::new(false));
        let probe = DropProbe {
            inner: NoOpProvider::default(),
            providers: registry.providers.clone(),
            readable_on_drop: readable_on_drop.clone(),
        };
        (probe, readable_on_drop)
    }

    #[tokio::test]
    async fn clear_drops_providers_after_releasing_the_lock() {
        let registry = ProviderRegistry::default();
        let (probe, readable_on_drop) = drop_probe(&registry);
        registry.set_named("probe", probe).await.unwrap();

        registry.clear().await;

        assert!(registry.get_named("probe").await.is_none());
        assert!(readable_on_drop.load(Ordering::SeqCst));
        assert_eq!(
            registry.get_default().await.status(),
            ProviderStatus::NotReady
        );
    }

    #[tokio::test]
    async fn replacing_a_provider_drops_it_after_releasing_the_lock() {
        let registry = ProviderRegistry::default();
        let (probe, readable_on_drop) = drop_probe(&registry);
        registry.set_named("probe", probe).await.unwrap();

        registry
            .set_named("probe", NoOpProvider::default())
            .await
            .unwrap();

        assert!(readable_on_drop.load(Ordering::SeqCst));
    }
}
