use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex as StdMutex, RwLock as StdRwLock};

use tokio::sync::RwLock;

use crate::{provider::ProviderStatus, EvaluationErrorCode};

use super::provider_registry::FeatureProviderWrapper;

// ============================================================
//  ProviderEvent
// ============================================================

/// The events a provider can emit.
///
/// See the [spec](https://openfeature.dev/specification/sections/events).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ProviderEvent {
    /// The provider is ready to evaluate flags. Sets the provider status to READY.
    Ready,

    /// The provider is unable to evaluate flags reliably. Sets the provider status to ERROR.
    Error,

    /// The provider's cached state may not be up to date with the source of truth. Sets the
    /// provider status to STALE.
    Stale,

    /// The flag configuration has changed. Does not change the provider status.
    ConfigurationChanged,
}

impl ProviderEvent {
    /// The status the provider moves to when it emits this event, if any.
    fn status(self) -> Option<ProviderStatus> {
        match self {
            Self::Ready => Some(ProviderStatus::Ready),
            Self::Error => Some(ProviderStatus::Error),
            Self::Stale => Some(ProviderStatus::STALE),
            Self::ConfigurationChanged => None,
        }
    }
}

// ============================================================
//  EventDetails
// ============================================================

/// The details passed to event handlers.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct EventDetails {
    /// The name of the provider that emitted the event. The SDK sets it from the provider's
    /// metadata.
    pub provider_name: String,

    /// A message describing the event, such as the reason of an ERROR event.
    pub message: Option<String>,

    /// The error code of an ERROR event.
    pub error_code: Option<EvaluationErrorCode>,

    /// The keys of the flags that changed, for a CONFIGURATION_CHANGED event.
    pub flags_changed: Vec<String>,
}

impl EventDetails {
    /// Set the message.
    #[must_use]
    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Set the error code.
    #[must_use]
    pub fn with_error_code(mut self, error_code: EvaluationErrorCode) -> Self {
        self.error_code = Some(error_code);
        self
    }

    /// Set the keys of the flags that changed.
    #[must_use]
    pub fn with_flags_changed(mut self, flags_changed: Vec<String>) -> Self {
        self.flags_changed = flags_changed;
        self
    }
}

/// A function that handles provider events.
pub type EventHandler = Arc<dyn Fn(&EventDetails) + Send + Sync>;

// ============================================================
//  EventHandlers
// ============================================================

/// The API and client event handlers.
#[derive(Clone, Default)]
pub(crate) struct EventHandlers(Arc<StdRwLock<HandlerLists>>);

#[derive(Default)]
struct HandlerLists {
    api: Vec<(ProviderEvent, EventHandler)>,
    clients: HashMap<String, Vec<(ProviderEvent, EventHandler)>>,
}

impl EventHandlers {
    pub fn add_api_handler(&self, event: ProviderEvent, handler: EventHandler) {
        self.0.write().unwrap().api.push((event, handler));
    }

    pub fn add_client_handler(&self, domain: &str, event: ProviderEvent, handler: EventHandler) {
        self.0
            .write()
            .unwrap()
            .clients
            .entry(domain.to_string())
            .or_default()
            .push((event, handler));
    }

    /// The API handlers for `event`, then the handlers of the clients for which `includes_domain`
    /// returns true.
    fn matching(
        &self,
        event: ProviderEvent,
        includes_domain: impl Fn(&str) -> bool,
    ) -> Vec<EventHandler> {
        let lists = self.0.read().unwrap();
        let clients = lists
            .clients
            .iter()
            .filter(|(domain, _)| includes_domain(domain))
            .flat_map(|(_, handlers)| handlers);

        lists
            .api
            .iter()
            .chain(clients)
            .filter(|(handler_event, _)| *handler_event == event)
            .map(|(_, handler)| handler.clone())
            .collect()
    }
}

/// Run every handler, even if some of them panic.
pub(crate) fn run_handlers(handlers: &[EventHandler], details: &EventDetails) {
    for handler in handlers {
        let _ = catch_unwind(AssertUnwindSafe(|| handler(details)));
    }
}

/// Whether a provider in `status` is in the state `event` leads to.
pub(crate) fn status_matches(event: ProviderEvent, status: ProviderStatus) -> bool {
    event.status() == Some(status)
}

// ============================================================
//  ProviderEventEmitter
// ============================================================

/// Events emitted before the provider is registered; `None` once it is.
type PendingEvents = Arc<StdMutex<Option<Vec<(ProviderEvent, EventDetails)>>>>;

