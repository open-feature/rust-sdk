use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex, RwLock as StdRwLock, Weak};

use crate::{
    provider::{FeatureProvider, ProviderStatus},
    EvaluationErrorCode, FlagMetadata,
};

// ============================================================
//  ProviderEvent
// ============================================================

/// The events a provider can emit.
///
/// See the [spec](https://openfeature.dev/specification/sections/events).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[non_exhaustive]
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
///
/// Build it with [`EventDetails::default`] and the `with_*` methods.
#[derive(Clone, Default, PartialEq, Debug)]
#[non_exhaustive]
pub struct EventDetails {
    /// The name of the provider that emitted the event. The SDK sets it from the provider's
    /// metadata, replacing any value the provider set.
    pub provider_name: String,

    /// A message describing the event, such as the reason of an ERROR event.
    pub message: Option<String>,

    /// The error code of an ERROR event.
    pub error_code: Option<EvaluationErrorCode>,

    /// The keys of the flags that changed, for a CONFIGURATION_CHANGED event.
    pub flags_changed: Vec<String>,

    /// Arbitrary data about the event.
    pub event_metadata: FlagMetadata,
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

    /// Set the event metadata.
    #[must_use]
    pub fn with_event_metadata(mut self, event_metadata: FlagMetadata) -> Self {
        self.event_metadata = event_metadata;
        self
    }
}

/// A function that handles provider events.
pub(crate) type EventHandler = Arc<dyn Fn(&EventDetails) + Send + Sync>;

/// Identifies an event handler, so that it can be removed.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct EventHandlerId(u64);

impl EventHandlerId {
    fn next() -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        Self(NEXT_ID.fetch_add(1, Ordering::Relaxed))
    }
}

// ============================================================
//  EventHandlers
// ============================================================

/// The API and client event handlers, and the providers their events come from.
///
/// One lock guards both, so that a handler added while an event is dispatched either is in that
/// event's handler list or sees the status the event set, never both.
#[derive(Clone, Default)]
pub(crate) struct EventHandlers(Arc<StdMutex<HandlerLists>>);

#[derive(Default)]
struct HandlerLists {
    api: Vec<Registered>,
    clients: HashMap<String, Vec<Registered>>,
    /// The registration bound to each domain; the default provider is bound to "".
    bindings: HashMap<String, Binding>,
}

struct Registered {
    id: EventHandlerId,
    event: ProviderEvent,
    handler: EventHandler,
}

struct Binding {
    id: u64,
    /// Weak, so that a provider holding its emitter does not keep itself alive.
    provider: Weak<dyn FeatureProvider>,
    status: Arc<StdRwLock<ProviderStatus>>,
}

/// The name of `provider`. Called with no lock held, since `metadata` is provider code.
fn provider_name(provider: &Weak<dyn FeatureProvider>) -> String {
    provider
        .upgrade()
        .map(|provider| provider.metadata().name.clone())
        .unwrap_or_default()
}

fn details_of(provider: &Weak<dyn FeatureProvider>) -> EventDetails {
    EventDetails {
        provider_name: provider_name(provider),
        ..EventDetails::default()
    }
}

impl Binding {
    fn matches(&self, event: ProviderEvent) -> bool {
        event.status() == Some(*self.status.read().unwrap())
    }
}

impl HandlerLists {
    /// The domain `domain` uses: its own if a provider is bound to it, the default otherwise.
    fn binding_of(&self, domain: &str) -> Option<&Binding> {
        self.bindings.get(domain).or_else(|| self.bindings.get(""))
    }
}

impl EventHandlers {
    /// Record that the registration `id` is bound to `domain`. Its events then reach the handlers
    /// of the clients that use `domain`.
    pub fn bind(
        &self,
        domain: &str,
        id: u64,
        provider: &Arc<dyn FeatureProvider>,
        status: Arc<StdRwLock<ProviderStatus>>,
    ) {
        self.0.lock().unwrap().bindings.insert(
            domain.to_string(),
            Binding {
                id,
                provider: Arc::downgrade(provider),
                status,
            },
        );
    }

