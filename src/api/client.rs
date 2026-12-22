use std::{future::Future, pin::Pin, sync::Arc};

use crate::{
    provider::{FeatureProvider, ResolutionDetails},
    EvaluationContext, EvaluationDetails, EvaluationError, EvaluationErrorCode, EvaluationOptions,
    EvaluationResult, EventDetails, EventHandlerId, Hook, HookContext, HookData, HookHints,
    HookWrapper, ProviderEvent, StructValue, TrackingEventDetails, Value,
};

use super::{
    global_evaluation_context::GlobalEvaluationContext, global_hooks::GlobalHooks,
    provider_registry::ProviderRegistry,
};

/// The metadata of OpenFeature client.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct ClientMetadata {
    /// The name of client.
    pub name: String,
}

/// The OpenFeature client.
/// Create it through the [`OpenFeature`] struct.
#[allow(clippy::struct_field_names)]
pub struct Client {
    metadata: ClientMetadata,
    provider_registry: ProviderRegistry,
    evaluation_context: EvaluationContext,
    global_evaluation_context: GlobalEvaluationContext,
    global_hooks: GlobalHooks,

    client_hooks: Vec<HookWrapper>,
}

impl Client {
    /// Create a new [`Client`] instance.
    pub fn new(
        name: impl Into<String>,
        global_evaluation_context: GlobalEvaluationContext,
        global_hooks: GlobalHooks,
        provider_registry: ProviderRegistry,
    ) -> Self {
        Self {
            metadata: ClientMetadata { name: name.into() },
            global_evaluation_context,
            global_hooks,
            provider_registry,
            evaluation_context: EvaluationContext::default(),
            client_hooks: Vec::new(),
        }
    }

    /// Return the metadata of current client.
    pub fn metadata(&self) -> &ClientMetadata {
        &self.metadata
    }

    /// Set evaluation context to the client.
    pub fn set_evaluation_context(&mut self, evaluation_context: EvaluationContext) {
        self.evaluation_context = evaluation_context;
    }

    /// Add a handler for `event`, emitted by the provider this client uses, and return its id for
    /// [`Self::remove_handler`].
    ///
    /// The handler also runs at once if that provider is already in the state `event` leads to,
    /// such as READY. Handlers persist across provider changes.
    ///
    /// Handlers run synchronously, normally on the thread that emits the event. Keep them short,
    /// and spawn heavy work. See [`OpenFeature::add_handler`](crate::OpenFeature::add_handler).
    pub fn add_handler<F>(&self, event: ProviderEvent, handler: F) -> EventHandlerId
    where
        F: Fn(&EventDetails) + Send + Sync + 'static,
    {
        self.provider_registry
            .add_client_handler(&self.metadata.name, event, Arc::new(handler))
    }

    /// Remove a handler added by [`Self::add_handler`]. An event that was already being processed
    /// may still run it once.
    pub fn remove_handler(&self, id: EventHandlerId) {
        self.provider_registry.remove_handler(id);
    }

    /// Track a user action, associating it with the given `event_name` and optional tracking
    /// `details` (spec 6.1.1).
    ///
    /// The provided `context` is merged with the client and global evaluation contexts (with the
    /// same precedence as flag evaluation) before being handed to the provider. This is a
    /// fire-and-forget operation and returns no value; providers that do not support tracking
    /// ignore it.
    pub async fn track(
        &self,
        event_name: &str,
        context: Option<&EvaluationContext>,
        details: Option<TrackingEventDetails>,
    ) {
        let context = self.merge_evaluation_context(context).await;
        let details = details.unwrap_or_default();

        self.get_provider()
            .await
            .track(event_name, &context, &details);
    }

