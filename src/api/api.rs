use std::sync::{Arc, OnceLock};

use tokio::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::{
    provider::{FeatureProvider, ProviderError, ProviderMetadata, ProviderStatus},
    Client, EvaluationContext, EventDetails, EventHandlerId, Hook, HookWrapper, ProviderEvent,
};

use super::{
    global_evaluation_context::GlobalEvaluationContext, global_hooks::GlobalHooks,
    provider_registry::ProviderRegistry,
};

/// The singleton instance of [`OpenFeature`] struct.
/// The client should always use this instance to access OpenFeature APIs.
static SINGLETON: OnceLock<RwLock<OpenFeature>> = OnceLock::new();

fn get_singleton() -> &'static RwLock<OpenFeature> {
    SINGLETON.get_or_init(|| RwLock::new(OpenFeature::default()))
}

/// THE struct of the OpenFeature API.
/// Access it via [`OpenFeature::singleton()`] or [`OpenFeature::singleton_mut()`].
#[derive(Default)]
pub struct OpenFeature {
    evaluation_context: GlobalEvaluationContext,
    hooks: GlobalHooks,

    provider_registry: ProviderRegistry,
}

impl OpenFeature {
    /// Get the singleton of [`OpenFeature`].
    pub async fn singleton() -> RwLockReadGuard<'static, Self> {
        get_singleton().read().await
    }

    /// Get a mutable singleton of [`OpenFeature`].
    pub async fn singleton_mut() -> RwLockWriteGuard<'static, Self> {
        get_singleton().write().await
    }

    /// Set the global evaluation context.
    pub async fn set_evaluation_context(&mut self, evaluation_context: EvaluationContext) {
        let mut context = self.evaluation_context.get_mut().await;

        context.targeting_key = evaluation_context.targeting_key;
        context.custom_fields = evaluation_context.custom_fields;
    }

    /// Set the default provider.
    ///
    /// The provider's `initialize` function runs first, and the current default provider keeps
    /// serving evaluations until it returns. If initialization fails, the provider is still set.
    /// The call returns once the handlers of the provider's initialization events have run. Use
    /// [`Self::set_provider_and_wait`] to get the initialization error.
    pub async fn set_provider<T: FeatureProvider>(&mut self, provider: T) {
        let _ = self.provider_registry.set_default(provider).await;
    }

    /// Set the default provider and return the result of its `initialize` function.
    ///
    /// The provider is set whatever the result. Its status is READY on success and ERROR on
    /// failure, unless the provider emits its own lifecycle events, which then set it (see
    /// [`FeatureProvider::emits_lifecycle_events`]).
    pub async fn set_provider_and_wait<T: FeatureProvider>(
        &mut self,
        provider: T,
    ) -> Result<(), ProviderError> {
        self.provider_registry.set_default(provider).await
    }

    /// Bind the given `provider` to the corresponding `name`.
    ///
    /// Initialization works as for [`Self::set_provider`].
    pub async fn set_named_provider<T: FeatureProvider>(&mut self, name: &str, provider: T) {
        let _ = self.provider_registry.set_named(name, provider).await;
    }

    /// Bind the given `provider` to the corresponding `name` and return the result of its
    /// `initialize` function.
    ///
    /// Initialization works as for [`Self::set_provider_and_wait`].
    pub async fn set_named_provider_and_wait<T: FeatureProvider>(
        &mut self,
        name: &str,
        provider: T,
    ) -> Result<(), ProviderError> {
        self.provider_registry.set_named(name, provider).await
    }

    /// Add a new hook to the global list of hooks.
    pub async fn add_hook<T: Hook>(&mut self, hook: T) {
        let mut lock = self.hooks.get_mut().await;
        lock.push(HookWrapper::new(hook));
    }

    /// Return the metadata of default (unnamed) provider.
    pub async fn provider_metadata(&self) -> ProviderMetadata {
        self.provider_registry
            .get_default()
            .await
            .get()
            .metadata()
            .clone()
    }

    /// Return the metadata of named provider (a provider bound to clients with this name).
    pub async fn named_provider_metadata(&self, name: &str) -> Option<ProviderMetadata> {
        self.provider_registry
            .get_named(name)
            .await
            .map(|provider| provider.get().metadata().clone())
    }

    /// Add a handler for `event`, emitted by any provider, and return its id for
    /// [`Self::remove_handler`].
    ///
    /// The handler also runs at once for every registered provider that is already in the state
    /// `event` leads to, such as READY. Handlers persist across provider changes.
    ///
    /// Handlers run on the thread that emits the event, or on the one already processing that
    /// provider's earlier events, and may run while the caller of `set_provider` holds
    /// [`Self::singleton_mut`]. Keep them short, and spawn heavy work and any work that needs the
    /// API. A panicking handler does not stop the others. A handler that captures a
    /// [`Client`] keeps this API's providers alive until [`Self::shutdown`].
    pub fn add_handler<F>(&self, event: ProviderEvent, handler: F) -> EventHandlerId
    where
        F: Fn(&EventDetails) + Send + Sync + 'static,
    {
        self.provider_registry
            .add_api_handler(event, Arc::new(handler))
    }

    /// Remove a handler added by [`Self::add_handler`] or [`Client::add_handler`]. An event that
    /// was already being processed may still run it once.
    pub fn remove_handler(&self, id: EventHandlerId) {
        self.provider_registry.remove_handler(id);
    }

    /// Return the status of the default (unnamed) provider.
    pub async fn provider_status(&self) -> ProviderStatus {
        self.provider_registry.get_default().await.status()
    }

    /// Return the status of the named provider, if a provider is bound to this name.
    pub async fn named_provider_status(&self, name: &str) -> Option<ProviderStatus> {
        self.provider_registry
            .get_named(name)
            .await
            .map(|provider| provider.status())
    }

    /// Create a new client with default name.
    pub fn create_client(&self) -> Client {
        Client::new(
            String::default(),
            self.evaluation_context.clone(),
            self.hooks.clone(),
            self.provider_registry.clone(),
        )
    }

    /// Create a new client with specific `name`.
    /// It will use the provider bound to this name, if any.
    pub fn create_named_client(&self, name: &str) -> Client {
        Client::new(
            name.to_string(),
            self.evaluation_context.clone(),
            self.hooks.clone(),
            self.provider_registry.clone(),
        )
    }

    /// Removes all the registered providers and restores the no-op default provider, and removes
    /// the global hooks and evaluation context.
    ///
    /// Clients created before the shutdown keep working and resolve flags with the no-op provider.
    pub async fn shutdown(&mut self) {
        self.provider_registry.clear().await;
        // Take the old hooks and context out under the locks and drop them after releasing the
        // locks, so that their `Drop` can still evaluate flags.
        let hooks = std::mem::take(&mut *self.hooks.get_mut().await);
        let evaluation_context = std::mem::take(&mut *self.evaluation_context.get_mut().await);
        drop(hooks);
        drop(evaluation_context);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        provider::{MockFeatureProvider, NoOpProvider, ResolutionDetails},
        EvaluationContextFieldValue, EvaluationDetails, EvaluationError, EvaluationErrorCode,
        HookContext, HookHints, MockHook, Value,
    };
    use mockall::predicate;
    use spec::spec;

    #[spec(
        number = "1.1.1",
        text = "The API, and any state it maintains SHOULD exist as a global singleton, even in cases wherein multiple versions of the API are present at runtime."
    )]
    #[tokio::test]
    async fn singleton_multi_thread() {
        let reader1 = tokio::spawn(async move {
            let _ = OpenFeature::singleton().await.provider_metadata();
        });

        let writer = tokio::spawn(async move {
            OpenFeature::singleton_mut()
                .await
                .set_provider(NoOpProvider::default())
                .await;
        });

        let reader2 = tokio::spawn(async move {
            let _ = OpenFeature::singleton().await.provider_metadata();
        });

        let _ = (reader1.await, reader2.await, writer.await);

        assert_eq!(
            "No-op Provider",
            OpenFeature::singleton()
                .await
                .provider_metadata()
                .await
                .name
        );
    }

    #[spec(
        number = "1.1.2.1",
        text = "The API MUST define a provider mutator, a function to set the default provider, which accepts an API-conformant provider implementation."
    )]
    #[tokio::test]
    async fn set_provider() {
        let mut api = OpenFeature::default();
        let client = api.create_client();

        assert!(client.get_int_value("some-key", None, None).await.is_err());

        // Set the new provider and ensure the value comes from it.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(200)));

        api.set_provider(provider).await;

        assert_eq!(
            client.get_int_value("some-key", None, None).await.unwrap(),
            200
        );
    }

    #[spec(
        number = "1.1.2.2",
        text = "The provider mutator function MUST invoke the initialize function on the newly registered provider before using it to resolve flag values."
    )]
    #[tokio::test]
    async fn set_provider_invoke_initialize() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(())).once();

        let mut api = OpenFeature::default();
        api.set_provider(provider).await;
    }

    #[spec(
        number = "1.1.2.3",
        text = "The provider mutator function MUST invoke the shutdown function on the previously registered provider once it's no longer being used to resolve flag values."
    )]
    #[test]
    fn invoke_shutdown_on_old_provider_checked_by_type_system() {}

    #[spec(
        number = "1.1.3",
        text = "The API MUST provide a function to bind a given provider to one or more client names. If the client-name already has a bound provider, it is overwritten with the new mapping."
    )]
    #[tokio::test]
    async fn set_named_provider() {
        let mut api = OpenFeature::default();

        // Ensure the No-op provider is used.
        let client = api.create_named_client("test");
        assert!(client.get_int_value("", None, None).await.is_err());

        // Bind provider to the same name.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(30)));
        api.set_named_provider("test", provider).await;

        // Ensure the new provider is used for existing clients.
        assert_eq!(client.get_int_value("", None, None).await, Ok(30));

        // Create a new client and ensure new provider is used.
        let new_client = api.create_named_client("test");
        assert_eq!(new_client.get_int_value("", None, None).await, Ok(30));
    }

    #[spec(
        number = "1.1.5",
        text = "The API MUST provide a function for retrieving the metadata field of the configured provider."
    )]
    #[tokio::test]
    async fn provider_metadata() {
        let mut api = OpenFeature::default();
        api.set_provider(NoOpProvider::default()).await;
        api.set_named_provider("test", NoOpProvider::default())
            .await;

        assert_eq!(api.provider_metadata().await.name, "No-op Provider");
        assert_eq!(
            api.named_provider_metadata("test").await.unwrap().name,
            "No-op Provider"
        );
        assert!(api.named_provider_metadata("invalid").await.is_none());
    }

    #[spec(
        number = "1.1.6",
        text = "The API MUST provide a function for creating a client which accepts the following options:
        * name (optional): A logical string identifier for the client."
    )]
    #[tokio::test]
    async fn get_client() {
        let mut api = OpenFeature::default();

        let mut default_provider = MockFeatureProvider::new();
        default_provider.expect_set_event_emitter().return_const(());
        default_provider
            .expect_emits_lifecycle_events()
            .return_const(false);
        default_provider.expect_initialize().returning(|_| Ok(()));
        default_provider.expect_hooks().return_const(vec![]);
        default_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        default_provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(100)));

        let mut named_provider = MockFeatureProvider::new();
        named_provider.expect_set_event_emitter().return_const(());
        named_provider
            .expect_emits_lifecycle_events()
            .return_const(false);
        named_provider.expect_initialize().returning(|_| Ok(()));
        named_provider.expect_hooks().return_const(vec![]);
        named_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        named_provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(200)));

        api.set_provider(default_provider).await;
        api.set_named_provider("test", named_provider).await;

        let client = api.create_client();
        assert_eq!(client.get_int_value("key", None, None).await.unwrap(), 100);

        let client = api.create_named_client("test");
        assert_eq!(client.get_int_value("key", None, None).await.unwrap(), 200);

        let client = api.create_named_client("another");
        assert_eq!(client.get_int_value("test", None, None).await.unwrap(), 100);
    }

    #[spec(
        number = "1.1.7",
        text = "The client creation function MUST NOT throw, or otherwise abnormally terminate."
    )]
    #[test]
    fn get_client_not_throw_checked_by_type_system() {}

    #[spec(
        number = "1.1.2.4",
        text = "The API SHOULD provide functions to set a provider and wait for initialize to terminate and its resulting lifecycle event to be processed."
    )]
    #[tokio::test]
    async fn set_provider_and_wait() {
        let mut api = OpenFeature::default();
        assert_eq!(api.provider_status().await, ProviderStatus::NotReady);

        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        assert_eq!(api.set_provider_and_wait(provider).await, Ok(()));
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);

        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        assert_eq!(
            api.set_named_provider_and_wait("named", provider).await,
            Ok(())
        );
        assert_eq!(
            api.named_provider_status("named").await,
            Some(ProviderStatus::Ready)
        );
        assert_eq!(api.named_provider_status("unknown").await, None);
    }

    #[spec(
        number = "2.4.2.1",
        text = "If the provider's initialize function fails to render the provider ready to evaluate flags, it SHOULD abnormally terminate."
    )]
    #[tokio::test]
    async fn set_provider_and_wait_returns_initialization_error() {
        let error = ProviderError::builder()
            .code(EvaluationErrorCode::ProviderNotReady)
            .message("no configuration")
            .build();

        let mut api = OpenFeature::default();

        let mut provider = MockFeatureProvider::new();
        let returned = error.clone();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider
            .expect_initialize()
            .returning(move |_| Err(returned.clone()));
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new("failing"));
        assert_eq!(
            api.set_provider_and_wait(provider).await,
            Err(error.clone())
        );

        // The provider is set with an ERROR status.
        assert_eq!(api.provider_metadata().await.name, "failing");
        assert_eq!(api.provider_status().await, ProviderStatus::Error);

        let mut provider = MockFeatureProvider::new();
        let returned = error.clone();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider
            .expect_initialize()
            .returning(move |_| Err(returned.clone()));
        assert_eq!(
            api.set_named_provider_and_wait("named", provider).await,
            Err(error)
        );
        assert_eq!(
            api.named_provider_status("named").await,
            Some(ProviderStatus::Error)
        );
    }

    #[tokio::test]
    async fn set_provider_records_initialization_error() {
        let mut api = OpenFeature::default();

        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| {
            Err(ProviderError::builder()
                .code(EvaluationErrorCode::ProviderNotReady)
                .build())
        });
        api.set_provider(provider).await;

        assert_eq!(api.provider_status().await, ProviderStatus::Error);
    }

    #[spec(
        number = "1.6.1",
        text = "The API MUST define a shutdown function which, when called, must call the respective shutdown function on the active provider."
    )]
    #[tokio::test]
    async fn shutdown() {
        let mut api = OpenFeature::default();
        api.set_provider(NoOpProvider::default()).await;

        api.shutdown().await;
    }

    #[spec(
        number = "1.6.2",
        text = "The API's shutdown function MUST reset all state of the API, removing all hooks, event handlers, evaluation context, transaction context propagators, and providers."
    )]
    #[tokio::test]
    async fn evaluate_after_shutdown() {
        let mut api = OpenFeature::default();

        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(100)));
        api.set_provider(provider).await;
        api.set_named_provider("named", NoOpProvider::default())
            .await;

        let client = api.create_client();
        let named_client = api.create_named_client("named");
        assert_eq!(client.get_int_value("key", None, None).await, Ok(100));

        api.shutdown().await;

        // Evaluations fall back to the no-op provider instead of panicking.
        for client in [&client, &named_client, &api.create_client()] {
            assert_eq!(
                client
                    .get_int_value("key", None, None)
                    .await
                    .unwrap_err()
                    .code,
                EvaluationErrorCode::ProviderNotReady
            );
        }
        assert_eq!(api.provider_metadata().await.name, "No-op Provider");
        assert!(api.named_provider_metadata("named").await.is_none());

        // A provider registered after the shutdown replaces the no-op default.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(200)));
        api.set_provider(provider).await;
        assert_eq!(client.get_int_value("key", None, None).await, Ok(200));

        // Shutting down again is safe.
        api.shutdown().await;
        api.shutdown().await;
        assert_eq!(api.provider_metadata().await.name, "No-op Provider");
    }

    #[spec(
        number = "1.6.2",
        text = "The API's shutdown function MUST reset all state of the API, removing all hooks, event handlers, evaluation context, transaction context propagators, and providers."
    )]
    #[tokio::test]
    async fn shutdown_resets_hooks_and_evaluation_context() {
        let mut api = OpenFeature::default();

        let mut hook = MockHook::new();
        hook.expect_before().never();
        hook.expect_after().never();
        hook.expect_error().never();
        hook.expect_finally().never();
        api.add_hook(hook).await;
        api.set_evaluation_context(
            EvaluationContext::default()
                .with_targeting_key("user")
                .with_custom_field("key", "value"),
        )
        .await;
        let client = api.create_client();

        api.shutdown().await;

        // The provider sees an empty context, and the removed hook is not called.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_int_value()
            .withf(|_, context| *context == EvaluationContext::default())
            .return_const(Ok(ResolutionDetails::new(100)));
        api.set_provider(provider).await;

        // Clients created before and after the shutdown share the reset state.
        for client in [&client, &api.create_client()] {
            assert_eq!(client.get_int_value("key", None, None).await, Ok(100));
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn shutdown_drops_hooks_and_context_after_releasing_the_locks() {
        use std::sync::atomic::{AtomicBool, Ordering};

        /// Records whether the global hooks and context could be read while it was dropped.
        struct DropProbe {
            hooks: GlobalHooks,
            evaluation_context: GlobalEvaluationContext,
            readable_on_drop: Arc<AtomicBool>,
        }

        impl Drop for DropProbe {
            fn drop(&mut self) {
                let readable = tokio::task::block_in_place(|| {
                    tokio::runtime::Handle::current().block_on(async {
                        tokio::time::timeout(std::time::Duration::from_millis(100), async {
                            drop(self.hooks.get().await);
                            drop(self.evaluation_context.get().await);
                        })
                        .await
                        .is_ok()
                    })
                });
                self.readable_on_drop.store(readable, Ordering::SeqCst);
            }
        }

        #[async_trait::async_trait]
        impl Hook for DropProbe {
            async fn before<'a>(
                &self,
                _context: &HookContext<'a>,
                _hints: Option<&'a HookHints>,
            ) -> Result<Option<EvaluationContext>, EvaluationError> {
                Ok(None)
            }

            async fn after<'a>(
                &self,
                _context: &HookContext<'a>,
                _details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) -> Result<(), EvaluationError> {
                Ok(())
            }

            async fn error<'a>(
                &self,
                _context: &HookContext<'a>,
                _error: &EvaluationError,
                _hints: Option<&'a HookHints>,
            ) {
            }

            async fn finally<'a>(
                &self,
                _context: &HookContext<'a>,
                _details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) {
            }
        }

        let mut api = OpenFeature::default();
        let hook_readable = Arc::new(AtomicBool::new(false));
        let context_readable = Arc::new(AtomicBool::new(false));
        api.add_hook(DropProbe {
            hooks: api.hooks.clone(),
            evaluation_context: api.evaluation_context.clone(),
            readable_on_drop: hook_readable.clone(),
        })
        .await;
        let probe = Arc::new(DropProbe {
            hooks: api.hooks.clone(),
            evaluation_context: api.evaluation_context.clone(),
            readable_on_drop: context_readable.clone(),
        });
        api.set_evaluation_context(EvaluationContext::default().with_custom_field("probe", probe))
            .await;

        api.shutdown().await;

        assert!(hook_readable.load(Ordering::SeqCst));
        assert!(context_readable.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn shutdown_from_hook_during_evaluation() {
        struct ShutdownHook(Arc<RwLock<OpenFeature>>);

        #[async_trait::async_trait]
        impl Hook for ShutdownHook {
            async fn before<'a>(
                &self,
                _context: &HookContext<'a>,
                _hints: Option<&'a HookHints>,
            ) -> Result<Option<EvaluationContext>, EvaluationError> {
                self.0.write().await.shutdown().await;
                Ok(None)
            }

            async fn after<'a>(
                &self,
                _context: &HookContext<'a>,
                _details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) -> Result<(), EvaluationError> {
                Ok(())
            }

            async fn error<'a>(
                &self,
                _context: &HookContext<'a>,
                _error: &EvaluationError,
                _hints: Option<&'a HookHints>,
            ) {
            }

            async fn finally<'a>(
                &self,
                _context: &HookContext<'a>,
                _details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) {
            }
        }

        let api = Arc::new(RwLock::new(OpenFeature::default()));
        let client = api
            .read()
            .await
            .create_client()
            .with_hook(ShutdownHook(api.clone()));

        // The evaluation holds no API lock, so the hook can shut the API down.
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            client.get_int_value("key", None, None),
        )
        .await
        .expect("shutdown from a hook must not deadlock");
        assert_eq!(
            result.unwrap_err().code,
            EvaluationErrorCode::ProviderNotReady
        );
    }

    #[spec(
        number = "3.2.1.1",
        text = "The API, Client and invocation MUST have a method for supplying evaluation context."
    )]
    #[spec(
        number = "3.2.3",
        text = "Evaluation context MUST be merged in the order: API (global; lowest precedence) -> client -> invocation -> before hooks (highest precedence), with duplicate values being overwritten."
    )]
    #[tokio::test]
    async fn evaluation_context() {
        // Setup expectations for different evaluation contexts.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        provider
            .expect_resolve_int_value()
            .with(
                predicate::eq("flag"),
                predicate::eq(
                    EvaluationContext::default()
                        .with_targeting_key("global_targeting_key")
                        .with_custom_field("key", "global_value"),
                ),
            )
            .return_const(Ok(ResolutionDetails::new(100)));

        provider
            .expect_resolve_int_value()
            .with(
                predicate::eq("flag"),
                predicate::eq(
                    EvaluationContext::default()
                        .with_targeting_key("client_targeting_key")
                        .with_custom_field("key", "client_value"),
                ),
            )
            .return_const(Ok(ResolutionDetails::new(200)));

        provider
            .expect_resolve_int_value()
            .with(
                predicate::eq("flag"),
                predicate::eq(
                    EvaluationContext::default()
                        .with_targeting_key("invocation_targeting_key")
                        .with_custom_field("key", "invocation_value"),
                ),
            )
            .return_const(Ok(ResolutionDetails::new(300)));

        // Register the provider.
        let mut api = OpenFeature::default();
        api.set_provider(provider).await;

        // Set global client context and ensure its values are picked up.
        let global_evaluation_context = EvaluationContext::default()
            .with_targeting_key("global_targeting_key")
            .with_custom_field("key", "global_value");

        api.set_evaluation_context(global_evaluation_context).await;

        let mut client = api.create_client();

        assert_eq!(client.get_int_value("flag", None, None).await.unwrap(), 100);

        // Set client evaluation context and ensure its values overwrite the global ones.
        let client_evaluation_context = EvaluationContext::default()
            .with_targeting_key("client_targeting_key")
            .with_custom_field("key", "client_value");

        client.set_evaluation_context(client_evaluation_context);

        assert_eq!(client.get_int_value("flag", None, None).await.unwrap(), 200);

        // Use invocation level evaluation context and ensure its values are used.
        let invocation_evaluation_context = EvaluationContext::default()
            .with_targeting_key("invocation_targeting_key")
            .with_custom_field("key", "invocation_value");

        assert_eq!(
            client
                .get_int_value("flag", Some(&invocation_evaluation_context), None)
                .await
                .unwrap(),
            300
        );
    }

    #[spec(
        number = "3.2.2.1",
        text = "The API MUST have a method for setting the global evaluation context."
    )]
    #[spec(
        number = "3.2.2.2",
        text = "The Client and invocation MUST NOT have a method for supplying evaluation context."
    )]
    #[spec(
        number = "3.2.4.1",
        text = "When the global evaluation context is set, the on context changed handler MUST run."
    )]
    #[test]
    fn static_context_not_applicable() {}

    #[derive(Clone, Default, Debug)]
    struct MyStruct {}

    #[tokio::test]
    async fn extended_example() {
        // Acquire an OpenFeature API instance.
        let mut api = OpenFeature::singleton_mut().await;

        // Set the default (unnamed) provider.
        api.set_provider(NoOpProvider::default()).await;

        // Create an unnamed client.
        let client = api.create_client();

        // Create an evaluation context.
        // It supports types mentioned in the specification.
        let evaluation_context = EvaluationContext::default()
            .with_targeting_key("Targeting")
            .with_custom_field("bool_key", true)
            .with_custom_field("int_key", 100)
            .with_custom_field("float_key", 3.14)
            .with_custom_field("string_key", "Hello".to_string())
            .with_custom_field("datetime_key", time::OffsetDateTime::now_utc())
            .with_custom_field(
                "struct_key",
                EvaluationContextFieldValue::Struct(Arc::new(MyStruct::default())),
            )
            .with_custom_field("another_struct_key", Arc::new(MyStruct::default()))
            .with_custom_field(
                "yet_another_struct_key",
                EvaluationContextFieldValue::new_struct(MyStruct::default()),
            );

        // This function returns a `Result`.
        // You can process it with functions provided by std.
        let is_feature_enabled = client
            .get_bool_value("SomeFlagEnabled", Some(&evaluation_context), None)
            .await
            .unwrap_or(false);

        if is_feature_enabled {
            // Let's get evaluation details.
            let _result = client
                .get_int_details("key", Some(&evaluation_context), None)
                .await;
        }
    }
}