    /// Take out every handler and binding, so that no registered provider's events run any
    /// handler. The caller drops them once it holds no lock, since a handler may own values whose
    /// `Drop` uses the API.
    #[must_use]
    pub fn take(&self) -> Self {
        let lists = std::mem::take(&mut *self.0.lock().unwrap());
        Self(Arc::new(StdMutex::new(lists)))
    }

    /// Add an API handler, and return the providers already in the state `event` leads to, for
    /// which it must run at once.
    fn add_api_handler(
        &self,
        event: ProviderEvent,
        handler: EventHandler,
    ) -> (EventHandlerId, Vec<Weak<dyn FeatureProvider>>) {
        let id = EventHandlerId::next();
        let mut lists = self.0.lock().unwrap();
        lists.api.push(Registered { id, event, handler });

        let mut seen = Vec::new();
        let matching = lists
            .bindings
            .values()
            .filter(|binding| {
                let new = !seen.contains(&binding.id);
                seen.push(binding.id);
                new && binding.matches(event)
            })
            .map(|binding| binding.provider.clone())
            .collect();
        (id, matching)
    }

    /// Add a handler for the clients of `domain`, and return their provider if it is already in
    /// the state `event` leads to.
    fn add_client_handler(
        &self,
        domain: &str,
        event: ProviderEvent,
        handler: EventHandler,
    ) -> (EventHandlerId, Option<Weak<dyn FeatureProvider>>) {
        let id = EventHandlerId::next();
        let mut lists = self.0.lock().unwrap();
        lists
            .clients
            .entry(domain.to_string())
            .or_default()
            .push(Registered { id, event, handler });

        let matching = lists
            .binding_of(domain)
            .filter(|binding| binding.matches(event))
            .map(|binding| binding.provider.clone());
        (id, matching)
    }

    /// Remove the handler `id`, wherever it was added.
    pub fn remove(&self, id: EventHandlerId) {
        let mut lists = self.0.lock().unwrap();
        let HandlerLists { api, clients, .. } = &mut *lists;
        api.retain(|registered| registered.id != id);
        for handlers in clients.values_mut() {
            handlers.retain(|registered| registered.id != id);
        }
    }

    /// Set the status of the registration `id` from `event`, then return the handlers `event`
    /// must run and the provider that emitted it. Returns no handlers if the registration is no
    /// longer bound.
    fn dispatch(
        &self,
        id: u64,
        event: ProviderEvent,
        status: &StdRwLock<ProviderStatus>,
    ) -> (Vec<EventHandler>, Option<Weak<dyn FeatureProvider>>) {
        let lists = self.0.lock().unwrap();
        if let Some(new_status) = event.status() {
            *status.write().unwrap() = new_status;
        }

        let bound: Vec<&String> = lists
            .bindings
            .iter()
            .filter(|(_, binding)| binding.id == id)
            .map(|(domain, _)| domain)
            .collect();
        let Some(binding) = bound.first().and_then(|domain| lists.bindings.get(*domain)) else {
            // The provider has been replaced or shut down.
            return (Vec::new(), None);
        };

        let is_default = bound.iter().any(|domain| domain.is_empty());
        let clients = lists
            .clients
            .iter()
            .filter(|(domain, _)| {
                bound.contains(domain) || (is_default && !lists.bindings.contains_key(*domain))
            })
            .flat_map(|(_, handlers)| handlers);

        let handlers: Vec<EventHandler> = lists
            .api
            .iter()
            .chain(clients)
            .filter(|registered| registered.event == event)
            .map(|registered| registered.handler.clone())
            .collect();
        (handlers, Some(binding.provider.clone()))
    }
}

/// Add an API handler and run it at once for the providers already in the state `event` leads to.
pub(crate) fn add_api_handler(
    handlers: &EventHandlers,
    event: ProviderEvent,
    handler: EventHandler,
) -> EventHandlerId {
    let (id, matching) = handlers.add_api_handler(event, handler.clone());
    let handler = [handler];
    for provider in matching {
        run_handlers(&handler, &details_of(&provider));
    }
    id
}

/// Add a client handler and run it at once if the provider of `domain` is already in the state
/// `event` leads to.
pub(crate) fn add_client_handler(
    handlers: &EventHandlers,
    domain: &str,
    event: ProviderEvent,
    handler: EventHandler,
) -> EventHandlerId {
    let (id, matching) = handlers.add_client_handler(domain, event, handler.clone());
    if let Some(provider) = matching {
        run_handlers(&[handler], &details_of(&provider));
    }
    id
}