/// Lets a provider emit events. The SDK hands it to the provider through
/// [`FeatureProvider::set_event_emitter`](crate::provider::FeatureProvider::set_event_emitter)
/// before calling `initialize`.
///
/// Emitting an event first updates the provider status, then runs the API handlers and the
/// handlers of the clients bound to the provider. Events emitted while `initialize` runs update
/// the status at once and reach the handlers once the provider is registered, before
/// `set_provider_and_wait` returns. Events emitted after the provider has been replaced run no
/// handlers.
#[derive(Clone)]
pub struct ProviderEventEmitter {
    id: u64,
    status: Arc<StdRwLock<ProviderStatus>>,
    providers: Arc<RwLock<HashMap<String, FeatureProviderWrapper>>>,
    handlers: EventHandlers,
    pending: PendingEvents,
}

impl ProviderEventEmitter {
    pub(crate) fn new(
        id: u64,
        status: Arc<StdRwLock<ProviderStatus>>,
        providers: Arc<RwLock<HashMap<String, FeatureProviderWrapper>>>,
        handlers: EventHandlers,
    ) -> Self {
        Self {
            id,
            status,
            providers,
            handlers,
            pending: Arc::new(StdMutex::new(Some(Vec::new()))),
        }
    }

    /// Emit `event` with `details`. The SDK fills in `details.provider_name`.
    pub async fn emit(&self, event: ProviderEvent, details: EventDetails) {
        self.update_status(event);

        let queued = match self.pending.lock().unwrap().as_mut() {
            Some(pending) => {
                pending.push((event, details.clone()));
                true
            }
            None => false,
        };
        if !queued {
            self.run_handlers(event, details).await;
        }
    }

    /// Run the handlers of the events emitted while the provider was initializing, now that it is
    /// registered. Later events run their handlers directly.
    pub(crate) async fn registered(&self) {
        let pending = self.pending.lock().unwrap().take().unwrap_or_default();
        for (event, details) in pending {
            self.update_status(event);
            self.run_handlers(event, details).await;
        }
    }

    fn update_status(&self, event: ProviderEvent) {
        if let Some(status) = event.status() {
            *self.status.write().unwrap() = status;
        }
    }

    async fn run_handlers(&self, event: ProviderEvent, mut details: EventDetails) {
        let handlers = {
            let providers = self.providers.read().await;
            let domains: Vec<&String> = providers
                .iter()
                .filter(|(_, provider)| provider.id() == self.id)
                .map(|(domain, _)| domain)
                .collect();

            let Some((_, provider)) = providers.iter().find(|(_, p)| p.id() == self.id) else {
                // The provider has been replaced.
                return;
            };

            let is_default = domains.iter().any(|domain| domain.is_empty());
            let handlers = self.handlers.matching(event, |domain| {
                domains.iter().any(|bound| *bound == domain)
                    || (is_default && !providers.contains_key(domain))
            });
            if handlers.is_empty() {
                return;
            }

            details
                .provider_name
                .clone_from(&provider.get().metadata().name);
            handlers
        };

        run_handlers(&handlers, &details);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use spec::spec;

    use super::*;
    use crate::{
        provider::{MockFeatureProvider, ProviderError, ProviderMetadata},
        OpenFeature,
    };

    type Received = Arc<Mutex<Vec<EventDetails>>>;

    fn recorder() -> (Received, impl Fn(&EventDetails) + Send + Sync + 'static) {
        let received: Received = Arc::default();
        let sink = received.clone();
        (received, move |details: &EventDetails| {
            sink.lock().unwrap().push(details.clone());
        })
    }

    /// A provider that keeps the emitter the SDK hands it in `emitter`.
    fn provider(
        name: &str,
        emitter: &Arc<Mutex<Option<ProviderEventEmitter>>>,
    ) -> MockFeatureProvider {
        let mut provider = MockFeatureProvider::new();
        let slot = emitter.clone();
        provider
            .expect_set_event_emitter()
            .returning(move |emitter| *slot.lock().unwrap() = Some(emitter));
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new(name));
        provider
    }

    fn emitter_of(slot: &Arc<Mutex<Option<ProviderEventEmitter>>>) -> ProviderEventEmitter {
        slot.lock().unwrap().clone().unwrap()
    }

