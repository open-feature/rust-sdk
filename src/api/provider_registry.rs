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
        let mut providers: HashMap<String, FeatureProviderWrapper> = HashMap::new();
        providers.insert(
            String::default(),
            FeatureProviderWrapper::new(NoOpProvider::default(), ProviderStatus::NotReady),
        );

        Self {
            global_evaluation_context: evaluation_context,
            providers: Arc::new(RwLock::new(providers)),
        }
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

        self.providers.write().await.insert(
            name.to_string(),
            FeatureProviderWrapper::new(provider, status),
        );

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

    pub async fn clear(&self) {
        self.providers.write().await.clear();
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
    use std::sync::Arc;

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

        // While `initialize` runs, the registry can be read and the previous provider is used.
        assert!(registry.providers.try_read().is_ok());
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
}