/// Run every handler, even if some of them panic.
fn run_handlers(handlers: &[EventHandler], details: &EventDetails) {
    for handler in handlers {
        let _ = catch_unwind(AssertUnwindSafe(|| handler(details)));
    }
}

// ============================================================
//  ProviderEventEmitter
// ============================================================

/// The events of one registration that wait for their handlers to run.
#[derive(Default)]
struct Pending {
    events: VecDeque<(ProviderEvent, EventDetails)>,
    /// Whether the provider is registered, so that its events can run handlers.
    registered: bool,
    /// Whether a thread is running the handlers of the queued events.
    draining: bool,
    /// Whether the provider emitted an event that sets its status.
    emitted_lifecycle_event: bool,
    /// Whether the provider will never be registered, because the call that set it was cancelled.
    abandoned: bool,
}

impl Pending {
    /// Claim the right to run the queued events, if they can run and nobody else runs them.
    fn start_draining(&mut self) -> bool {
        let start = self.registered && !self.draining;
        self.draining |= start;
        start
    }
}

/// Lets a provider emit events. The SDK hands it to the provider through
/// [`FeatureProvider::set_event_emitter`](crate::provider::FeatureProvider::set_event_emitter)
/// before calling `initialize`.
///
/// Each event first updates the provider status, then runs the API handlers and the handlers of
/// the clients that use the provider. A provider's events are processed one at a time, in the
/// order it emitted them. Events emitted while `initialize` runs are processed once the provider
/// is registered, before the call that set the provider returns. Events emitted after the
/// provider has been replaced or shut down update no status the SDK reports and run no handlers.
///
/// Handlers run on the thread that emits the event, or on the thread already processing this
/// provider's events, in which case `emit` returns before they run. The handlers of events emitted
/// before the provider is registered run on the thread that set the provider. The thread
/// processing a provider's events keeps going until none are left, including those other threads
/// emit meanwhile.
#[derive(Clone)]
pub struct ProviderEventEmitter {
    id: u64,
    status: Arc<StdRwLock<ProviderStatus>>,
    handlers: EventHandlers,
    pending: Arc<StdMutex<Pending>>,
}

impl fmt::Debug for ProviderEventEmitter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderEventEmitter")
            .field("id", &self.id)
            .finish_non_exhaustive()
    }
}

impl ProviderEventEmitter {
    pub(crate) fn new(
        id: u64,
        status: Arc<StdRwLock<ProviderStatus>>,
        handlers: EventHandlers,
    ) -> Self {
        Self {
            id,
            status,
            handlers,
            pending: Arc::default(),
        }
    }

    /// Emit `event` with `details`. The SDK fills in `details.provider_name`.
    ///
    /// The matching handlers run on the calling thread before this returns, except when an earlier
    /// event of this provider is still being processed: that thread then runs them afterwards.
    /// Events emitted before the provider is registered are held until it is.
    pub fn emit(&self, event: ProviderEvent, details: EventDetails) {
        let drain = {
            let mut pending = self.pending.lock().unwrap();
            if pending.abandoned {
                return;
            }
            pending.events.push_back((event, details));
            pending.emitted_lifecycle_event |= event.status().is_some();
            pending.start_draining()
        };
        if drain {
            self.drain();
        }
    }

    /// Whether the provider emitted an event that sets its status.
    pub(crate) fn emitted_lifecycle_event(&self) -> bool {
        self.pending.lock().unwrap().emitted_lifecycle_event
    }

    /// Process the events emitted while the provider was initializing, now that it is registered.
    pub(crate) fn registered(&self) {
        let drain = {
            let mut pending = self.pending.lock().unwrap();
            pending.registered = true;
            pending.start_draining()
        };
        if drain {
            self.drain();
        }
    }