    #[spec(
        number = "5.2.2",
        text = "The API MUST provide a function for associating handler functions with a particular provider event type."
    )]
    #[spec(
        number = "5.3.1",
        text = "When the provider emits PROVIDER_READY, associated PROVIDER_READY handlers MUST run."
    )]
    #[spec(
        number = "5.2.3",
        text = "The event details MUST contain the provider name associated with the event."
    )]
    #[tokio::test]
    async fn api_ready_handler_runs_after_initialization() {
        let mut api = OpenFeature::default();
        let (received, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler).await;

        api.set_provider_and_wait(provider("test", &Arc::default()))
            .await
            .unwrap();

        let received = received.lock().unwrap();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].provider_name, "test");
    }

    #[spec(
        number = "5.3.2",
        text = "When the provider emits PROVIDER_ERROR, associated PROVIDER_ERROR handlers MUST run."
    )]
    #[spec(
        number = "5.1.4",
        text = "PROVIDER_ERROR events SHOULD populate the provider event details's error message field."
    )]
    #[spec(
        number = "5.1.5",
        text = "PROVIDER_ERROR events SHOULD populate the provider event details's error code field."
    )]
    #[tokio::test]
    async fn error_handler_runs_after_failed_initialization() {
        let mut api = OpenFeature::default();
        let (received, handler) = recorder();
        api.add_handler(ProviderEvent::Error, handler).await;

        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| {
            Err(ProviderError::builder()
                .code(EvaluationErrorCode::ProviderNotReady)
                .message("no configuration")
                .build())
        });
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::new("failing"));
        assert!(api.set_provider_and_wait(provider).await.is_err());

        let received = received.lock().unwrap();
        assert_eq!(
            *received,
            vec![EventDetails {
                provider_name: "failing".to_string(),
                message: Some("no configuration".to_string()),
                error_code: Some(EvaluationErrorCode::ProviderNotReady),
                flags_changed: Vec::new(),
            }]
        );
    }

    #[spec(
        number = "5.3.3",
        text = "Handlers attached after the provider is already in the associated state, MUST run immediately."
    )]
    #[tokio::test]
    async fn handler_runs_immediately_when_state_matches() {
        let mut api = OpenFeature::default();
        api.set_provider_and_wait(provider("test", &Arc::default()))
            .await
            .unwrap();

        let (ready, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler).await;
        assert_eq!(ready.lock().unwrap().len(), 1);

        let client = api.create_client();
        let (client_ready, handler) = recorder();
        client.add_handler(ProviderEvent::Ready, handler).await;
        assert_eq!(client_ready.lock().unwrap()[0].provider_name, "test");

        // The provider is not in ERROR, so ERROR handlers wait for an event.
        let (errors, handler) = recorder();
        client.add_handler(ProviderEvent::Error, handler).await;
        assert!(errors.lock().unwrap().is_empty());
    }

    #[spec(
        number = "5.3.5",
        text = "When a provider emits an event, the SDK MUST update the provider status to the status associated with that event before invoking any event handlers for that event, so that handlers observe a consistent status."
    )]
    #[spec(
        number = "5.1.1",
        text = "The feature provider interface MUST define a mechanism for signaling the occurrence of one of a set of events, including PROVIDER_READY, PROVIDER_ERROR, PROVIDER_CONFIGURATION_CHANGED, PROVIDER_STALE, PROVIDER_RECONCILING, and PROVIDER_CONTEXT_CHANGED."
    )]
    #[tokio::test]
    async fn status_is_updated_before_handlers_run() {
        let mut api = OpenFeature::default();
        let slot = Arc::default();
        api.set_provider_and_wait(provider("test", &slot))
            .await
            .unwrap();

        // The registered provider shares its status with the emitter.
        let status = emitter_of(&slot).status.clone();
        let observed = Arc::new(Mutex::new(None));
        let sink = observed.clone();
        api.add_handler(ProviderEvent::Stale, move |_: &EventDetails| {
            *sink.lock().unwrap() = Some(*status.read().unwrap());
        })
        .await;

        emitter_of(&slot)
            .emit(ProviderEvent::Stale, EventDetails::default())
            .await;

        assert_eq!(*observed.lock().unwrap(), Some(ProviderStatus::STALE));
        assert_eq!(api.provider_status().await, ProviderStatus::STALE);

        // CONFIGURATION_CHANGED does not change the status.
        emitter_of(&slot)
            .emit(
                ProviderEvent::ConfigurationChanged,
                EventDetails::default().with_flags_changed(vec!["flag".to_string()]),
            )
            .await;
        assert_eq!(api.provider_status().await, ProviderStatus::STALE);
    }

    #[spec(
        number = "5.2.1",
        text = "The client MUST provide a function for associating handler functions with a particular provider event type."
    )]
    #[spec(
        number = "5.1.2",
        text = "When a provider signals the occurrence of a particular event, the associated client and API event handlers MUST run."
    )]
    #[spec(
        number = "5.1.3",
        text = "When a provider signals the occurrence of a particular event, event handlers on clients which are not associated with that provider MUST NOT run."
    )]
    #[tokio::test]
    async fn only_clients_of_the_emitting_provider_run_handlers() {
        let mut api = OpenFeature::default();
        let default_slot = Arc::default();
        let named_slot = Arc::default();
        api.set_provider_and_wait(provider("default", &default_slot))
            .await
            .unwrap();
        api.set_named_provider_and_wait("named", provider("named", &named_slot))
            .await
            .unwrap();

        let (api_changes, handler) = recorder();
        api.add_handler(ProviderEvent::ConfigurationChanged, handler)
            .await;
        let (default_changes, handler) = recorder();
        api.create_client()
            .add_handler(ProviderEvent::ConfigurationChanged, handler)
            .await;
        let (unbound_changes, handler) = recorder();
        api.create_named_client("unbound")
            .add_handler(ProviderEvent::ConfigurationChanged, handler)
            .await;
        let (named_changes, handler) = recorder();
        api.create_named_client("named")
            .add_handler(ProviderEvent::ConfigurationChanged, handler)
            .await;

        emitter_of(&named_slot)
            .emit(ProviderEvent::ConfigurationChanged, EventDetails::default())
            .await;
        assert_eq!(api_changes.lock().unwrap().len(), 1);
        assert_eq!(named_changes.lock().unwrap()[0].provider_name, "named");
        assert!(default_changes.lock().unwrap().is_empty());
        assert!(unbound_changes.lock().unwrap().is_empty());

        // A client with no named provider uses the default provider.
        emitter_of(&default_slot)
            .emit(ProviderEvent::ConfigurationChanged, EventDetails::default())
            .await;
        assert_eq!(api_changes.lock().unwrap().len(), 2);
        assert_eq!(default_changes.lock().unwrap().len(), 1);
        assert_eq!(unbound_changes.lock().unwrap().len(), 1);
        assert_eq!(named_changes.lock().unwrap().len(), 1);
    }

    #[spec(
        number = "5.2.5",
        text = "If a handler function terminates abnormally, other handler functions MUST run."
    )]
    #[tokio::test]
    async fn panicking_handler_does_not_stop_others() {
        let mut api = OpenFeature::default();
        api.add_handler(ProviderEvent::Ready, |_: &EventDetails| {
            panic!("handler failure")
        })
        .await;
        let (received, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler).await;

        api.set_provider_and_wait(provider("test", &Arc::default()))
            .await
            .unwrap();

        assert_eq!(received.lock().unwrap().len(), 1);
    }

    #[spec(
        number = "5.2.6",
        text = "Event handlers MUST persist across provider changes."
    )]
    #[tokio::test]
    async fn handlers_persist_across_provider_changes() {
        let mut api = OpenFeature::default();
        let (received, handler) = recorder();
        api.create_client()
            .add_handler(ProviderEvent::Ready, handler)
            .await;

        let first = Arc::default();
        api.set_provider_and_wait(provider("first", &first))
            .await
            .unwrap();
        api.set_provider_and_wait(provider("second", &Arc::default()))
            .await
            .unwrap();

        let names: Vec<String> = received
            .lock()
            .unwrap()
            .iter()
            .map(|details| details.provider_name.clone())
            .collect();
        assert_eq!(names, vec!["first", "second"]);

        // The replaced provider's emitter no longer reaches any handler.
        emitter_of(&first)
            .emit(ProviderEvent::Ready, EventDetails::default())
            .await;
        assert_eq!(received.lock().unwrap().len(), 2);
    }

    /// A provider whose `initialize` emits its own lifecycle event before returning.
    struct SelfReportingProvider {
        metadata: ProviderMetadata,
        emitter: Option<ProviderEventEmitter>,
        emits_lifecycle_events: bool,
        fail: bool,
    }

    impl SelfReportingProvider {
        fn new(emits_lifecycle_events: bool, fail: bool) -> Self {
            Self {
                metadata: ProviderMetadata::new("self-reporting"),
                emitter: None,
                emits_lifecycle_events,
                fail,
            }
        }
    }

    #[async_trait::async_trait]
    impl crate::provider::FeatureProvider for SelfReportingProvider {
        fn set_event_emitter(&mut self, emitter: ProviderEventEmitter) {
            self.emitter = Some(emitter);
        }

        fn emits_lifecycle_events(&self) -> bool {
            self.emits_lifecycle_events
        }

        async fn initialize(
            &mut self,
            _context: &crate::EvaluationContext,
        ) -> Result<(), ProviderError> {
            let emitter = self.emitter.clone().unwrap();
            if self.fail {
                emitter
                    .emit(
                        ProviderEvent::Error,
                        EventDetails::default().with_error_code(EvaluationErrorCode::ParseError),
                    )
                    .await;
                return Err(ProviderError::builder()
                    .code(EvaluationErrorCode::ParseError)
                    .build());
            }
            emitter
                .emit(ProviderEvent::Ready, EventDetails::default())
                .await;
            Ok(())
        }

        fn metadata(&self) -> &ProviderMetadata {
            &self.metadata
        }

        async fn resolve_bool_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &crate::EvaluationContext,
        ) -> crate::EvaluationResult<crate::provider::ResolutionDetails<bool>> {
            unimplemented!()
        }

        async fn resolve_int_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &crate::EvaluationContext,
        ) -> crate::EvaluationResult<crate::provider::ResolutionDetails<i64>> {
            unimplemented!()
        }

        async fn resolve_float_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &crate::EvaluationContext,
        ) -> crate::EvaluationResult<crate::provider::ResolutionDetails<f64>> {
            unimplemented!()
        }

        async fn resolve_string_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &crate::EvaluationContext,
        ) -> crate::EvaluationResult<crate::provider::ResolutionDetails<String>> {
            unimplemented!()
        }

        async fn resolve_struct_value(
            &self,
            _flag_key: &str,
            _evaluation_context: &crate::EvaluationContext,
        ) -> crate::EvaluationResult<crate::provider::ResolutionDetails<crate::StructValue>>
        {
            unimplemented!()
        }
    }

    #[spec(
        number = "2.8.2",
        text = "The provider MUST emit PROVIDER_READY before its initialize function terminates normally."
    )]
    #[spec(
        number = "1.1.2.4",
        text = "The API SHOULD provide functions to set a provider and wait for initialize to terminate and its resulting lifecycle event to be processed."
    )]
    #[tokio::test]
    async fn provider_emitted_ready_runs_handlers_once() {
        let mut api = OpenFeature::default();
        let (api_ready, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler).await;
        let (client_ready, handler) = recorder();
        api.create_named_client("named")
            .add_handler(ProviderEvent::Ready, handler)
            .await;

        api.set_named_provider_and_wait("named", SelfReportingProvider::new(true, false))
            .await
            .unwrap();

        // The READY emitted during `initialize` ran the handlers before the call returned, and the
        // SDK emitted no second READY.
        assert_eq!(api_ready.lock().unwrap().len(), 1);
        assert_eq!(
            client_ready.lock().unwrap()[0].provider_name,
            "self-reporting"
        );
        assert_eq!(
            api.named_provider_status("named").await,
            Some(ProviderStatus::Ready)
        );
    }

    #[spec(
        number = "2.8.3",
        text = "The provider MUST emit PROVIDER_ERROR before its initialize function terminates abnormally."
    )]
    #[tokio::test]
    async fn provider_emitted_error_runs_handlers_once() {
        let mut api = OpenFeature::default();
        let (errors, handler) = recorder();
        api.add_handler(ProviderEvent::Error, handler).await;

        assert!(api
            .set_provider_and_wait(SelfReportingProvider::new(true, true))
            .await
            .is_err());

        assert_eq!(api.provider_status().await, ProviderStatus::Error);
        let errors = errors.lock().unwrap();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].error_code, Some(EvaluationErrorCode::ParseError));
    }

    #[tokio::test]
    async fn legacy_provider_events_during_initialize_are_kept() {
        let mut api = OpenFeature::default();
        let (ready, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler).await;

        api.set_provider_and_wait(SelfReportingProvider::new(false, false))
            .await
            .unwrap();

        // Appendix E: a legacy provider that emits its own READY also gets the SDK's READY.
        assert_eq!(ready.lock().unwrap().len(), 2);
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);
    }
}