    /// Evaluate given `flag_key` with corresponding `evaluation_context` and `evaluation_options`
    /// as a bool value.
    pub async fn get_bool_value(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<bool> {
        self.get_bool_details(flag_key, evaluation_context, evaluation_options)
            .await
            .map(|details| details.value)
    }

    /// Evaluate given `flag_key` with corresponding `evaluation_context` and `evaluation_options`
    /// as an int (i64) value.
    pub async fn get_int_value(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<i64> {
        self.get_int_details(flag_key, evaluation_context, evaluation_options)
            .await
            .map(|details| details.value)
    }

    /// Evaluate given `flag_key` with corresponding `evaluation_context` and `evaluation_options`
    /// as a float (f64) value.
    /// If the resolution fails, the `default_value` is returned.
    pub async fn get_float_value(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<f64> {
        self.get_float_details(flag_key, evaluation_context, evaluation_options)
            .await
            .map(|details| details.value)
    }

    /// Evaluate given `flag_key` with corresponding `evaluation_context` and `evaluation_options`
    /// as a string value.
    /// If the resolution fails, the `default_value` is returned.
    pub async fn get_string_value(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<String> {
        self.get_string_details(flag_key, evaluation_context, evaluation_options)
            .await
            .map(|details| details.value)
    }

    /// Evaluate given `flag_key` with corresponding `evaluation_context` and `evaluation_options`
    /// as a struct.
    /// If the resolution fails, the `default_value` is returned.
    /// The required type should implement [`From<StructValue>`] trait.
    pub async fn get_struct_value<T: TryFrom<StructValue>>(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<T> {
        let result = self
            .get_struct_details(flag_key, evaluation_context, evaluation_options)
            .await?;

        match T::try_from(result.value) {
            Ok(t) => Ok(t),
            Err(_) => Err(EvaluationError {
                code: EvaluationErrorCode::TypeMismatch,
                message: Some("Unable to cast value to required type".to_string()),
            }),
        }
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `evaluation_context` and
    /// `evaluation_options`.
    pub async fn get_bool_details(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<EvaluationDetails<bool>> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            &context,
            evaluation_options,
            call_resolve_bool_value,
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `evaluation_context` and
    /// `evaluation_options`.
    pub async fn get_int_details(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<EvaluationDetails<i64>> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            &context,
            evaluation_options,
            call_resolve_int_value,
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `evaluation_context` and
    /// `evaluation_options`.
    pub async fn get_float_details(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<EvaluationDetails<f64>> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            &context,
            evaluation_options,
            call_resolve_float_value,
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `evaluation_context` and
    /// `evaluation_options`.
    pub async fn get_string_details(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<EvaluationDetails<String>> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            &context,
            evaluation_options,
            call_resolve_string_value,
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `evaluation_context` and
    /// `evaluation_options`.
    pub async fn get_struct_details<T: TryFrom<StructValue>>(
        &self,
        flag_key: &str,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationResult<EvaluationDetails<T>> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        let result = self
            .evaluate(
                flag_key,
                &context,
                evaluation_options,
                call_resolve_struct_value,
            )
            .await?;

        match T::try_from(result.value) {
            Ok(value) => Ok(EvaluationDetails {
                flag_key: flag_key.to_string(),
                value,
                reason: result.reason,
                variant: result.variant,
                flag_metadata: result.flag_metadata,
            }),
            Err(_) => Err(EvaluationError {
                code: EvaluationErrorCode::TypeMismatch,
                message: Some("Unable to cast value to required type".to_string()),
            }),
        }
    }

    async fn get_provider(&self) -> Arc<dyn FeatureProvider> {
        self.provider_registry.get(&self.metadata.name).await.get()
    }

    /// Merge provided `flag_evaluation_context` (that is passed when evaluating a flag) with
    /// client and global evaluation context.
    async fn merge_evaluation_context(
        &self,
        flag_evaluation_context: Option<&EvaluationContext>,
    ) -> EvaluationContext {
        let mut context = match flag_evaluation_context {
            Some(c) => c.clone(),
            None => EvaluationContext::default(),
        };

        context.merge_missing(&self.evaluation_context);

        let global_evaluation_context = self.global_evaluation_context.get().await;

        context.merge_missing(&global_evaluation_context);

        context
    }
}

impl Client {
    /// Add a hook to the client.
    #[must_use]
    pub fn with_hook<T: Hook>(mut self, hook: T) -> Self {
        self.client_hooks.push(HookWrapper::new(hook));
        self
    }

    /// Add logging hook to the client.
    #[must_use]
    pub fn with_logging_hook(self, include_evaluation_context: bool) -> Self {
        self.with_hook(crate::LoggingHook {
            include_evaluation_context,
        })
    }

    async fn evaluate<T>(
        &self,
        flag_key: &str,
        context: &EvaluationContext,
        evaluation_options: Option<&EvaluationOptions>, // INFO: Invocation
        resolve: impl for<'a> FnOnce(
            &'a dyn FeatureProvider,
            &'a str,
            &'a EvaluationContext,
        ) -> Pin<
            Box<dyn Future<Output = EvaluationResult<ResolutionDetails<T>>> + Send + 'a>,
        >,
    ) -> EvaluationResult<EvaluationDetails<T>>
    where
        T: Into<Value> + Clone + Default,
    {
        let provider = self.get_provider().await;
        let hints = evaluation_options.map(|options| &options.hints);

        let default: Value = T::default().into();

        // INFO: Copy the global hooks so that no lock is held while hooks run. A hook can then
        // call `OpenFeature::shutdown`, which clears the global hooks.
        let global_hooks = self.global_hooks.get().await.clone();
        let client_hooks = &self.client_hooks[..];
        let invocation_hooks: &[HookWrapper] = evaluation_options
            .map(|options| options.hooks.as_ref())
            .unwrap_or_default();
        let provider_hooks = provider.hooks();

        // INFO: API(global), Client, Invocation, Provider
        // https://github.com/open-feature/spec/blob/main/specification/sections/04-hooks.md#requirement-442
        //
        // INFO: Each hook instance gets its own `HookData`, shared across that hook's stages for
        // this evaluation, isolated from every other hook. An empty `HookData` does not allocate
        // its map, and neither does this `Vec` when there are no hooks.
        // https://github.com/open-feature/spec/blob/main/specification/sections/04-hooks.md#46-hook-data
        let hooks: Vec<(&HookWrapper, HookData)> = global_hooks
            .iter()
            .chain(client_hooks.iter())
            .chain(invocation_hooks.iter())
            .chain(provider_hooks.iter())
            .map(|hook| (hook, HookData::default()))
            .collect();

        // INFO: (hook, its data) in before order: API(global), Client, Invocation, Provider
        let before_hooks = || hooks.iter().map(|(hook, data)| (*hook, data));

        // INFO: Hooks called after the resolution are in reverse order
        // Provider, Invocation, Client, API(global)
        let after_hooks = || before_hooks().rev();

        // INFO: `data` is repointed at each hook's own `HookData` right before that hook is
        // invoked, so no hook ever observes this instance.
        let unused_hook_data = HookData::default();
        let mut hook_context = HookContext {
            flag_key,
            flag_type: default.get_type(),
            client_metadata: self.metadata.clone(),
            provider_metadata: provider.metadata().clone(),
            evaluation_context: context,
            default_value: Some(default),
            data: &unused_hook_data,
        };

        let (context, result) = self
            .before_hooks(before_hooks(), &hook_context, hints)
            .await;
        hook_context.evaluation_context = &context;

        // INFO: Result of the resolution or error reason with default value
        // This bind is defined here to minimize cloning of the `Value`
        let evaluation_details;

        if let Err(error) = result {
            self.error_hooks(after_hooks(), &mut hook_context, &error, hints)
                .await;
            evaluation_details = EvaluationDetails::error_reason(flag_key, T::default());
            self.finally_hooks(after_hooks(), &mut hook_context, &evaluation_details, hints)
                .await;

            return Err(error);
        }

        // INFO: Run the resolution
        let result = resolve(&*provider, flag_key, &context)
            .await
            .map(|details| details.into_evaluation_details(flag_key));

        // INFO: Run the after hooks
        match result {
            Ok(ref details) => {
                let details = details.clone().into_value();
                if let Err(error) = self
                    .after_hooks(after_hooks(), &mut hook_context, &details, hints)
                    .await
                {
                    evaluation_details = EvaluationDetails::error_reason(flag_key, T::default());
                    self.error_hooks(after_hooks(), &mut hook_context, &error, hints)
                        .await;
                } else {
                    evaluation_details = details;
                }
            }
            Err(ref error) => {
                evaluation_details = EvaluationDetails::error_reason(flag_key, T::default());
                self.error_hooks(after_hooks(), &mut hook_context, error, hints)
                    .await;
            }
        }

        self.finally_hooks(after_hooks(), &mut hook_context, &evaluation_details, hints)
            .await;

        result
    }

    async fn before_hooks<'a, I>(
        &self,
        hooks: I,
        hook_context: &HookContext<'_>,
        hints: Option<&HookHints>,
    ) -> (EvaluationContext, EvaluationResult<()>)
    where
        I: Iterator<Item = (&'a HookWrapper, &'a HookData)>,
    {
        let mut context = hook_context.evaluation_context.clone();
        for (hook, data) in hooks {
            let invoke_hook_context = HookContext {
                evaluation_context: &context,
                data,
                ..hook_context.clone()
            };
            match hook.before(&invoke_hook_context, hints).await {
                Ok(Some(output)) => context = output,
                Ok(None) => { /* INFO: just continue execution */ }
                Err(error) => {
                    drop(invoke_hook_context);
                    context.merge_missing(hook_context.evaluation_context);
                    return (context, Err(error));
                }
            }
        }

        context.merge_missing(hook_context.evaluation_context);
        (context, Ok(()))
    }

    async fn after_hooks<'a, I>(
        &self,
        hooks: I,
        hook_context: &mut HookContext<'a>,
        details: &EvaluationDetails<Value>,
        hints: Option<&HookHints>,
    ) -> EvaluationResult<()>
    where
        I: Iterator<Item = (&'a HookWrapper, &'a HookData)>,
    {
        for (hook, data) in hooks {
            hook_context.data = data;
            hook.after(hook_context, details, hints).await?;
        }

        Ok(())
    }

    async fn error_hooks<'a, I>(
        &self,
        hooks: I,
        hook_context: &mut HookContext<'a>,
        error: &EvaluationError,
        hints: Option<&HookHints>,
    ) where
        I: Iterator<Item = (&'a HookWrapper, &'a HookData)>,
    {
        for (hook, data) in hooks {
            hook_context.data = data;
            hook.error(hook_context, error, hints).await;
        }
    }

    async fn finally_hooks<'a, I>(
        &self,
        hooks: I,
        hook_context: &mut HookContext<'a>,
        evaluation_details: &EvaluationDetails<Value>,
        hints: Option<&HookHints>,
    ) where
        I: Iterator<Item = (&'a HookWrapper, &'a HookData)>,
    {
        for (hook, data) in hooks {
            hook_context.data = data;
            hook.finally(hook_context, evaluation_details, hints).await;
        }
    }
}

impl<T> ResolutionDetails<T> {
    fn into_evaluation_details(self, flag_key: impl Into<String>) -> EvaluationDetails<T> {
        EvaluationDetails {
            flag_key: flag_key.into(),
            value: self.value,
            reason: self.reason,
            variant: self.variant,
            flag_metadata: self.flag_metadata.unwrap_or_default(),
        }
    }
}

fn call_resolve_bool_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<bool>>> + Send + 'a>> {
    Box::pin(async move { provider.resolve_bool_value(flag_key, context).await })
}

fn call_resolve_int_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<i64>>> + Send + 'a>> {
    Box::pin(async move { provider.resolve_int_value(flag_key, context).await })
}

fn call_resolve_float_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<f64>>> + Send + 'a>> {
    Box::pin(async move { provider.resolve_float_value(flag_key, context).await })
}

fn call_resolve_string_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<String>>> + Send + 'a>> {
    Box::pin(async move { provider.resolve_string_value(flag_key, context).await })
}

fn call_resolve_struct_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<StructValue>>> + Send + 'a>> {
    Box::pin(async move { provider.resolve_struct_value(flag_key, context).await })
}