    /// Return a guard that discards this provider's events if it is dropped before the provider
    /// is registered, so that a cancelled `set_provider` call does not keep them forever.
    pub(crate) fn registration(&self) -> Registration<'_> {
        Registration(&self.pending)
    }

    /// Process the queued events until there are none left, including those emitted meanwhile.
    fn drain(&self) {
        let _guard = DrainGuard(&self.pending);
        loop {
            let next = {
                let mut pending = self.pending.lock().unwrap();
                let next = pending.events.pop_front();
                pending.draining = next.is_some();
                next
            };
            let Some((event, mut details)) = next else {
                return;
            };
            let (handlers, provider) = self.handlers.dispatch(self.id, event, &self.status);
            if let Some(provider) = provider.filter(|_| !handlers.is_empty()) {
                details.provider_name = provider_name(&provider);
                run_handlers(&handlers, &details);
            }
        }
    }
}

/// See [`ProviderEventEmitter::registration`].
pub(crate) struct Registration<'a>(&'a StdMutex<Pending>);

impl Drop for Registration<'_> {
    fn drop(&mut self) {
        let mut pending = self.0.lock().unwrap();
        if !pending.registered {
            pending.abandoned = true;
            pending.events.clear();
        }
    }
}

/// Lets another thread process the queued events if processing them panicked.
struct DrainGuard<'a>(&'a StdMutex<Pending>);

