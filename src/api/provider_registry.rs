use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock as StdRwLock};

use tokio::sync::RwLock;

use crate::provider::{FeatureProvider, NoOpProvider, ProviderError, ProviderStatus};

use super::events::{
    run_handlers, status_matches, EventDetails, EventHandler, EventHandlers, ProviderEvent,
    ProviderEventEmitter,
};
use super::global_evaluation_context::GlobalEvaluationContext;

// ============================================================
//  ProviderRegistry
// ============================================================

#[derive(Clone)]
pub struct ProviderRegistry {
    global_evaluation_context: GlobalEvaluationContext,
    providers: Arc<RwLock<HashMap<String, FeatureProviderWrapper>>>,
    handlers: EventHandlers,
}

impl ProviderRegistry {
    pub fn new(evaluation_context: GlobalEvaluationContext) -> Self {
        let mut providers: HashMap<String, FeatureProviderWrapper> = HashMap::new();
        providers.insert(
            String::default(),
            FeatureProviderWrapper::new(
                NoOpProvider::default(),
                Arc::new(StdRwLock::new(ProviderStatus::NotReady)),
            ),
        );

        Self {
            global_evaluation_context: evaluation_context,
            providers: Arc::new(RwLock::new(providers)),
            handlers: EventHandlers::default(),
        }
    }

    pub async fn set_default<T: FeatureProvider>(&self, provider: T) -> Result<(), ProviderError> {
        self.set_named("", provider).await
    }

    /// Initialize `provider`, then bind it to `name` and run the handlers of the events it emitted
    /// meanwhile. For a provider that does not emit its own lifecycle events, also emit READY or
    /// ERROR from the result of `initialize`.
    ///
    /// No registry lock is held while `initialize` runs, so the provider currently bound to `name`
    /// keeps serving evaluations until the new one replaces it.
    pub async fn set_named<T: FeatureProvider>(
        &self,
        name: &str,
        mut provider: T,
    ) -> Result<(), ProviderError> {
        let status = Arc::new(StdRwLock::new(ProviderStatus::NotReady));
        let wrapper_id = next_wrapper_id();
        let emitter = ProviderEventEmitter::new(
            wrapper_id,
            status.clone(),
            self.providers.clone(),
            self.handlers.clone(),
        );
        provider.set_event_emitter(emitter.clone());
        let emits_lifecycle_events = provider.emits_lifecycle_events();

        let context = self.global_evaluation_context.get().await.clone();
        let result = provider.initialize(&context).await;

        let (event, details) = match &result {
            Ok(()) => (ProviderEvent::Ready, EventDetails::default()),
            Err(error) => (
                ProviderEvent::Error,
                EventDetails {
                    message: error.message.clone(),
                    error_code: Some(error.code.clone()),
                    ..EventDetails::default()
                },
            ),
        };

        self.providers.write().await.insert(
            name.to_string(),
            FeatureProviderWrapper::with_id(wrapper_id, provider, status),
        );
        emitter.registered().await;

        // Legacy providers rely on the SDK to emit their lifecycle events (spec Appendix E).
        if !emits_lifecycle_events {
            emitter.emit(event, details).await;
        }

        result
    }

    /// Add an API-level handler. It runs at once for every registered provider that is already in
    /// the state `event` leads to.
    pub async fn add_api_handler(&self, event: ProviderEvent, handler: EventHandler) {
        self.handlers.add_api_handler(event, handler.clone());

        let mut seen = Vec::new();
        let matching: Vec<EventDetails> = self
            .providers
            .read()
            .await
            .values()
            .filter(|provider| {
                let new = !seen.contains(&provider.id());
                seen.push(provider.id());
                new && status_matches(event, provider.status())
            })
            .map(FeatureProviderWrapper::event_details)
            .collect();

        for details in matching {
            run_handlers(std::slice::from_ref(&handler), &details);
        }
    }

    /// Add a handler for the clients of `domain`. It runs at once if the provider these clients
    /// use is already in the state `event` leads to.
    pub async fn add_client_handler(
        &self,
        domain: &str,
        event: ProviderEvent,
        handler: EventHandler,
    ) {
        self.handlers
            .add_client_handler(domain, event, handler.clone());

        let provider = self.get(domain).await;
        if status_matches(event, provider.status()) {
            run_handlers(&[handler], &provider.event_details());
        }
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

fn next_wrapper_id() -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct FeatureProviderWrapper {
    id: u64,
    provider: Arc<dyn FeatureProvider>,
    status: Arc<StdRwLock<ProviderStatus>>,
}

impl FeatureProviderWrapper {
    pub fn new(provider: impl FeatureProvider, status: Arc<StdRwLock<ProviderStatus>>) -> Self {
        Self::with_id(next_wrapper_id(), provider, status)
    }

    fn with_id(
        id: u64,
        provider: impl FeatureProvider,
        status: Arc<StdRwLock<ProviderStatus>>,
    ) -> Self {
        Self {
            id,
            provider: Arc::new(provider),
            status,
        }
    }

    pub fn get(&self) -> Arc<dyn FeatureProvider> {
        self.provider.clone()
    }

    /// Identifies this registration, so that a provider's emitter only reaches the clients bound
    /// to it.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The status the SDK recorded for this provider.
    pub fn status(&self) -> ProviderStatus {
        *self.status.read().unwrap()
    }

    fn event_details(&self) -> EventDetails {
        EventDetails {
            provider_name: self.provider.metadata().name.clone(),
            ..EventDetails::default()
        }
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
}
