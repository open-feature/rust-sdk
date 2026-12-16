use std::{future::Future, pin::Pin, sync::Arc};

use crate::{
    provider::{FeatureProvider, ResolutionDetails},
    EvaluationContext, EvaluationDetails, EvaluationError, EvaluationErrorCode, EvaluationOptions,
    EvaluationResult, Hook, HookContext, HookData, HookHints, HookWrapper, StructValue, Value,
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

    /// Evaluate given `flag_key` with corresponding `default_value`, `evaluation_context`
    /// and `evaluation_options` as a bool value.
    ///
    /// The evaluation never fails: if the resolution fails, the `default_value` is returned.
    pub async fn get_bool_value(
        &self,
        flag_key: &str,
        default_value: bool,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> bool {
        self.get_bool_details(
            flag_key,
            default_value,
            evaluation_context,
            evaluation_options,
        )
        .await
        .value
    }

    /// Evaluate given `flag_key` with corresponding `default_value`, `evaluation_context`
    /// and `evaluation_options` as an int (i64) value.
    ///
    /// The evaluation never fails: if the resolution fails, the `default_value` is returned.
    pub async fn get_int_value(
        &self,
        flag_key: &str,
        default_value: i64,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> i64 {
        self.get_int_details(
            flag_key,
            default_value,
            evaluation_context,
            evaluation_options,
        )
        .await
        .value
    }

    /// Evaluate given `flag_key` with corresponding `default_value`, `evaluation_context`
    /// and `evaluation_options` as a float (f64) value.
    ///
    /// The evaluation never fails: if the resolution fails, the `default_value` is returned.
    pub async fn get_float_value(
        &self,
        flag_key: &str,
        default_value: f64,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> f64 {
        self.get_float_details(
            flag_key,
            default_value,
            evaluation_context,
            evaluation_options,
        )
        .await
        .value
    }

    /// Evaluate given `flag_key` with corresponding `default_value`, `evaluation_context`
    /// and `evaluation_options` as a string value.
    ///
    /// The evaluation never fails: if the resolution fails, the `default_value` is returned.
    pub async fn get_string_value(
        &self,
        flag_key: &str,
        default_value: impl Into<String>,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> String {
        self.get_string_details(
            flag_key,
            default_value,
            evaluation_context,
            evaluation_options,
        )
        .await
        .value
    }

    /// Evaluate given `flag_key` with corresponding `default_value`, `evaluation_context`
    /// and `evaluation_options` as a struct.
    ///
    /// `T` must implement `TryFrom<StructValue>` (to decode the resolved value),
    /// `TryInto<StructValue>` (to pass `default_value` to the provider and hooks; a
    /// `From<T> for StructValue` implementation is enough), and `Clone`.
    ///
    /// If `default_value` cannot be converted to a `StructValue`, the provider and hooks
    /// are not called, and the `default_value` is returned.
    ///
    /// The evaluation never fails: if the resolution fails, or the resolved value cannot be
    /// cast to the required type, the `default_value` is returned.
    pub async fn get_struct_value<T: TryFrom<StructValue> + TryInto<StructValue> + Clone>(
        &self,
        flag_key: &str,
        default_value: T,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> T {
        self.get_struct_details(
            flag_key,
            default_value,
            evaluation_context,
            evaluation_options,
        )
        .await
        .value
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `default_value`,
    /// `evaluation_context` and `evaluation_options`.
    ///
    /// The evaluation never fails: if the resolution fails, the returned details hold the
    /// `default_value`, with reason [`EvaluationReason::Error`](crate::EvaluationReason::Error)
    /// and the error code and message of the failure.
    pub async fn get_bool_details(
        &self,
        flag_key: &str,
        default_value: bool,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationDetails<bool> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            default_value,
            &context,
            evaluation_options,
            call_resolve_bool_value,
            |_| Ok(()),
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `default_value`,
    /// `evaluation_context` and `evaluation_options`.
    ///
    /// The evaluation never fails: if the resolution fails, the returned details hold the
    /// `default_value`, with reason [`EvaluationReason::Error`](crate::EvaluationReason::Error)
    /// and the error code and message of the failure.
    pub async fn get_int_details(
        &self,
        flag_key: &str,
        default_value: i64,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationDetails<i64> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            default_value,
            &context,
            evaluation_options,
            call_resolve_int_value,
            |_| Ok(()),
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `default_value`,
    /// `evaluation_context` and `evaluation_options`.
    ///
    /// The evaluation never fails: if the resolution fails, the returned details hold the
    /// `default_value`, with reason [`EvaluationReason::Error`](crate::EvaluationReason::Error)
    /// and the error code and message of the failure.
    pub async fn get_float_details(
        &self,
        flag_key: &str,
        default_value: f64,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationDetails<f64> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            default_value,
            &context,
            evaluation_options,
            call_resolve_float_value,
            |_| Ok(()),
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `default_value`,
    /// `evaluation_context` and `evaluation_options`.
    ///
    /// The evaluation never fails: if the resolution fails, the returned details hold the
    /// `default_value`, with reason [`EvaluationReason::Error`](crate::EvaluationReason::Error)
    /// and the error code and message of the failure.
    pub async fn get_string_details(
        &self,
        flag_key: &str,
        default_value: impl Into<String>,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationDetails<String> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        self.evaluate(
            flag_key,
            default_value.into(),
            &context,
            evaluation_options,
            |provider, flag_key, default_value: &String, context| {
                call_resolve_string_value(provider, flag_key, default_value.as_str(), context)
            },
            |_| Ok(()),
        )
        .await
    }

    /// Return the [`EvaluationDetails`] with given `flag_key`, `default_value`,
    /// `evaluation_context` and `evaluation_options`.
    ///
    /// `T` must implement `TryFrom<StructValue>` (to decode the resolved value),
    /// `TryInto<StructValue>` (to pass `default_value` to the provider and hooks; a
    /// `From<T> for StructValue` implementation is enough), and `Clone`.
    ///
    /// If `default_value` cannot be converted to a `StructValue`, the provider and hooks
    /// are not called, and the details carry `TYPE_MISMATCH`.
    ///
    /// The evaluation never fails: if the resolution fails, or the resolved value cannot be
    /// cast to the required type, the returned details hold the `default_value`, with reason
    /// [`EvaluationReason::Error`](crate::EvaluationReason::Error) and the error code and
    /// message of the failure.
    pub async fn get_struct_details<T: TryFrom<StructValue> + TryInto<StructValue> + Clone>(
        &self,
        flag_key: &str,
        default_value: T,
        evaluation_context: Option<&EvaluationContext>,
        evaluation_options: Option<&EvaluationOptions>,
    ) -> EvaluationDetails<T> {
        let context = self.merge_evaluation_context(evaluation_context).await;

        let struct_default: StructValue = match default_value.clone().try_into() {
            Ok(value) => value,
            Err(_) => {
                return EvaluationDetails::error(
                    flag_key,
                    default_value,
                    &EvaluationError {
                        code: EvaluationErrorCode::TypeMismatch,
                        message: Some(
                            "Unable to convert default value to struct value".to_string(),
                        ),
                    },
                );
            }
        };

        let result = self
            .evaluate(
                flag_key,
                struct_default,
                &context,
                evaluation_options,
                call_resolve_struct_value,
                |value: &StructValue| {
                    T::try_from(value.clone())
                        .map(|_| ())
                        .map_err(|_| EvaluationError {
                            code: EvaluationErrorCode::TypeMismatch,
                            message: Some("Unable to cast value to required type".to_string()),
                        })
                },
            )
            .await;

        if result.error_code.is_some() {
            return EvaluationDetails {
                flag_key: result.flag_key,
                value: default_value,
                reason: result.reason,
                variant: result.variant,
                flag_metadata: result.flag_metadata,
                error_code: result.error_code,
                error_message: result.error_message,
            };
        }

        if let Ok(value) = T::try_from(result.value) {
            EvaluationDetails {
                flag_key: result.flag_key,
                value,
                reason: result.reason,
                variant: result.variant,
                flag_metadata: result.flag_metadata,
                error_code: result.error_code,
                error_message: result.error_message,
            }
        } else {
            let mut details = EvaluationDetails::error(
                result.flag_key,
                default_value,
                &EvaluationError {
                    code: EvaluationErrorCode::TypeMismatch,
                    message: Some("Unable to cast value to required type".to_string()),
                },
            );
            details.flag_metadata = result.flag_metadata;
            details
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
        default_value: T,
        context: &EvaluationContext,
        evaluation_options: Option<&EvaluationOptions>, // INFO: Invocation
        resolve: impl for<'a> FnOnce(
            &'a dyn FeatureProvider,
            &'a str,
            &'a T,
            &'a EvaluationContext,
        ) -> Pin<
            Box<dyn Future<Output = EvaluationResult<ResolutionDetails<T>>> + Send + 'a>,
        >,
        validate: impl FnOnce(&T) -> EvaluationResult<()>,
    ) -> EvaluationDetails<T>
    where
        T: Into<Value> + Clone,
    {
        let provider = self.get_provider().await;
        let hints = evaluation_options.map(|options| &options.hints);

        let default: Value = default_value.clone().into();

        let global_hooks = self.global_hooks.get().await;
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
        if let Err(error) = result {
            self.error_hooks(after_hooks(), &mut hook_context, &error, hints)
                .await;
            let evaluation_details = EvaluationDetails::error(flag_key, default_value, &error);
            self.finally_hooks(
                after_hooks(),
                &mut hook_context,
                &evaluation_details.clone().into_value(),
                hints,
            )
            .await;

            return evaluation_details;
        }

        // INFO: Run the resolution
        let result = resolve(&*provider, flag_key, &default_value, &context)
            .await
            .map(|details| details.into_evaluation_details(flag_key));

        // INFO: Run the after hooks
        match result {
            Ok(details) => {
                let value_details = details.clone().into_value();
                let after_result = match validate(&details.value) {
                    Ok(()) => {
                        self.after_hooks(after_hooks(), &mut hook_context, &value_details, hints)
                            .await
                    }
                    Err(error) => Err(error),
                };
                if let Err(error) = after_result {
                    self.error_hooks(after_hooks(), &mut hook_context, &error, hints)
                        .await;
                    let mut evaluation_details =
                        EvaluationDetails::error(flag_key, default_value, &error);
                    evaluation_details.flag_metadata = details.flag_metadata;
                    self.finally_hooks(
                        after_hooks(),
                        &mut hook_context,
                        &evaluation_details.clone().into_value(),
                        hints,
                    )
                    .await;

                    evaluation_details
                } else {
                    self.finally_hooks(after_hooks(), &mut hook_context, &value_details, hints)
                        .await;

                    details
                }
            }
            Err(error) => {
                let evaluation_details = EvaluationDetails::error(flag_key, default_value, &error);
                self.error_hooks(after_hooks(), &mut hook_context, &error, hints)
                    .await;
                self.finally_hooks(
                    after_hooks(),
                    &mut hook_context,
                    &evaluation_details.clone().into_value(),
                    hints,
                )
                .await;

                evaluation_details
            }
        }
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
            error_code: None,
            error_message: None,
        }
    }
}

fn call_resolve_bool_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    default_value: &'a bool,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<bool>>> + Send + 'a>> {
    Box::pin(async move {
        provider
            .resolve_bool_value(flag_key, *default_value, context)
            .await
    })
}

fn call_resolve_int_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    default_value: &'a i64,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<i64>>> + Send + 'a>> {
    Box::pin(async move {
        provider
            .resolve_int_value(flag_key, *default_value, context)
            .await
    })
}

fn call_resolve_float_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    default_value: &'a f64,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<f64>>> + Send + 'a>> {
    Box::pin(async move {
        provider
            .resolve_float_value(flag_key, *default_value, context)
            .await
    })
}

fn call_resolve_string_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    default_value: &'a str,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<String>>> + Send + 'a>> {
    Box::pin(async move {
        provider
            .resolve_string_value(flag_key, default_value, context)
            .await
    })
}

fn call_resolve_struct_value<'a>(
    provider: &'a dyn FeatureProvider,
    flag_key: &'a str,
    default_value: &'a StructValue,
    context: &'a EvaluationContext,
) -> Pin<Box<dyn Future<Output = EvaluationResult<ResolutionDetails<StructValue>>> + Send + 'a>> {
    Box::pin(async move {
        provider
            .resolve_struct_value(flag_key, default_value, context)
            .await
    })
}

#[cfg(test)]
mod tests {

    use std::sync::{Arc, Mutex};

    use spec::spec;

    use crate::{
        api::{
            global_evaluation_context::GlobalEvaluationContext, global_hooks::GlobalHooks,
            provider_registry::ProviderRegistry,
        },
        provider::{
            FeatureProvider, MockFeatureProvider, NoOpProvider, ProviderMetadata, ResolutionDetails,
        },
        Client, EvaluationContext, EvaluationDetails, EvaluationError, EvaluationErrorCode,
        EvaluationReason, FlagMetadata, Hook, HookContext, HookHints, StructValue, Value,
    };

    #[spec(
        number = "1.2.2",
        text = "The client interface MUST define a metadata member or accessor, containing an immutable name field or accessor of type string, which corresponds to the name value supplied during client creation."
    )]
    #[test]
    fn get_metadata_name() {
        assert_eq!(create_default_client().metadata().name, "no_op");
    }

    #[derive(Clone, PartialEq, Debug)]
    struct Student {
        id: i64,
        name: String,
    }

    impl TryFrom<Student> for StructValue {
        type Error = String;

        fn try_from(value: Student) -> Result<Self, Self::Error> {
            Ok(StructValue::default()
                .with_field("id", value.id)
                .with_field("name", value.name))
        }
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
        provider.expect_initialize().returning(|_| {});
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

        assert_eq!(client.get_bool_value("key", false, None, None).await, true);

        assert_eq!(client.get_int_value("key", 0, None, None).await, 123);

        assert_eq!(client.get_float_value("key", 0.0, None, None).await, 12.34);

        assert_eq!(
            client.get_string_value("", String::new(), None, None).await,
            "Hello"
        );

        println!(
            "Result: {:?}",
            client
                .get_struct_value::<StructValue>("", StructValue::default(), None, None)
                .await
        );

        assert_eq!(
            client
                .get_struct_value::<Student>(
                    "",
                    Student {
                        id: 0,
                        name: String::new()
                    },
                    None,
                    None
                )
                .await,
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
        provider.expect_initialize().returning(|_| {});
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

        let result = client.get_int_details("key", 0, None, None).await;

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
    #[tokio::test]
    async fn evaluation_details_contain_error_on_failure() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));

        let client = create_client(provider).await;

        let result = client
            .get_bool_details("missing-flag", true, None, None)
            .await;

        assert_eq!(result.value, true);
        assert_eq!(result.flag_key, "missing-flag");
        assert_eq!(result.reason, Some(EvaluationReason::Error));
        assert_eq!(result.error_code, Some(EvaluationErrorCode::FlagNotFound));
        assert_eq!(result.error_message, Some("flag not found".to_string()));
    }

    #[spec(
        number = "1.4.10",
        text = "Methods, functions, or operations on the client MUST NOT throw exceptions, or otherwise abnormally terminate. Flag evaluation calls must always return the default value in the event of abnormal execution. Exceptions include functions or methods for the purposes for configuration or setup."
    )]
    #[tokio::test]
    async fn evaluation_returns_default_value_on_failure() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));
        provider
            .expect_resolve_int_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));
        provider
            .expect_resolve_float_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));
        provider
            .expect_resolve_string_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));
        provider
            .expect_resolve_struct_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));

        let client = create_client(provider).await;

        assert!(client.get_bool_value("key", true, None, None).await);
        assert_eq!(client.get_int_value("key", 42, None, None).await, 42);
        assert_eq!(client.get_float_value("key", 1.5, None, None).await, 1.5);
        assert_eq!(
            client.get_string_value("key", "fallback", None, None).await,
            "fallback"
        );

        let default_struct = StructValue::default().with_field("id", 7);
        assert_eq!(
            client
                .get_struct_value::<StructValue>("key", default_struct.clone(), None, None)
                .await,
            default_struct
        );

        let default_student = Student {
            id: 7,
            name: "Fallback".to_string(),
        };
        assert_eq!(
            client
                .get_struct_value::<Student>("key", default_student.clone(), None, None)
                .await,
            default_student
        );

        let details = client.get_int_details("key", 42, None, None).await;
        assert_eq!(details.value, 42);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::FlagNotFound));
        assert_eq!(details.error_message, Some("flag not found".to_string()));
    }

    struct DefaultRecordingHook {
        seen: Arc<Mutex<Vec<Option<Value>>>>,
    }

    #[async_trait::async_trait]
    impl Hook for DefaultRecordingHook {
        async fn before<'a>(
            &self,
            context: &HookContext<'a>,
            _hints: Option<&'a HookHints>,
        ) -> Result<Option<EvaluationContext>, EvaluationError> {
            self.seen
                .lock()
                .unwrap()
                .push(context.default_value.clone());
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
            _evaluation_details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) {
        }
    }

    #[spec(
        number = "4.1.1",
        text = "Hook context MUST provide: the flag key, flag value type, evaluation context, default value, and hook data."
    )]
    #[tokio::test]
    async fn hook_sees_caller_default_value() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .return_const(Ok(ResolutionDetails::new(true)));
        provider
            .expect_resolve_string_value()
            .return_const(Ok(ResolutionDetails::new("resolved")));

        let seen = Arc::new(Mutex::new(Vec::new()));
        let client = create_client(provider)
            .await
            .with_hook(DefaultRecordingHook {
                seen: Arc::clone(&seen),
            });

        assert!(client.get_bool_value("flag", true, None, None).await);
        assert_eq!(
            client
                .get_string_value("flag", "fallback", None, None)
                .await,
            "resolved"
        );

        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                Some(Value::Bool(true)),
                Some(Value::String("fallback".to_string())),
            ]
        );
    }

    #[spec(
        number = "2.2.1",
        text = "The feature provider interface MUST define methods to resolve flag values, with parameters flag key (string, required), default value (boolean | number | string | structure, required) and evaluation context (optional), which returns a resolution details structure."
    )]
    #[tokio::test]
    async fn provider_receives_default_value() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .withf(|_, default, _| *default)
            .returning(|_, default, _| {
                Ok(ResolutionDetails::builder()
                    .value(default)
                    .reason(EvaluationReason::Default)
                    .build())
            });
        provider
            .expect_resolve_int_value()
            .withf(|_, default, _| *default == 42)
            .returning(|_, default, _| {
                Ok(ResolutionDetails::builder()
                    .value(default)
                    .reason(EvaluationReason::Default)
                    .build())
            });
        provider
            .expect_resolve_float_value()
            .withf(|_, default, _| *default == 1.5)
            .returning(|_, default, _| {
                Ok(ResolutionDetails::builder()
                    .value(default)
                    .reason(EvaluationReason::Default)
                    .build())
            });
        provider
            .expect_resolve_string_value()
            .withf(|_, default, _| default == "fallback")
            .returning(|_, default, _| {
                Ok(ResolutionDetails::builder()
                    .value(default.to_string())
                    .reason(EvaluationReason::Default)
                    .build())
            });
        provider
            .expect_resolve_struct_value()
            .withf(|_, default, _| default.fields.get("id").and_then(Value::as_i64) == Some(7))
            .returning(|_, default, _| {
                Ok(ResolutionDetails::builder()
                    .value(default.clone())
                    .reason(EvaluationReason::Default)
                    .build())
            });

        let client = create_client(provider).await;

        assert!(client.get_bool_value("key", true, None, None).await);
        let details = client.get_int_details("key", 42, None, None).await;
        assert_eq!(details.value, 42);
        assert_eq!(details.reason, Some(EvaluationReason::Default));
        let details = client.get_float_details("key", 1.5, None, None).await;
        assert_eq!(details.value, 1.5);
        assert_eq!(details.reason, Some(EvaluationReason::Default));
        let details = client
            .get_string_details("key", "fallback", None, None)
            .await;
        assert_eq!(details.value, "fallback");
        assert_eq!(details.reason, Some(EvaluationReason::Default));

        let default_struct = StructValue::default().with_field("id", 7);
        let details = client
            .get_struct_details::<StructValue>("key", default_struct.clone(), None, None)
            .await;
        assert_eq!(details.value, default_struct);
        assert_eq!(details.reason, Some(EvaluationReason::Default));
    }

    #[tokio::test]
    async fn no_op_provider_returns_default_with_error_details() {
        let client = create_client(NoOpProvider::default()).await;

        assert!(client.get_bool_value("flag", true, None, None).await);

        let details = client.get_bool_details("flag", true, None, None).await;
        assert_eq!(details.value, true);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(
            details.error_code,
            Some(EvaluationErrorCode::ProviderNotReady)
        );
        assert_eq!(
            details.error_message,
            Some("No-op provider is never ready".to_string())
        );
    }

    #[tokio::test]
    async fn struct_value_type_mismatch_returns_default() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_struct_value()
            .return_const(Ok(ResolutionDetails::new(
                StructValue::default().with_field("unexpected", true),
            )));

        let client = create_client(provider).await;

        let default_student = Student {
            id: 7,
            name: "Fallback".to_string(),
        };
        assert_eq!(
            client
                .get_struct_value::<Student>("key", default_student.clone(), None, None)
                .await,
            default_student
        );

        let details = client
            .get_struct_details::<Student>("key", default_student.clone(), None, None)
            .await;
        assert_eq!(details.value, default_student);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::TypeMismatch));
        assert_eq!(
            details.error_message,
            Some("Unable to cast value to required type".to_string())
        );
    }

    #[derive(Clone, PartialEq, Debug)]
    struct Unencodable {
        id: i64,
    }

    impl TryFrom<Unencodable> for StructValue {
        type Error = String;

        fn try_from(_value: Unencodable) -> Result<Self, Self::Error> {
            Err("Unencodable cannot be converted to a struct value".to_string())
        }
    }

    impl TryFrom<StructValue> for Unencodable {
        type Error = String;

        fn try_from(value: StructValue) -> Result<Self, Self::Error> {
            Ok(Unencodable {
                id: value
                    .fields
                    .get("id")
                    .ok_or("id not provided")?
                    .as_i64()
                    .ok_or("id is not a valid number")?,
            })
        }
    }

    #[derive(Clone, PartialEq, Debug)]
    struct Lossy {
        id: i64,
        name: String,
    }

    impl TryFrom<Lossy> for StructValue {
        type Error = String;

        fn try_from(value: Lossy) -> Result<Self, Self::Error> {
            Ok(StructValue::default()
                .with_field("id", value.id)
                .with_field("name", value.name))
        }
    }

    impl TryFrom<StructValue> for Lossy {
        type Error = String;

        fn try_from(value: StructValue) -> Result<Self, Self::Error> {
            Ok(Lossy {
                id: value
                    .fields
                    .get("id")
                    .and_then(Value::as_i64)
                    .unwrap_or_default(),
                name: String::new(),
            })
        }
    }

    struct FailingAfterHook;

    #[async_trait::async_trait]
    impl Hook for FailingAfterHook {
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
            Err(EvaluationError {
                code: EvaluationErrorCode::General("after hook failed".to_string()),
                message: Some("after hook failed".to_string()),
            })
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
            _evaluation_details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) {
        }
    }

    #[tokio::test]
    async fn unencodable_struct_default_surfaces_error_without_calling_provider() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider.expect_resolve_struct_value().times(0);

        let seen = Arc::new(Mutex::new(Vec::new()));
        let client = create_client(provider)
            .await
            .with_hook(DefaultRecordingHook {
                seen: Arc::clone(&seen),
            });

        let default = Unencodable { id: 7 };
        let details = client
            .get_struct_details::<Unencodable>("key", default.clone(), None, None)
            .await;
        assert_eq!(details.value, default);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::TypeMismatch));
        assert_eq!(
            details.error_message,
            Some("Unable to convert default value to struct value".to_string())
        );

        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn failed_struct_evaluation_returns_typed_default() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_struct_value()
            .return_const(Err(EvaluationError {
                code: EvaluationErrorCode::FlagNotFound,
                message: Some("flag not found".to_string()),
            }));

        let client = create_client(provider).await;

        let default = Lossy {
            id: 7,
            name: "Fallback".to_string(),
        };
        let details = client
            .get_struct_details::<Lossy>("key", default.clone(), None, None)
            .await;
        assert_eq!(details.value, default);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::FlagNotFound));
        assert_eq!(details.error_message, Some("flag not found".to_string()));
    }

    #[tokio::test]
    async fn after_hook_failure_keeps_provider_metadata() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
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

        let client = create_client(provider).await.with_hook(FailingAfterHook);

        let result = client.get_bool_details("key", false, None, None).await;
        assert!(!result.value);
        assert_eq!(result.reason, Some(EvaluationReason::Error));
        assert_eq!(
            result.error_code,
            Some(EvaluationErrorCode::General(
                "after hook failed".to_string()
            ))
        );
        assert_eq!(
            *result.flag_metadata.values.get("Type").unwrap(),
            "Bool".into()
        );
    }

    #[tokio::test]
    async fn struct_decode_failure_keeps_provider_metadata() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_struct_value()
            .return_const(Ok(ResolutionDetails::builder()
                .value(StructValue::default().with_field("unexpected", true))
                .flag_metadata(FlagMetadata::default().with_value("Type", "Student"))
                .build()));

        let client = create_client(provider).await;

        let default_student = Student {
            id: 7,
            name: "Fallback".to_string(),
        };
        let details = client
            .get_struct_details::<Student>("key", default_student.clone(), None, None)
            .await;
        assert_eq!(details.value, default_student);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::TypeMismatch));
        assert_eq!(
            *details.flag_metadata.values.get("Type").unwrap(),
            "Student".into()
        );
    }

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
        provider.expect_initialize().returning(|_| {});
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

        let result = client.get_bool_details("", false, None, None).await;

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
        provider.expect_initialize().returning(|_| {});

        let client = create_client(provider).await;

        let client = client.with_hook(crate::LoggingHook::default());

        assert_eq!(client.client_hooks.len(), 1);
    }

    #[tokio::test]
    async fn with_logging_hook() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});

        let client = create_client(provider).await;

        let client = client.with_logging_hook(false);

        assert_eq!(client.client_hooks.len(), 1);
    }

    type FinallySeen = Arc<Mutex<Vec<EvaluationDetails<Value>>>>;
    type Stages = Arc<Mutex<Vec<String>>>;

    struct ProbeHook {
        fail_before: bool,
        fail_after: bool,
        finally_seen: FinallySeen,
        stages: Stages,
    }

    impl ProbeHook {
        fn new(fail_before: bool, fail_after: bool) -> (Self, FinallySeen, Stages) {
            let seen = Arc::new(Mutex::new(Vec::new()));
            let stages = Arc::new(Mutex::new(Vec::new()));
            (
                ProbeHook {
                    fail_before,
                    fail_after,
                    finally_seen: Arc::clone(&seen),
                    stages: Arc::clone(&stages),
                },
                seen,
                stages,
            )
        }

        fn failure(stage: &str) -> EvaluationError {
            EvaluationError {
                code: EvaluationErrorCode::General(format!("{stage} hook failed")),
                message: Some(format!("{stage} hook failed")),
            }
        }
    }

    #[async_trait::async_trait]
    impl Hook for ProbeHook {
        async fn before<'a>(
            &self,
            _context: &HookContext<'a>,
            _hints: Option<&'a HookHints>,
        ) -> Result<Option<EvaluationContext>, EvaluationError> {
            self.stages.lock().unwrap().push("before".to_string());
            if self.fail_before {
                Err(Self::failure("before"))
            } else {
                Ok(None)
            }
        }

        async fn after<'a>(
            &self,
            _context: &HookContext<'a>,
            _details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) -> Result<(), EvaluationError> {
            self.stages.lock().unwrap().push("after".to_string());
            if self.fail_after {
                Err(Self::failure("after"))
            } else {
                Ok(())
            }
        }

        async fn error<'a>(
            &self,
            _context: &HookContext<'a>,
            error: &EvaluationError,
            _hints: Option<&'a HookHints>,
        ) {
            self.stages
                .lock()
                .unwrap()
                .push(format!("error {:?}", error.code));
        }

        async fn finally<'a>(
            &self,
            _context: &HookContext<'a>,
            evaluation_details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) {
            self.stages.lock().unwrap().push(format!(
                "finally {:?} {:?}",
                evaluation_details.reason, evaluation_details.error_code
            ));
            self.finally_seen
                .lock()
                .unwrap()
                .push(evaluation_details.clone());
        }
    }

    fn int_provider(
        result: Result<ResolutionDetails<i64>, EvaluationError>,
    ) -> MockFeatureProvider {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider.expect_resolve_int_value().return_const(result);
        provider
    }

    #[tokio::test]
    async fn after_hook_failure_returns_supplied_default_not_type_default() {
        let (hook, finally_seen, _) = ProbeHook::new(false, true);
        let client = create_client(int_provider(Ok(ResolutionDetails::new(100_i64))))
            .await
            .with_hook(hook);

        let details = client.get_int_details("key", 42, None, None).await;
        assert_eq!(details.value, 42);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(
            details.error_code,
            Some(EvaluationErrorCode::General(
                "after hook failed".to_string()
            ))
        );
        assert_eq!(details.error_message, Some("after hook failed".to_string()));

        let seen = finally_seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].value, Value::Int(42));
        assert_eq!(seen[0].reason, Some(EvaluationReason::Error));
        assert_eq!(
            seen[0].error_code,
            Some(EvaluationErrorCode::General(
                "after hook failed".to_string()
            ))
        );
        assert_eq!(seen[0].error_message, Some("after hook failed".to_string()));
    }

    #[tokio::test]
    async fn before_hook_failure_details_carry_default_and_error() {
        let (hook, finally_seen, _) = ProbeHook::new(true, false);
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider.expect_resolve_int_value().never();
        let client = create_client(provider).await.with_hook(hook);

        let details = client.get_int_details("key", 42, None, None).await;
        assert_eq!(details.value, 42);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(
            details.error_code,
            Some(EvaluationErrorCode::General(
                "before hook failed".to_string()
            ))
        );
        assert_eq!(
            details.error_message,
            Some("before hook failed".to_string())
        );

        let seen = finally_seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].value, Value::Int(42));
        assert_eq!(
            seen[0].error_code,
            Some(EvaluationErrorCode::General(
                "before hook failed".to_string()
            ))
        );
        assert_eq!(
            seen[0].error_message,
            Some("before hook failed".to_string())
        );
    }

    #[tokio::test]
    async fn provider_failure_finally_sees_supplied_default() {
        let (hook, finally_seen, _) = ProbeHook::new(false, false);
        let client = create_client(int_provider(Err(EvaluationError {
            code: EvaluationErrorCode::FlagNotFound,
            message: Some("flag not found".to_string()),
        })))
        .await
        .with_hook(hook);

        assert_eq!(client.get_int_value("key", 42, None, None).await, 42);

        let seen = finally_seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].value, Value::Int(42));
        assert_eq!(seen[0].error_code, Some(EvaluationErrorCode::FlagNotFound));
        assert_eq!(seen[0].error_message, Some("flag not found".to_string()));
    }

    #[tokio::test]
    async fn successful_evaluation_has_no_error_fields() {
        let client = create_client(int_provider(Ok(ResolutionDetails::new(100_i64)))).await;

        let details = client.get_int_details("key", 42, None, None).await;
        assert_eq!(details.value, 100);
        assert_eq!(details.error_code, None);
        assert_eq!(details.error_message, None);
    }

    #[tokio::test]
    async fn struct_after_hook_failure_keeps_metadata_and_typed_default() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_struct_value()
            .return_const(Ok(ResolutionDetails::builder()
                .value(
                    StructValue::default()
                        .with_field("id", 100)
                        .with_field("name", "Alex"),
                )
                .flag_metadata(FlagMetadata::default().with_value("Type", "Student"))
                .build()));

        let (hook, _, _) = ProbeHook::new(false, true);
        let client = create_client(provider).await.with_hook(hook);

        let default_student = Student {
            id: 7,
            name: "Fallback".to_string(),
        };
        let details = client
            .get_struct_details::<Student>("key", default_student.clone(), None, None)
            .await;
        assert_eq!(details.value, default_student);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(
            details.error_code,
            Some(EvaluationErrorCode::General(
                "after hook failed".to_string()
            ))
        );
        assert_eq!(details.error_message, Some("after hook failed".to_string()));
        assert_eq!(
            *details.flag_metadata.values.get("Type").unwrap(),
            "Student".into()
        );
    }

    #[tokio::test]
    async fn struct_decode_failure_runs_error_hooks() {
        let mut provider = MockFeatureProvider::new();
        provider.expect_initialize().returning(|_| {});
        provider.expect_hooks().return_const(vec![]);
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_struct_value()
            .return_const(Ok(ResolutionDetails::builder()
                .value(StructValue::default().with_field("unexpected", true))
                .flag_metadata(FlagMetadata::default().with_value("Type", "Student"))
                .build()));

        let (hook, finally_seen, stages) = ProbeHook::new(false, false);
        let client = create_client(provider).await.with_hook(hook);

        let default_student = Student {
            id: 7,
            name: "Fallback".to_string(),
        };
        let details = client
            .get_struct_details::<Student>("key", default_student.clone(), None, None)
            .await;

        assert_eq!(details.value, default_student);
        assert_eq!(details.reason, Some(EvaluationReason::Error));
        assert_eq!(details.error_code, Some(EvaluationErrorCode::TypeMismatch));
        assert_eq!(
            *details.flag_metadata.values.get("Type").unwrap(),
            "Student".into()
        );
        assert_eq!(
            *stages.lock().unwrap(),
            vec![
                "before".to_string(),
                "error TypeMismatch".to_string(),
                "finally Some(Error) Some(TypeMismatch)".to_string(),
            ]
        );
        let seen = finally_seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            seen[0].value,
            Value::Struct(
                StructValue::default()
                    .with_field("id", 7)
                    .with_field("name", "Fallback")
            )
        );
        assert_eq!(
            *seen[0].flag_metadata.values.get("Type").unwrap(),
            "Student".into()
        );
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
        provider_registry.set_named("custom", provider).await;

        Client::new(
            "custom",
            GlobalEvaluationContext::default(),
            GlobalHooks::default(),
            provider_registry,
        )
    }
}