impl Drop for DrainGuard<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            if let Ok(mut pending) = self.0.lock() {
                pending.draining = false;
            }
        }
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
        api.add_handler(ProviderEvent::Ready, handler);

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
        api.add_handler(ProviderEvent::Error, handler);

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
                ..EventDetails::default()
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
        api.add_handler(ProviderEvent::Ready, handler);
        assert_eq!(ready.lock().unwrap().len(), 1);

        let client = api.create_client();
        let (client_ready, handler) = recorder();
        client.add_handler(ProviderEvent::Ready, handler);
        assert_eq!(client_ready.lock().unwrap()[0].provider_name, "test");

        // The provider is not in ERROR, so ERROR handlers wait for an event.
        let (errors, handler) = recorder();
        client.add_handler(ProviderEvent::Error, handler);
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
        });

        emitter_of(&slot).emit(ProviderEvent::Stale, EventDetails::default());

        assert_eq!(*observed.lock().unwrap(), Some(ProviderStatus::STALE));
        assert_eq!(api.provider_status().await, ProviderStatus::STALE);

        // CONFIGURATION_CHANGED does not change the status.
        emitter_of(&slot).emit(
            ProviderEvent::ConfigurationChanged,
            EventDetails::default().with_flags_changed(vec!["flag".to_string()]),
        );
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
        api.add_handler(ProviderEvent::ConfigurationChanged, handler);
        let (default_changes, handler) = recorder();
        api.create_client()
            .add_handler(ProviderEvent::ConfigurationChanged, handler);
        let (unbound_changes, handler) = recorder();
        api.create_named_client("unbound")
            .add_handler(ProviderEvent::ConfigurationChanged, handler);
        let (named_changes, handler) = recorder();
        api.create_named_client("named")
            .add_handler(ProviderEvent::ConfigurationChanged, handler);

        emitter_of(&named_slot).emit(ProviderEvent::ConfigurationChanged, EventDetails::default());
        assert_eq!(api_changes.lock().unwrap().len(), 1);
        assert_eq!(named_changes.lock().unwrap()[0].provider_name, "named");
        assert!(default_changes.lock().unwrap().is_empty());
        assert!(unbound_changes.lock().unwrap().is_empty());

        // A client with no named provider uses the default provider.
        emitter_of(&default_slot)
            .emit(ProviderEvent::ConfigurationChanged, EventDetails::default());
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
        });
        let (received, handler) = recorder();
        api.add_handler(ProviderEvent::Ready, handler);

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
            .add_handler(ProviderEvent::Ready, handler);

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
        emitter_of(&first).emit(ProviderEvent::Ready, EventDetails::default());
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
                emitter.emit(
                    ProviderEvent::Error,
                    EventDetails::default().with_error_code(EvaluationErrorCode::ParseError),
                );
                return Err(ProviderError::builder()
                    .code(EvaluationErrorCode::ParseError)
                    .build());
            }
            emitter.emit(ProviderEvent::Ready, EventDetails::default());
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
        api.add_handler(ProviderEvent::Ready, handler);
        let (client_ready, handler) = recorder();
        api.create_named_client("named")
            .add_handler(ProviderEvent::Ready, handler);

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
        api.add_handler(ProviderEvent::Error, handler);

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
        api.add_handler(ProviderEvent::Ready, handler);

        api.set_provider_and_wait(SelfReportingProvider::new(false, false))
            .await
            .unwrap();

        // Appendix E: a legacy provider that emits its own READY also gets the SDK's READY.
        assert_eq!(ready.lock().unwrap().len(), 2);
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);
    }

    type Log = Arc<Mutex<Vec<String>>>;

    fn logger(log: &Log, tag: &'static str) -> impl Fn(&EventDetails) + Send + Sync + 'static {
        let log = log.clone();
        move |details: &EventDetails| {
            log.lock()
                .unwrap()
                .push(format!("{tag}:{}", details.provider_name));
        }
    }

    /// A provider that emits `events` from `initialize`, then returns `result`.
    struct ScriptedProvider {
        metadata: ProviderMetadata,
        emitter: Arc<Mutex<Option<ProviderEventEmitter>>>,
        events: Vec<ProviderEvent>,
        emits_lifecycle_events: bool,
        result: Result<(), ProviderError>,
    }

    impl ScriptedProvider {
        fn new(
            events: Vec<ProviderEvent>,
            emits_lifecycle_events: bool,
        ) -> (Self, Arc<Mutex<Option<ProviderEventEmitter>>>) {
            let emitter = Arc::default();
            let provider = Self {
                metadata: ProviderMetadata::new("scripted"),
                emitter: Arc::clone(&emitter),
                events,
                emits_lifecycle_events,
                result: Ok(()),
            };
            (provider, emitter)
        }
    }

    #[async_trait::async_trait]
    impl crate::provider::FeatureProvider for ScriptedProvider {
        fn set_event_emitter(&mut self, emitter: ProviderEventEmitter) {
            *self.emitter.lock().unwrap() = Some(emitter);
        }

        fn emits_lifecycle_events(&self) -> bool {
            self.emits_lifecycle_events
        }

        async fn initialize(
            &mut self,
            _context: &crate::EvaluationContext,
        ) -> Result<(), ProviderError> {
            let emitter = emitter_of(&self.emitter);
            for event in &self.events {
                emitter.emit(*event, EventDetails::default());
            }
            self.result.clone()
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

    #[tokio::test]
    async fn queued_events_run_in_order_with_their_status() {
        let mut api = OpenFeature::default();
        let (provider, slot) =
            ScriptedProvider::new(vec![ProviderEvent::Stale, ProviderEvent::Ready], true);
        let observed: Arc<Mutex<Vec<(ProviderEvent, ProviderStatus)>>> = Arc::default();
        for event in [ProviderEvent::Stale, ProviderEvent::Ready] {
            let observed = observed.clone();
            let slot = slot.clone();
            api.add_handler(event, move |_: &EventDetails| {
                let status = *emitter_of(&slot).status.read().unwrap();
                observed.lock().unwrap().push((event, status));
            });
        }

        api.set_provider_and_wait(provider).await.unwrap();

        assert_eq!(
            *observed.lock().unwrap(),
            vec![
                (ProviderEvent::Stale, ProviderStatus::STALE),
                (ProviderEvent::Ready, ProviderStatus::Ready),
            ]
        );
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn event_emitted_while_queued_events_run_comes_last() {
        let mut api = OpenFeature::default();
        let (provider, slot) =
            ScriptedProvider::new(vec![ProviderEvent::Error, ProviderEvent::Ready], true);
        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "ready"));
        api.add_handler(ProviderEvent::Stale, logger(&log, "stale"));
        let (error_log, error_slot) = (log.clone(), slot.clone());
        api.add_handler(ProviderEvent::Error, move |_: &EventDetails| {
            error_log.lock().unwrap().push("error".to_string());
            // The provider's background thread emits STALE while the ERROR handlers run.
            let emitter = emitter_of(&error_slot);
            std::thread::spawn(move || emitter.emit(ProviderEvent::Stale, EventDetails::default()))
                .join()
                .unwrap();
        });

        api.set_provider_and_wait(provider).await.unwrap();

        assert_eq!(
            *log.lock().unwrap(),
            vec!["error", "ready:scripted", "stale:scripted"]
        );
        assert_eq!(api.provider_status().await, ProviderStatus::STALE);
    }

    #[tokio::test]
    async fn event_emitted_by_a_handler_runs_after_the_current_event() {
        let mut api = OpenFeature::default();
        let slot = Arc::default();
        api.set_provider_and_wait(provider("p", &slot))
            .await
            .unwrap();
        let log = Log::default();
        let (first_log, first_slot) = (log.clone(), slot.clone());
        api.add_handler(
            ProviderEvent::ConfigurationChanged,
            move |_: &EventDetails| {
                first_log.lock().unwrap().push("first".to_string());
                emitter_of(&first_slot).emit(ProviderEvent::Stale, EventDetails::default());
            },
        );
        api.add_handler(ProviderEvent::ConfigurationChanged, logger(&log, "second"));
        api.add_handler(ProviderEvent::Stale, logger(&log, "stale"));

        emitter_of(&slot).emit(ProviderEvent::ConfigurationChanged, EventDetails::default());

        assert_eq!(*log.lock().unwrap(), vec!["first", "second:p", "stale:p"]);
    }

    #[tokio::test]
    async fn legacy_ready_is_ordered_when_initialize_returns() {
        let mut api = OpenFeature::default();
        let (provider, slot) =
            ScriptedProvider::new(vec![ProviderEvent::ConfigurationChanged], false);
        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "ready"));
        api.add_handler(ProviderEvent::Error, logger(&log, "error"));
        let (changed_log, changed_slot) = (log.clone(), slot.clone());
        api.add_handler(
            ProviderEvent::ConfigurationChanged,
            move |_: &EventDetails| {
                changed_log.lock().unwrap().push("changed".to_string());
                // The provider reports an error after `initialize` returned.
                emitter_of(&changed_slot).emit(ProviderEvent::Error, EventDetails::default());
            },
        );

        api.set_provider_and_wait(provider).await.unwrap();

        assert_eq!(
            *log.lock().unwrap(),
            vec!["changed", "ready:scripted", "error:scripted"]
        );
        assert_eq!(api.provider_status().await, ProviderStatus::Error);
    }

    #[tokio::test]
    async fn handler_added_while_events_run_runs_once() {
        let mut api = OpenFeature::default();
        let (provider, _) = ScriptedProvider::new(
            vec![ProviderEvent::ConfigurationChanged, ProviderEvent::Ready],
            true,
        );
        let client = Arc::new(api.create_client());
        let count = Arc::new(Mutex::new(0));
        let ready_count = count.clone();
        api.add_handler(
            ProviderEvent::ConfigurationChanged,
            move |_: &EventDetails| {
                let ready_count = ready_count.clone();
                client.add_handler(ProviderEvent::Ready, move |_: &EventDetails| {
                    *ready_count.lock().unwrap() += 1;
                });
            },
        );

        api.set_provider_and_wait(provider).await.unwrap();

        assert_eq!(*count.lock().unwrap(), 1);
    }

    #[spec(
        number = "2.8.5.1",
        text = "The SDK MUST treat such providers as READY from registration and MUST run PROVIDER_READY handlers on their behalf."
    )]
    #[tokio::test]
    async fn sdk_emits_ready_for_provider_that_emitted_none() {
        let mut api = OpenFeature::default();
        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "ready"));

        let (provider, _) = ScriptedProvider::new(Vec::new(), true);
        api.set_provider_and_wait(provider).await.unwrap();

        assert_eq!(*log.lock().unwrap(), vec!["ready:scripted"]);
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);
    }

    #[spec(
        number = "1.6.2",
        text = "The API's shutdown function MUST reset all state of the API, removing all hooks, event handlers, evaluation context, transaction context propagators, and providers."
    )]
    #[tokio::test]
    async fn shutdown_removes_handlers() {
        let mut api = OpenFeature::default();
        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "api"));
        api.create_client()
            .add_handler(ProviderEvent::Ready, logger(&log, "client"));
        api.shutdown().await;

        api.set_provider_and_wait(provider("test", &Arc::default()))
            .await
            .unwrap();

        assert!(log.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn provider_that_reports_stale_during_initialize_stays_stale() {
        let mut api = OpenFeature::default();
        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "ready"));

        let (provider, _) = ScriptedProvider::new(vec![ProviderEvent::Stale], true);
        api.set_provider_and_wait(provider).await.unwrap();

        assert!(log.lock().unwrap().is_empty());
        assert_eq!(api.provider_status().await, ProviderStatus::STALE);
    }

    #[test]
    fn events_of_a_cancelled_registration_are_discarded() {
        use std::future::Future;
        use std::task::{Context, RawWaker, RawWakerVTable, Waker};

        fn noop_waker() -> Waker {
            const VTABLE: RawWakerVTable = RawWakerVTable::new(
                |_| RawWaker::new(std::ptr::null(), &VTABLE),
                |_| {},
                |_| {},
                |_| {},
            );
            // SAFETY: the vtable functions do nothing with the null data pointer.
            unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
        }

        let mut provider = MockFeatureProvider::new();
        let slot: Arc<Mutex<Option<ProviderEventEmitter>>> = Arc::default();
        let kept = slot.clone();
        provider
            .expect_set_event_emitter()
            .returning(move |emitter| *kept.lock().unwrap() = Some(emitter));
        provider.expect_emits_lifecycle_events().return_const(true);
        let provider = NeverReady(provider);

        let mut api = OpenFeature::default();
        {
            let mut set = std::pin::pin!(api.set_provider_and_wait(provider));
            let waker = noop_waker();
            assert!(set
                .as_mut()
                .poll(&mut Context::from_waker(&waker))
                .is_pending());
        }

        let emitter = emitter_of(&slot);
        for _ in 0..3 {
            emitter.emit(ProviderEvent::ConfigurationChanged, EventDetails::default());
        }
        assert!(emitter.pending.lock().unwrap().events.is_empty());
    }

    /// Wraps a mock, with an `initialize` that never returns, as if it waited for a connection.
    struct NeverReady(MockFeatureProvider);

    #[async_trait::async_trait]
    impl crate::provider::FeatureProvider for NeverReady {
        fn set_event_emitter(&mut self, emitter: ProviderEventEmitter) {
            self.0.set_event_emitter(emitter);
        }

        fn emits_lifecycle_events(&self) -> bool {
            self.0.emits_lifecycle_events()
        }

        async fn initialize(
            &mut self,
            _context: &crate::EvaluationContext,
        ) -> Result<(), ProviderError> {
            std::future::pending().await
        }

        fn metadata(&self) -> &ProviderMetadata {
            self.0.metadata()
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

    #[tokio::test]
    async fn add_handler_after_shutdown_does_not_panic() {
        let mut api = OpenFeature::default();
        api.set_provider_and_wait(provider("test", &Arc::default()))
            .await
            .unwrap();
        let client = api.create_named_client("named");
        api.shutdown().await;

        let log = Log::default();
        client.add_handler(ProviderEvent::Ready, logger(&log, "client"));
        api.add_handler(ProviderEvent::Ready, logger(&log, "api"));
        assert!(log.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn replaced_provider_reaches_no_api_handler() {
        let mut api = OpenFeature::default();
        let old = Arc::default();
        api.set_provider_and_wait(provider("old", &old))
            .await
            .unwrap();
        api.set_provider_and_wait(provider("new", &Arc::default()))
            .await
            .unwrap();
        let log = Log::default();
        api.add_handler(ProviderEvent::Error, logger(&log, "api"));

        emitter_of(&old).emit(ProviderEvent::Error, EventDetails::default());

        assert!(log.lock().unwrap().is_empty());
        assert_eq!(api.provider_status().await, ProviderStatus::Ready);
    }

    #[tokio::test]
    async fn error_and_stale_handlers_run_immediately_when_state_matches() {
        let mut api = OpenFeature::default();
        let slot = Arc::default();
        api.set_provider_and_wait(provider("p", &slot))
            .await
            .unwrap();
        let client = api.create_client();
        let log = Log::default();

        emitter_of(&slot).emit(ProviderEvent::Error, EventDetails::default());
        api.add_handler(ProviderEvent::Error, logger(&log, "api-error"));
        client.add_handler(ProviderEvent::Error, logger(&log, "client-error"));
        client.add_handler(ProviderEvent::Ready, logger(&log, "client-ready"));
        assert_eq!(*log.lock().unwrap(), vec!["api-error:p", "client-error:p"]);
        log.lock().unwrap().clear();

        emitter_of(&slot).emit(ProviderEvent::Stale, EventDetails::default());
        log.lock().unwrap().clear();
        api.add_handler(ProviderEvent::Stale, logger(&log, "api-stale"));
        client.add_handler(ProviderEvent::Stale, logger(&log, "client-stale"));
        assert_eq!(*log.lock().unwrap(), vec!["api-stale:p", "client-stale:p"]);
    }

    #[tokio::test]
    async fn api_handler_runs_immediately_for_named_providers() {
        let mut api = OpenFeature::default();
        api.set_named_provider_and_wait("a", provider("a", &Arc::default()))
            .await
            .unwrap();
        api.set_named_provider_and_wait("b", provider("b", &Arc::default()))
            .await
            .unwrap();

        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, logger(&log, "api"));

        let mut seen = log.lock().unwrap().clone();
        seen.sort();
        assert_eq!(seen, vec!["api:a", "api:b"]);
    }

    #[tokio::test]
    async fn unbound_client_follows_default_then_its_named_provider() {
        let mut api = OpenFeature::default();
        let default = Arc::default();
        api.set_provider_and_wait(provider("default", &default))
            .await
            .unwrap();
        let client = api.create_named_client("late");
        let log = Log::default();
        client.add_handler(ProviderEvent::Ready, logger(&log, "ready"));
        client.add_handler(ProviderEvent::ConfigurationChanged, logger(&log, "changed"));
        assert_eq!(*log.lock().unwrap(), vec!["ready:default"]);

        let named = Arc::default();
        api.set_named_provider_and_wait("late", provider("late", &named))
            .await
            .unwrap();
        emitter_of(&default).emit(ProviderEvent::ConfigurationChanged, EventDetails::default());
        emitter_of(&named).emit(ProviderEvent::ConfigurationChanged, EventDetails::default());

        assert_eq!(
            *log.lock().unwrap(),
            vec!["ready:default", "ready:late", "changed:late"]
        );
    }

    #[tokio::test]
    async fn panicking_handler_is_contained_when_run_immediately() {
        let mut api = OpenFeature::default();
        api.set_provider_and_wait(provider("p", &Arc::default()))
            .await
            .unwrap();

        let log = Log::default();
        api.add_handler(ProviderEvent::Ready, |_: &EventDetails| panic!("api"));
        api.create_client()
            .add_handler(ProviderEvent::Ready, |_: &EventDetails| panic!("client"));
        api.add_handler(ProviderEvent::Ready, logger(&log, "after"));

        assert_eq!(*log.lock().unwrap(), vec!["after:p"]);
    }

    #[spec(
        number = "5.2.7",
        text = "The API and client MUST provide a function allowing the removal of event handlers."
    )]
    #[tokio::test]
    async fn removed_handlers_do_not_run() {
        let mut api = OpenFeature::default();
        let slot = Arc::default();
        api.set_provider_and_wait(provider("p", &slot))
            .await
            .unwrap();
        let client = api.create_client();
        let log = Log::default();
        let api_handler = api.add_handler(ProviderEvent::Stale, logger(&log, "api"));
        let client_handler = client.add_handler(ProviderEvent::Stale, logger(&log, "client"));
        client.add_handler(ProviderEvent::Stale, logger(&log, "kept"));

        api.remove_handler(api_handler);
        client.remove_handler(client_handler);
        emitter_of(&slot).emit(ProviderEvent::Stale, EventDetails::default());

        assert_eq!(*log.lock().unwrap(), vec!["kept:p"]);
    }

    #[tokio::test]
    async fn provider_holding_its_emitter_is_dropped_with_the_api() {
        struct DropFlag(Arc<std::sync::atomic::AtomicBool>);
        impl Drop for DropFlag {
            fn drop(&mut self) {
                self.0.store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }

        let dropped = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = DropFlag(dropped.clone());
        let mut provider = MockFeatureProvider::new();
        let emitter = Arc::new(Mutex::new(None));
        provider
            .expect_set_event_emitter()
            .returning(move |new_emitter| {
                let _ = &flag;
                *emitter.lock().unwrap() = Some(new_emitter);
            });
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));

        let mut api = OpenFeature::default();
        api.set_provider_and_wait(provider).await.unwrap();
        drop(api);

        assert!(dropped.load(std::sync::atomic::Ordering::SeqCst));
    }
}
