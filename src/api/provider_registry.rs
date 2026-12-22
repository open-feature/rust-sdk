use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock as StdRwLock};

use tokio::sync::RwLock;

use crate::provider::{FeatureProvider, NoOpProvider, ProviderError, ProviderStatus};

use super::events::{
    self, EventDetails, EventHandler, EventHandlerId, EventHandlers, ProviderEvent,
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
        Self {
            global_evaluation_context: evaluation_context,
            providers: Arc::new(RwLock::new(Self::default_providers())),
            handlers: EventHandlers::default(),
        }
    }

    /// The providers of a new registry: only the no-op default provider.
    fn default_providers() -> HashMap<String, FeatureProviderWrapper> {
        HashMap::from([(
            String::default(),
            FeatureProviderWrapper::new(
                NoOpProvider::default(),
                Arc::new(StdRwLock::new(ProviderStatus::NotReady)),
            ),
        )])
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
        let registration_id = next_registration_id();
        let emitter =
            ProviderEventEmitter::new(registration_id, status.clone(), self.handlers.clone());
        let registration = emitter.registration();
        provider.set_event_emitter(emitter.clone());
        let emits_lifecycle_events = provider.emits_lifecycle_events();

        let context = self.global_evaluation_context.get().await.clone();
        let result = provider.initialize(&context).await;

        // Legacy providers rely on the SDK to emit their lifecycle events (spec Appendix E). So do
        // providers that emitted no event that sets their status, such as those that do not
        // implement `initialize` (spec 2.8.5.1). The event is queued behind those the provider emitted.
        if !emits_lifecycle_events || !emitter.emitted_lifecycle_event() {
            let details = match &result {
                Ok(()) => EventDetails::default(),
                Err(error) => EventDetails {
                    message: error.message.clone(),
                    error_code: Some(error.code.clone()),
                    ..EventDetails::default()
                },
            };
            let event = match result {
                Ok(()) => ProviderEvent::Ready,
                Err(_) => ProviderEvent::Error,
            };
            emitter.emit(event, details);
        }

        let wrapper = FeatureProviderWrapper::new(provider, status.clone());
        let replaced = {
            let mut providers = self.providers.write().await;
            self.handlers
                .bind(name, registration_id, &wrapper.provider, status);
            providers.insert(name.to_string(), wrapper)
        };
        // Drop the replaced provider after releasing the lock, so that its `Drop` does not block
        // evaluations.
        drop(replaced);
        emitter.registered();
        drop(registration);

        result
    }

    /// Add an API-level handler. It runs at once for every registered provider that is already in
    /// the state `event` leads to.
    pub fn add_api_handler(&self, event: ProviderEvent, handler: EventHandler) -> EventHandlerId {
        events::add_api_handler(&self.handlers, event, handler)
    }

    /// Add a handler for the clients of `domain`. It runs at once if the provider these clients
    /// use is already in the state `event` leads to.
    pub fn add_client_handler(
        &self,
        domain: &str,
        event: ProviderEvent,
        handler: EventHandler,
    ) -> EventHandlerId {
        events::add_client_handler(&self.handlers, domain, event, handler)
    }

    /// Remove the API or client handler `id`.
    pub fn remove_handler(&self, id: EventHandlerId) {
        self.handlers.remove(id);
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
        let (old_providers, old_handlers) = {
            let mut providers = self.providers.write().await;
            (
                std::mem::replace(&mut *providers, Self::default_providers()),
                self.handlers.take(),
            )
        };
        // Drop the old providers and handlers after releasing the locks, so that their `Drop` does
        // not block evaluations and can use the API.
        drop(old_providers);
        drop(old_handlers);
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

/// Identifies a registration, so that a provider's emitter only reaches the clients bound to it.
fn next_registration_id() -> u64 {
    static NEXT_ID: AtomicU64 = AtomicU64::new(0);
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone)]
pub struct FeatureProviderWrapper {
    provider: Arc<dyn FeatureProvider>,
    status: Arc<StdRwLock<ProviderStatus>>,
}

impl FeatureProviderWrapper {
    pub fn new(provider: impl FeatureProvider, status: Arc<StdRwLock<ProviderStatus>>) -> Self {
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
        *self.status.read().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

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
            .await
            .unwrap();

        registry.clear().await;

        assert!(registry.get_named("probe").await.is_none());
        assert!(readable_on_drop.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn clear_drops_handlers_after_releasing_the_lock() {
        let registry = ProviderRegistry::default();
        let readable_on_drop = Arc::new(AtomicBool::new(false));
        let probe = DropProbe {
            inner: NoOpProvider::default(),
            providers: registry.providers.clone(),
            readable_on_drop: readable_on_drop.clone(),
        };
        registry.add_api_handler(
            ProviderEvent::Stale,
            Arc::new(move |_| {
                let _ = &probe;
            }),
        );

        registry.clear().await;

        assert!(readable_on_drop.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn replacing_a_provider_drops_it_after_releasing_the_lock() {
        let registry = ProviderRegistry::default();
        let readable_on_drop = Arc::new(AtomicBool::new(false));
        registry
            .set_default(DropProbe {
                inner: NoOpProvider::default(),
                providers: registry.providers.clone(),
                readable_on_drop: readable_on_drop.clone(),
            })
            .await
            .unwrap();

        registry.set_default(NoOpProvider::default()).await.unwrap();

        assert!(readable_on_drop.load(Ordering::SeqCst));
    }
}