#[cfg(test)]
mod tests {

    use spec::spec;

    use crate::{
        api::{
            global_evaluation_context::GlobalEvaluationContext, global_hooks::GlobalHooks,
            provider_registry::ProviderRegistry,
        },
        provider::{
            FeatureProvider, MockFeatureProvider, NoOpProvider, ProviderMetadata, ResolutionDetails,
        },
        Client, EvaluationContext, EvaluationReason, FlagMetadata, StructValue,
        TrackingEventDetails, Value,
    };

    #[spec(
        number = "1.2.2",
        text = "The client interface MUST define a metadata member or accessor, containing an immutable name field or accessor of type string, which corresponds to the name value supplied during client creation."
    )]
    #[test]
    fn get_metadata_name() {
        assert_eq!(create_default_client().metadata().name, "no_op");
    }

    #[derive(PartialEq, Debug)]
    struct Student {
        id: i64,
        name: String,
    }

    impl TryFrom<StructValue> for Student {
        type Error = String;

        fn try_from(value: StructValue) -> Result<Self, Self::Error> {
            Ok(Student {
                id: value
                    .fields
                    .get("id")
                    .ok_or("id not provided")?
                    .as_i64()
                    .ok_or("id is not a valid number")?,
                name: value
                    .fields
                    .get("name")
                    .ok_or("name not provided")?
                    .as_str()
                    .ok_or("name is not a valid string")?
                    .to_string(),
            })
        }
    }

    #[spec(
        number = "1.3.1.1",
        text = "The client MUST provide methods for typed flag evaluation, including boolean, numeric, string, and structure, with parameters flag key (string, required), default value (boolean | number | string | structure, required), evaluation context (optional), and evaluation options (optional), which returns the flag value."
    )]
    #[spec(
        number = "1.3.3.1",
        text = "The client SHOULD provide functions for floating-point numbers and integers, consistent with language idioms."
    )]
    #[tokio::test]
    async fn get_value() {
        // Test bool.
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        provider
            .expect_resolve_bool_value()
            .return_const(Ok(ResolutionDetails::new(true)));

        provider
            .expect_resolve_int_value()
            .return_const(Ok(ResolutionDetails::new(123)));

        provider
            .expect_resolve_float_value()
            .return_const(Ok(ResolutionDetails::new(12.34)));

        provider
            .expect_resolve_string_value()
            .return_const(Ok(ResolutionDetails::new("Hello")));

        provider
            .expect_resolve_struct_value()
            .return_const(Ok(ResolutionDetails::new(
                StructValue::default()
                    .with_field("id", 100)
                    .with_field("name", "Alex"),
            )));

        let client = create_client(provider).await;

        assert_eq!(
            client.get_bool_value("key", None, None).await.unwrap(),
            true
        );

        assert_eq!(client.get_int_value("key", None, None).await.unwrap(), 123);

        assert_eq!(
            client.get_float_value("key", None, None).await.unwrap(),
            12.34
        );

        assert_eq!(
            client.get_string_value("", None, None).await.unwrap(),
            "Hello"
        );

        println!(
            "Result: {:?}",
            client.get_struct_value::<Value>("", None, None).await
        );

        assert_eq!(
            client
                .get_struct_value::<Student>("", None, None)
                .await
                .unwrap(),
            Student {
                id: 100,
                name: "Alex".to_string()
            }
        );
    }

    #[spec(
        number = "1.3.4",
        text = "The client SHOULD guarantee the returned value of any typed flag evaluation method is of the expected type. If the value returned by the underlying provider implementation does not match the expected type, it's to be considered abnormal execution, and the supplied default value should be returned."
    )]
    #[test]
    fn get_value_return_right_type_checked_by_type_system() {}

    #[spec(
        number = "1.4.1.1",
        text = "The client MUST provide methods for detailed flag value evaluation with parameters flag key (string, required), default value (boolean | number | string | structure, required), evaluation context (optional), and evaluation options (optional), which returns an evaluation details structure."
    )]
    #[spec(
        number = "1.4.3",
        text = "The evaluation details structure's value field MUST contain the evaluated flag value."
    )]
    #[spec(
        number = "1.4.4.1",
        text = "The evaluation details structure SHOULD accept a generic argument (or use an equivalent language feature) which indicates the type of the wrapped value field."
    )]
    #[spec(
        number = "1.4.5",
        text = "The evaluation details structure's flag key field MUST contain the flag key argument passed to the detailed flag evaluation method."
    )]
    #[spec(
        number = "1.4.6",
        text = "In cases of normal execution, the evaluation details structure's variant field MUST contain the value of the variant field in the flag resolution structure returned by the configured provider, if the field is set."
    )]
    #[spec(
        number = "1.4.7",
        text = "In cases of normal execution, the evaluation details structure's reason field MUST contain the value of the reason field in the flag resolution structure returned by the configured provider, if the field is set."
    )]
    #[spec(
        number = "1.4.12",
        text = "The client SHOULD provide asynchronous or non-blocking mechanisms for flag evaluation."
    )]
    #[tokio::test]
    async fn get_details() {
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
            .return_const(Ok(ResolutionDetails::builder()
                .value(123)
                .variant("Static")
                .reason(EvaluationReason::Static)
                .build()));

        let client = create_client(provider).await;

        let result = client.get_int_details("key", None, None).await.unwrap();

        assert_eq!(result.value, 123);
        assert_eq!(result.flag_key, "key");
        assert_eq!(result.reason, Some(EvaluationReason::Static));
        assert_eq!(result.variant, Some("Static".to_string()));
    }

    #[spec(
        number = "1.4.8",
        text = "In cases of abnormal execution, the evaluation details structure's error code field MUST contain an error code."
    )]
    #[spec(
        number = "1.4.9",
        text = "In cases of abnormal execution (network failure, unhandled error, etc) the reason field in the evaluation details SHOULD indicate an error."
    )]
    #[spec(
        number = "1.4.13",
        text = "In cases of abnormal execution, the evaluation details structure's error message field MAY contain a string containing additional details about the nature of the error."
    )]
    #[test]
    fn evaluation_details_contains_error_checked_by_type_system() {}

    #[spec(
        number = "1.4.10",
        text = "Methods, functions, or operations on the client MUST NOT throw exceptions, or otherwise abnormally terminate. Flag evaluation calls must always return the default value in the event of abnormal execution. Exceptions include functions or methods for the purposes for configuration or setup."
    )]
    #[test]
    fn evaluation_return_default_value_covered_by_result() {}

    #[spec(
        number = "1.4.14",
        text = "If the flag metadata field in the flag resolution structure returned by the configured provider is set, the evaluation details structure's flag metadata field MUST contain that value. Otherwise, it MUST contain an empty record."
    )]
    #[spec(
        number = "1.4.14.1",
        text = "Condition: Flag metadata MUST be immutable."
    )]
    #[tokio::test]
    async fn get_details_flag_metadata() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .return_const(Ok(ResolutionDetails::builder()
                .value(true)
                .flag_metadata(FlagMetadata::default().with_value("Type", "Bool"))
                .build()));

        let client = create_client(provider).await;

        let result = client.get_bool_details("", None, None).await.unwrap();

        assert_eq!(
            *result.flag_metadata.values.get("Type").unwrap(),
            "Bool".into()
        );
    }

    #[spec(
        number = "1.3.2.1",
        text = "The client MUST provide methods for typed flag evaluation, including boolean, numeric, string, and structure, with parameters flag key (string, required), default value (boolean | number | string | structure, required), and evaluation options (optional), which returns the flag value."
    )]
    #[spec(
        number = "1.4.2.1",
        text = "The client MUST provide methods for detailed flag value evaluation with parameters flag key (string, required), default value (boolean | number | string | structure, required), and evaluation options (optional), which returns an evaluation details structure."
    )]
    #[test]
    fn static_context_not_applicable() {}

    #[tokio::test]
    async fn with_hook() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));

        let client = create_client(provider).await;

        let client = client.with_hook(crate::LoggingHook::default());

        assert_eq!(client.client_hooks.len(), 1);
    }

    #[tokio::test]
    async fn with_logging_hook() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));

        let client = create_client(provider).await;

        let client = client.with_logging_hook(false);

        assert_eq!(client.client_hooks.len(), 1);
    }

    #[spec(
        number = "6.1.1.1",
        text = "The client MUST define a function for tracking the occurrence of a particular action or application state, with parameters tracking event name (string, required), evaluation context (optional) and tracking event details (optional), which returns nothing."
    )]
    #[spec(
        number = "6.1.3",
        text = "The evaluation context passed to the provider's track function MUST be merged in the order: API (global; lowest precedence) -> transaction -> client -> invocation (highest precedence), with duplicate values being overwritten."
    )]
    #[tokio::test]
    async fn track_forwards_merged_context_and_details_to_provider() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_set_event_emitter().return_const(());
        provider.expect_emits_lifecycle_events().return_const(false);
        provider.expect_initialize().returning(|_| Ok(()));
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        provider
            .expect_track()
            .withf(|event_name, context, details| {
                event_name == "checkout"
                    // Each level contributes a field of its own, so a level missing from the
                    // merge surfaces here as an absent key.
                    && context.custom_fields.contains_key("global_field")
                    && context.custom_fields.contains_key("client_field")
                    && context.custom_fields.contains_key("invocation_field")
                    // All three levels also set `level`. Invocation has the highest
                    // precedence, so an inverted merge order surfaces here as "global" or
                    // "client" (spec 6.1.3).
                    && context
                        .custom_fields
                        .get("level")
                        .and_then(|value| value.as_str())
                        == Some("invocation")
                    && details.value == Some(49.99)
            })
            .times(1)
            .return_const(());

        let global = EvaluationContext::default()
            .with_custom_field("global_field", "global")
            .with_custom_field("level", "global");
        let mut client = create_client_with_global_context(provider, global).await;

        client.set_evaluation_context(
            EvaluationContext::default()
                .with_custom_field("client_field", "client")
                .with_custom_field("level", "client"),
        );

        let invocation = EvaluationContext::default()
            .with_custom_field("invocation_field", "invocation")
            .with_custom_field("level", "invocation");
        let details = TrackingEventDetails::builder().value(49.99).build();

        client
            .track("checkout", Some(&invocation), Some(details))
            .await;
    }

    // The Rust SDK is dynamic-context, so the static-context tracking variant does not apply.
    #[spec(
        number = "6.1.2.1",
        text = "The client MUST define a function for tracking the occurrence of a particular action or application state, with parameters tracking event name (string, required) and tracking event details (optional), which returns nothing."
    )]
    #[test]
    fn static_context_tracking_not_applicable() {}

    #[spec(
        number = "6.1.4",
        text = "If the client's track function is called and the associated provider does not implement tracking, the client's track function MUST no-op."
    )]
    #[tokio::test]
    async fn track_is_noop_when_provider_does_not_implement_tracking() {
        // `NoOpProvider` does not override `track`, so it uses the default no-op implementation.
        let client = create_client(NoOpProvider::default()).await;
        let before = client.get_bool_value("flag", None, None).await;

        // Both shapes must be inert: with details, and with the optional details omitted.
        client
            .track(
                "checkout",
                None,
                Some(TrackingEventDetails::builder().value(1.0).build()),
            )
            .await;
        client.track("checkout", None, None).await;

        // No-op means nothing observable changed: the same evaluation still yields the same
        // outcome, so tracking neither errored, poisoned the provider lock, nor replaced the
        // provider.
        let after = client.get_bool_value("flag", None, None).await;
        assert_eq!(before, after);
    }

    fn create_default_client() -> Client {
        Client::new(
            "no_op",
            GlobalEvaluationContext::default(),
            GlobalHooks::default(),
            ProviderRegistry::default(),
        )
    }

    async fn create_client(provider: impl FeatureProvider) -> Client {
        let provider_registry = ProviderRegistry::default();
        provider_registry
            .set_named("custom", provider)
            .await
            .unwrap();

        Client::new(
            "custom",
            GlobalEvaluationContext::default(),
            GlobalHooks::default(),
            provider_registry,
        )
    }

    /// As [`create_client`], but with a non-empty global evaluation context, so tests can
    /// exercise the lowest-precedence level of the context merge.
    async fn create_client_with_global_context(
        provider: impl FeatureProvider,
        global_evaluation_context: EvaluationContext,
    ) -> Client {
        let provider_registry = ProviderRegistry::default();
        provider_registry
            .set_named("custom", provider)
            .await
            .unwrap();

        Client::new(
            "custom",
            GlobalEvaluationContext::new(global_evaluation_context),
            GlobalHooks::default(),
            provider_registry,
        )
    }
}
