use std::{collections::HashMap, ops::Deref, sync::Arc};

use crate::{
    provider::ProviderMetadata, ClientMetadata, EvaluationContext, EvaluationDetails,
    EvaluationError, Type, Value,
};

mod data;
pub use data::HookData;

mod hint_value;
pub use hint_value::HookHintValue;

mod logging;
pub use logging::LoggingHook;

// ============================================================
//  Hook
// ============================================================

/// Hook allows application developers to add arbitrary behavior to the flag evaluation lifecycle.
/// They operate similarly to middleware in many web frameworks.
///
/// https://github.com/open-feature/spec/blob/main/specification/sections/04-hooks.md
#[cfg_attr(
    feature = "test-util",
    mockall::automock,
    allow(clippy::ref_option_ref)
)] // Specified lifetimes manually to make it work with mockall
#[async_trait::async_trait]
pub trait Hook: Send + Sync + 'static {
    /// This method is called before the flag evaluation.
    async fn before<'a>(
        &self,
        context: &HookContext<'a>,
        hints: Option<&'a HookHints>,
    ) -> Result<Option<EvaluationContext>, EvaluationError>;

    /// This method is called after the successful flag evaluation.
    async fn after<'a>(
        &self,
        context: &HookContext<'a>,
        details: &EvaluationDetails<Value>,
        hints: Option<&'a HookHints>,
    ) -> Result<(), EvaluationError>;

    /// This method is called on error during flag evaluation or error in before hook or after hook.
    async fn error<'a>(
        &self,
        context: &HookContext<'a>,
        error: &EvaluationError,
        hints: Option<&'a HookHints>,
    );

    /// This method is called after the flag evaluation, regardless of the result.
    async fn finally<'a>(
        &self,
        context: &HookContext<'a>,
        evaluation_details: &EvaluationDetails<Value>,
        hints: Option<&'a HookHints>,
    );
}

// ============================================================
//  HookWrapper
// ============================================================

#[allow(missing_docs)]
#[derive(Clone)]
pub struct HookWrapper(Arc<dyn Hook>);

impl HookWrapper {
    #[allow(missing_docs)]
    pub fn new(hook: impl Hook) -> Self {
        Self(Arc::new(hook))
    }
}

impl Deref for HookWrapper {
    type Target = dyn Hook;

    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}

// ============================================================
//  HookHints
// ============================================================

/// Arbitrary values the application passes to the hooks of one flag evaluation, through
/// [`EvaluationOptions`](crate::EvaluationOptions).
///
/// Hooks receive the hints by shared reference, so they cannot change them. A hook receives
/// `None` when the evaluation was called without `EvaluationOptions`, and empty hints when the
/// options carry no hints.
///
/// ```
/// use open_feature::{EvaluationOptions, HookHintValue, HookHints};
/// use time::OffsetDateTime;
///
/// let hints = HookHints::default()
///     .with_hint("request_id", "abc-123")
///     .with_hint("sampled", true)
///     .with_hint("deadline", OffsetDateTime::UNIX_EPOCH);
/// let options = EvaluationOptions::new(Vec::new(), hints);
///
/// assert_eq!(options.hints.get("sampled"), Some(&HookHintValue::Bool(true)));
/// ```
#[derive(Clone, Default, PartialEq, Debug)]
pub struct HookHints {
    hints: HashMap<String, HookHintValue>,
}

impl HookHints {
    /// Create hook hints from a map of values.
    pub fn new(hints: HashMap<String, HookHintValue>) -> Self {
        Self { hints }
    }

    /// Return the hints with `value` set for `key`, replacing any previous value.
    #[must_use]
    pub fn with_hint(mut self, key: impl Into<String>, value: impl Into<HookHintValue>) -> Self {
        self.hints.insert(key.into(), value.into());
        self
    }

    /// Return the value of the hint named `key`, if any.
    pub fn get(&self, key: &str) -> Option<&HookHintValue> {
        self.hints.get(key)
    }

    /// Iterate over the hints, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &HookHintValue)> {
        self.hints.iter().map(|(key, value)| (key.as_str(), value))
    }

    /// Return the number of hints.
    pub fn len(&self) -> usize {
        self.hints.len()
    }

    /// Return true if there are no hints.
    pub fn is_empty(&self) -> bool {
        self.hints.is_empty()
    }
}

impl From<HashMap<String, HookHintValue>> for HookHints {
    fn from(hints: HashMap<String, HookHintValue>) -> Self {
        Self::new(hints)
    }
}

// ============================================================
//  HookContext
// ============================================================

/// Context for hooks.
///
/// Implementing a [`Hook`] does not require constructing this type — the SDK builds it and passes a
/// `&HookContext` into each stage. Code that *does* build one with a struct literal (tests, custom
/// hook harnesses) must populate every field, including [`data`](Self::data), which borrows a
/// [`HookData`] owned by the caller:
///
/// ```ignore
/// let data = HookData::default();
/// HookContext {
///     // ...other fields...
///     data: &data,
/// }
/// ```
///
#[allow(missing_docs)]
#[derive(Clone)]
pub struct HookContext<'a> {
    pub flag_key: &'a str,
    pub flag_type: Type,
    pub evaluation_context: &'a EvaluationContext,
    pub provider_metadata: ProviderMetadata,
    pub default_value: Option<Value>,
    pub client_metadata: ClientMetadata,
    /// Mutable, per-hook-instance data shared across this hook's stages within a single evaluation.
    ///
    /// The SDK owns the data for the duration of the evaluation, so the borrow cannot outlive it.
    /// See [`HookData`] for details on lifetime and isolation semantics.
    pub data: &'a HookData,
}

// `HookData` holds type-erased values that cannot be compared, so `data` is compared by identity:
// two hook contexts are equal when their immutable fields match and they refer to the same
// `HookData` instance.
impl PartialEq for HookContext<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.flag_key == other.flag_key
            && self.flag_type == other.flag_type
            && self.evaluation_context == other.evaluation_context
            && self.provider_metadata == other.provider_metadata
            && self.default_value == other.default_value
            && self.client_metadata == other.client_metadata
            && std::ptr::eq(self.data, other.data)
    }
}

impl std::fmt::Debug for HookContext<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HookContext")
            .field("flag_key", &self.flag_key)
            .field("flag_type", &self.flag_type)
            .field("evaluation_context", &self.evaluation_context)
            .field("provider_metadata", &self.provider_metadata)
            .field("default_value", &self.default_value)
            .field("client_metadata", &self.client_metadata)
            .field("data", &self.data)
            .finish()
    }
}

#[cfg(test)]
mod tests {

    use spec::spec;
    use time::OffsetDateTime;

    use crate::{
        provider::{MockFeatureProvider, ResolutionDetails},
        EvaluationErrorCode, EvaluationOptions, EvaluationReason, EvaluationResult, OpenFeature,
        StructValue,
    };

    use super::*;

    #[spec(
        number = "4.1.1",
        text = "Hook context MUST provide: the flag key, flag value type, evaluation context, default value, and hook data."
    )]
    #[spec(
        number = "4.1.2",
        text = "The hook context SHOULD provide: access to the client metadata and the provider metadata fields."
    )]
    #[spec(
        number = "4.1.3",
        text = "The flag key, flag type, and default value properties MUST be immutable. If the language does not support immutability, the hook MUST NOT modify these properties."
    )]
    #[test]
    fn hook_context() {
        let data = HookData::default();
        let context = HookContext {
            flag_key: "flag_key",
            flag_type: Type::Bool,
            evaluation_context: &EvaluationContext::default(),
            provider_metadata: ProviderMetadata::default(),
            default_value: Some(Value::Bool(true)),
            client_metadata: ClientMetadata::default(),
            data: &data,
        };

        assert_eq!(context.flag_key, "flag_key");
        assert_eq!(context.flag_type, Type::Bool);
        assert_eq!(context.evaluation_context, &EvaluationContext::default());
        assert_eq!(context.provider_metadata, ProviderMetadata::default());
        assert_eq!(context.default_value, Some(Value::Bool(true)));
        assert_eq!(context.client_metadata, ClientMetadata::default());
        assert!(context.data.is_empty());
    }

    #[spec(number = "4.1.5", text = "The hook data MUST be mutable.")]
    #[spec(
        number = "4.6.1",
        text = "hook data MUST be a structure supporting the definition of arbitrary properties, with keys of type string, and values of any type."
    )]
    #[test]
    fn hook_data_arbitrary_mutable_content() {
        // The spec allows either a mutable hook data reference or mutable contents. Here content is
        // mutable through a shared `&` reference (interior mutability), and values may be
        // of any `'static + Send` type, not just the restricted `Value` variants.
        let data = HookData::default();
        data.set("string", "value".to_string());
        data.set("int", 42_i64);
        data.set("tuple", (1_i32, "two".to_string()));

        assert_eq!(data.get::<String>("string").as_deref(), Some("value"));
        assert_eq!(data.get::<i64>("int"), Some(42));
        assert_eq!(
            data.get::<(i32, String)>("tuple"),
            Some((1, "two".to_string()))
        );

        // Mutation of existing content is observable.
        data.set("int", 43_i64);
        assert_eq!(data.get::<i64>("int"), Some(43));
    }

    #[spec(
        number = "4.2.1",
        text = "hook hints MUST be a structure supports definition of arbitrary properties, with keys of type string, and values of type boolean | string | number | datetime | structure."
    )]
    #[test]
    fn hook_hints() {
        let now = OffsetDateTime::now_utc();
        let structure = StructValue::default().with_field("nested", true);
        let hints = HookHints::default()
            .with_hint("bool", true)
            .with_hint("string", "value")
            .with_hint("int", 42)
            .with_hint("float", 0.5)
            .with_hint("datetime", now)
            .with_hint("struct", structure.clone());

        assert_eq!(hints.len(), 6);
        assert_eq!(hints.get("bool"), Some(&HookHintValue::Bool(true)));
        assert_eq!(
            hints.get("string"),
            Some(&HookHintValue::String("value".to_string()))
        );
        assert_eq!(hints.get("int"), Some(&HookHintValue::Int(42)));
        assert_eq!(hints.get("float"), Some(&HookHintValue::Float(0.5)));
        assert_eq!(hints.get("datetime"), Some(&HookHintValue::DateTime(now)));
        assert_eq!(hints.get("struct"), Some(&HookHintValue::Struct(structure)));
    }

    #[test]
    fn hook_hints_public_constructors() {
        let hints = HookHints::default()
            .with_hint("bool", true)
            .with_hint("string", "value")
            .with_hint("int", 42)
            .with_hint("struct", StructValue::default())
            .with_hint("int", 43);

        assert_eq!(hints.len(), 4);
        assert!(!hints.is_empty());
        assert_eq!(hints.get("int"), Some(&HookHintValue::Int(43)));
        assert_eq!(
            hints.get("string"),
            Some(&HookHintValue::String("value".to_string()))
        );
        assert_eq!(hints.get("missing"), None);

        let mut keys: Vec<&str> = hints.iter().map(|(key, _)| key).collect();
        keys.sort_unstable();
        assert_eq!(keys, vec!["bool", "int", "string", "struct"]);

        let from_map = HookHints::from(HashMap::from([(
            "bool".to_string(),
            HookHintValue::Bool(true),
        )]));
        assert_eq!(from_map.len(), 1);
        assert_eq!(from_map.get("bool"), Some(&HookHintValue::Bool(true)));
        assert_eq!(
            from_map,
            HookHints::new(HashMap::from([("bool".to_string(), true.into())]))
        );
        assert!(HookHints::default().is_empty());
    }

    /// A hook that expects `expected` in every stage of a successful evaluation.
    fn hook_expecting_hints(expected: Option<&HookHints>) -> MockHook {
        let mut hook = MockHook::new();
        let before = expected.cloned();
        hook.expect_before()
            .withf(move |_, hints| *hints == before.as_ref())
            .once()
            .returning(|_, _| Ok(None));
        let after = expected.cloned();
        hook.expect_after()
            .withf(move |_, _, hints| *hints == after.as_ref())
            .once()
            .returning(|_, _, _| Ok(()));
        hook.expect_error().never();
        let finally = expected.cloned();
        hook.expect_finally()
            .withf(move |_, _, hints| *hints == finally.as_ref())
            .once()
            .return_const(());
        hook
    }

    #[spec(
        number = "4.5.1",
        text = "Flag evaluation options MAY contain hook hints, a map of data to be provided to hook invocations."
    )]
    #[spec(number = "4.5.2", text = "hook hints MUST be passed to each hook.")]
    #[tokio::test]
    async fn hooks_at_every_level_receive_invocation_hints() {
        let expected = HookHints::default().with_hint("request_id", "abc-123");

        let mut provider = MockFeatureProvider::default();
        provider
            .expect_hooks()
            .return_const(vec![HookWrapper::new(hook_expecting_hints(Some(
                &expected,
            )))]);
        provider.expect_initialize().return_const(());
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        provider
            .expect_resolve_bool_value()
            .return_const(Ok(ResolutionDetails::new(true)));

        let mut api = OpenFeature::default();
        api.add_hook(hook_expecting_hints(Some(&expected))).await;
        api.set_provider(provider).await;
        let client = api
            .create_client()
            .with_hook(hook_expecting_hints(Some(&expected)));

        let options = EvaluationOptions::new(Vec::new(), expected.clone())
            .with_hook(hook_expecting_hints(Some(&expected)));
        assert_eq!(
            client.get_bool_value("flag", None, Some(&options)).await,
            Ok(true)
        );
    }

    #[spec(number = "4.5.2", text = "hook hints MUST be passed to each hook.")]
    #[tokio::test]
    async fn hooks_receive_hints_when_evaluation_fails() {
        enum Failure {
            Before,
            Resolution,
            After,
        }

        for failure in [Failure::Before, Failure::Resolution, Failure::After] {
            let resolution = match failure {
                Failure::Resolution => flag_not_found(),
                _ => Ok(ResolutionDetails::new(true)),
            };
            let mut api = OpenFeature::default();
            api.set_provider(provider_resolving_bool(resolution)).await;
            let client = api.create_client();

            let expected = HookHints::default().with_hint("request_id", "abc-123");
            let mut hook = MockHook::new();
            let on_before = expected.clone();
            let before = hook
                .expect_before()
                .withf(move |_, hints| *hints == Some(&on_before))
                .once();
            match failure {
                Failure::Before => before.returning(|_, _| error()),
                _ => before.returning(|_, _| Ok(None)),
            };
            match failure {
                Failure::Before | Failure::Resolution => {
                    hook.expect_after().never();
                }
                Failure::After => {
                    let on_after = expected.clone();
                    hook.expect_after()
                        .withf(move |_, _, hints| *hints == Some(&on_after))
                        .once()
                        .returning(|_, _, _| error());
                }
            }
            let on_error = expected.clone();
            hook.expect_error()
                .withf(move |_, _, hints| *hints == Some(&on_error))
                .once()
                .return_const(());
            let on_finally = expected.clone();
            hook.expect_finally()
                .withf(move |_, _, hints| *hints == Some(&on_finally))
                .once()
                .return_const(());

            let options = EvaluationOptions::new(Vec::new(), expected).with_hook(hook);
            let _ = client.get_bool_value("flag", None, Some(&options)).await;
        }
    }

    #[spec(
        number = "4.5.1",
        text = "Flag evaluation options MAY contain hook hints, a map of data to be provided to hook invocations."
    )]
    #[tokio::test]
    async fn hooks_receive_no_hints_without_evaluation_options() {
        let mut api = OpenFeature::default();
        api.set_provider(provider_resolving_bool(Ok(ResolutionDetails::new(true))))
            .await;

        let client = api.create_client().with_hook(hook_expecting_hints(None));
        assert_eq!(client.get_bool_value("flag", None, None).await, Ok(true));

        let empty = HookHints::default();
        let client = api
            .create_client()
            .with_hook(hook_expecting_hints(Some(&empty)));
        let options = EvaluationOptions::default();
        assert_eq!(
            client.get_bool_value("flag", None, Some(&options)).await,
            Ok(true)
        );
    }

    #[spec(number = "4.2.2.1", text = "Hook hints MUST be immutable.")]
    #[spec(
        number = "4.5.3",
        text = "The hook MUST NOT alter the hook hints structure."
    )]
    #[test]
    fn hook_hints_mutability_checked_by_type_system() {}

    #[spec(
        number = "4.2.2.2",
        text = "The client metadata field in the hook context MUST be immutable."
    )]
    #[test]
    fn client_metadata_mutability_checked_by_type_system() {}

    #[spec(
        number = "4.2.2.3",
        text = "The provider metadata field in the hook context MUST be immutable."
    )]
    #[test]
    fn provider_metadata_mutability_checked_by_type_system() {}

    #[spec(number = "4.3.1", text = "Hooks MUST specify at least one stage.")]
    #[test]
    fn hook_interface_implementation_checked_by_type_system() {}

    #[spec(
        number = "4.3.2.1",
        text = "The before stage MUST run before flag resolution occurs. It accepts a hook context (required) and hook hints (optional) as parameters and returns either an evaluation context or nothing."
    )]
    #[test]
    fn hook_before_function_interface_implementation_checked_by_type_system() {}

    #[spec(
        number = "4.3.4",
        text = "Any evaluation context returned from a before hook MUST be passed to subsequent before hooks (via HookContext)."
    )]
    #[tokio::test]
    async fn before_hook_context_passing() {
        let mut mock_hook_1 = MockHook::new();
        let mut mock_hook_2 = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_named_client("test");
        let mut mock_provider = MockFeatureProvider::default();

        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        mock_provider
            .expect_resolve_bool_value()
            .withf(|_, ctx| {
                assert_eq!(
                    ctx,
                    &EvaluationContext::default()
                        .with_targeting_key("mock_hook_1")
                        .with_custom_field("is", "a test")
                );
                true
            })
            .return_const(Ok(ResolutionDetails::new(true)));

        api.set_provider(mock_provider).await;
        drop(api);

        let flag_key = "flag";

        let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

        let expected_eval_ctx = eval_ctx.clone();
        let client_metadata = client.metadata().clone();
        mock_hook_1
            .expect_before()
            .withf(move |ctx, _| {
                let hook_ctx_1 = HookContext {
                    flag_key,
                    flag_type: Type::Bool,
                    evaluation_context: &expected_eval_ctx,
                    default_value: Some(Value::Bool(false)),
                    provider_metadata: ProviderMetadata::default(),
                    client_metadata: client_metadata.clone(),
                    // Compared by identity, so reuse the instance this hook was given.
                    data: ctx.data,
                };

                assert_eq!(ctx, &hook_ctx_1);
                true
            })
            .once()
            .returning(move |_, _| {
                Ok(Some(
                    EvaluationContext::default().with_targeting_key("mock_hook_1"),
                ))
            });

        let expected_eval_ctx_2 = EvaluationContext::default().with_targeting_key("mock_hook_1");
        let client_metadata = client.metadata().clone();
        mock_hook_2
            .expect_before()
            .withf(move |ctx, _| {
                let hook_ctx_1 = HookContext {
                    flag_key,
                    flag_type: Type::Bool,
                    evaluation_context: &expected_eval_ctx_2,
                    default_value: Some(Value::Bool(false)),
                    provider_metadata: ProviderMetadata::default(),
                    client_metadata: client_metadata.clone(),
                    // Compared by identity, so reuse the instance this hook was given.
                    data: ctx.data,
                };

                assert_eq!(ctx, &hook_ctx_1);
                true
            })
            .once()
            .returning(move |_, _| Ok(None));

        mock_hook_1.expect_after().return_const(Ok(()));
        mock_hook_2.expect_after().return_const(Ok(()));
        mock_hook_1.expect_finally().return_const(());
        mock_hook_2.expect_finally().return_const(());

        // evaluation
        client = client.with_hook(mock_hook_1).with_hook(mock_hook_2);

        let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

        assert!(result.is_ok());
    }

    #[spec(
        number = "4.3.5",
        text = "When before hooks have finished executing, any resulting evaluation context MUST be merged with the existing evaluation context."
    )]
    #[tokio::test]
    async fn before_hook_context_merging() {
        let mut mock_hook = MockHook::new();

        let mut api = OpenFeature::default();
        api.set_evaluation_context(
            EvaluationContext::default()
                .with_custom_field("key", "api context")
                .with_custom_field("lowestPriority", true),
        )
        .await;

        let mut client = api.create_named_client("test");
        client.set_evaluation_context(
            EvaluationContext::default()
                .with_custom_field("key", "client context")
                .with_custom_field("lowestPriority", false)
                .with_custom_field("beatsClient", false),
        );

        mock_hook.expect_before().once().returning(move |_, _| {
            Ok(Some(
                EvaluationContext::default()
                    .with_custom_field("key", "hook value")
                    .with_custom_field("multiplier", 3),
            ))
        });

        mock_hook.expect_after().return_const(Ok(()));
        mock_hook.expect_finally().return_const(());

        let flag_key = "flag";
        let eval_ctx = EvaluationContext::default()
            .with_custom_field("key", "invocation context")
            .with_custom_field("on", true)
            .with_custom_field("beatsClient", true);

        let expected_ctx = EvaluationContext::default()
            .with_custom_field("key", "hook value")
            .with_custom_field("multiplier", 3)
            .with_custom_field("on", true)
            .with_custom_field("lowestPriority", false)
            .with_custom_field("beatsClient", true);

        let mut mock_provider = MockFeatureProvider::default();

        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        mock_provider
            .expect_resolve_string_value()
            .withf(move |_, ctx| {
                assert_eq!(ctx, &expected_ctx);
                true
            })
            .return_const(Ok(ResolutionDetails::new("value")));

        api.set_provider(mock_provider).await;
        drop(api);

        client = client.with_hook(mock_hook);

        let result = client
            .get_string_value(flag_key, Some(&eval_ctx), None)
            .await;

        assert!(result.is_ok());
    }

    #[spec(
        number = "4.3.6",
        text = "The after stage MUST run after flag resolution occurs. It accepts a hook context (required), evaluation details (required) and hook hints (optional). It has no return value."
    )]
    #[tokio::test]
    async fn after_hook() {
        let mut mock_hook = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_client();
        let mut mock_provider = MockFeatureProvider::default();

        let mut seq = mockall::Sequence::new();

        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        mock_provider
            .expect_resolve_bool_value()
            .once()
            .in_sequence(&mut seq)
            .return_const(Ok(ResolutionDetails::new(true)));

        api.set_provider(mock_provider).await;
        drop(api);

        mock_hook.expect_before().returning(|_, _| Ok(None));

        mock_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .return_const(Ok(()));

        mock_hook.expect_finally().return_const(());

        // evaluation
        client = client.with_hook(mock_hook);

        let flag_key = "flag";
        let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

        let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

        assert!(result.is_ok());
    }

    #[spec(
        number = "4.3.7",
        text = "The error hook MUST run when errors are encountered in the before stage, the after stage or during flag resolution. It accepts hook context (required), exception representing what went wrong (required), and hook hints (optional). It has no return value."
    )]
    #[tokio::test]
    async fn error_hook() {
        // error on `before` hook
        {
            let mut mock_hook = MockHook::new();

            let mut api = OpenFeature::default();
            let mut client = api.create_client();
            let mut mock_provider = MockFeatureProvider::default();

            let mut seq = mockall::Sequence::new();

            mock_provider.expect_hooks().return_const(vec![]);
            mock_provider.expect_initialize().return_const(());
            mock_provider.expect_resolve_bool_value().never();
            mock_provider
                .expect_metadata()
                .return_const(ProviderMetadata::default());

            api.set_provider(mock_provider).await;
            drop(api);

            mock_hook.expect_before().returning(|_, _| error());

            mock_hook
                .expect_error()
                .once()
                .in_sequence(&mut seq)
                .return_const(());

            mock_hook
                .expect_finally()
                .withf(|ctx, details, _| {
                    assert_eq!(ctx.flag_key, "flag");
                    assert_eq!(ctx.flag_type, Type::Bool);
                    assert_eq!(
                        ctx.evaluation_context,
                        &EvaluationContext::default().with_custom_field("is", "a test")
                    );
                    assert_eq!(ctx.default_value, Some(Value::Bool(false)));
                    assert_eq!(details.flag_key, "flag");
                    assert_eq!(details.value, Value::Bool(false));
                    assert_eq!(details.reason, Some(EvaluationReason::Error));
                    true
                })
                .return_const(());

            // evaluation
            client = client.with_hook(mock_hook);

            let flag_key = "flag";
            let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

            let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

            assert!(result.is_err());
        }

        // error on evaluation
        {
            let mut mock_hook = MockHook::new();

            let mut api = OpenFeature::default();
            let mut client = api.create_client();
            let mut mock_provider = MockFeatureProvider::default();

            let mut seq = mockall::Sequence::new();

            mock_provider.expect_hooks().return_const(vec![]);
            mock_provider.expect_initialize().return_const(());
            mock_provider
                .expect_metadata()
                .return_const(ProviderMetadata::default());

            mock_hook.expect_before().returning(|_, _| Ok(None));

            mock_provider
                .expect_resolve_bool_value()
                .once()
                .in_sequence(&mut seq)
                .return_const(error());

            mock_hook
                .expect_error()
                .once()
                .in_sequence(&mut seq)
                .return_const(());

            mock_hook.expect_finally().return_const(());

            api.set_provider(mock_provider).await;
            drop(api);

            // evaluation
            client = client.with_hook(mock_hook);

            let flag_key = "flag";
            let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

            let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

            assert!(result.is_err());
        }

        // error on after hook
        {
            let mut mock_hook = MockHook::new();

            let mut api = OpenFeature::default();
            let mut client = api.create_client();
            let mut mock_provider = MockFeatureProvider::default();

            let mut seq = mockall::Sequence::new();

            mock_provider.expect_hooks().return_const(vec![]);
            mock_provider.expect_initialize().return_const(());
            mock_provider
                .expect_metadata()
                .return_const(ProviderMetadata::default());

            mock_hook.expect_before().returning(|_, _| Ok(None));

            mock_provider
                .expect_resolve_bool_value()
                .once()
                .in_sequence(&mut seq)
                .return_const(Ok(ResolutionDetails::new(true)));

            mock_hook
                .expect_after()
                .once()
                .in_sequence(&mut seq)
                .returning(|_, _, _| error());

            mock_hook
                .expect_error()
                .once()
                .in_sequence(&mut seq)
                .return_const(());

            mock_hook
                .expect_finally()
                .once()
                .in_sequence(&mut seq)
                .withf(|_, details, _| {
                    assert_eq!(details.flag_key, "flag");
                    assert_eq!(details.value, Value::Bool(false));
                    assert_eq!(details.reason, Some(EvaluationReason::Error));
                    true
                })
                .return_const(());

            api.set_provider(mock_provider).await;
            drop(api);

            // evaluation
            client = client.with_hook(mock_hook);

            let flag_key = "flag";
            let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

            let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

            assert!(result.is_err());
        }
    }

    #[spec(
        number = "4.3.8",
        text = "The finally hook MUST run after the before, after, and error stages. It accepts a hook context (required), evaluation details (required) and hook hints (optional). It has no return value."
    )]
    #[tokio::test]
    async fn finally_hook() {
        let mut mock_hook = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_client();
        let mut mock_provider = MockFeatureProvider::default();

        let mut seq = mockall::Sequence::new();

        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        mock_provider
            .expect_resolve_bool_value()
            .return_const(Ok(ResolutionDetails::new(true)));

        api.set_provider(mock_provider).await;

        mock_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));
        mock_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .return_const(Ok(()));

        mock_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .withf(|ctx, details, _| {
                assert_eq!(ctx.flag_key, "flag");
                assert_eq!(ctx.flag_type, Type::Bool);
                assert_eq!(
                    ctx.evaluation_context,
                    &EvaluationContext::default().with_custom_field("is", "a test")
                );
                assert_eq!(ctx.default_value, Some(Value::Bool(false)));
                assert_eq!(details.flag_key, "flag");
                assert_eq!(details.value, Value::Bool(true));
                true
            })
            .return_const(());

        // evaluation
        client = client.with_hook(mock_hook);

        let flag_key = "flag";
        let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

        let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

        assert!(result.is_ok());
    }

    #[spec(
        number = "4.4.1",
        text = "The API, Client, Provider, and invocation MUST have a method for registering hooks."
    )]
    #[spec(
        number = "4.4.2",
        text = "Hooks MUST be evaluated in the following order -> before: API, Client, Invocation, Provider. after: Provider, Invocation, Client, API. error(if applicable): Provider, Invocation, Client, API. finally: Provider, Invocation, Client, API."
    )]
    #[tokio::test]
    async fn hook_evaluation_order() {
        let mut mock_api_hook = MockHook::new();
        let mut mock_client_hook = MockHook::new();
        let mut mock_provider_hook = MockHook::new();
        let mut mock_invocation_hook = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_client();
        let mut provider = MockFeatureProvider::default();

        let mut seq = mockall::Sequence::new();

        // before: API, Client, Invocation, Provider
        mock_api_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));
        mock_client_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));
        mock_invocation_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));
        mock_provider_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));

        // evaluation
        provider
            .expect_resolve_bool_value()
            .once()
            .in_sequence(&mut seq)
            .return_const(Ok(ResolutionDetails::new(true)));

        // after: Provider, Invocation, Client, API
        mock_provider_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| Ok(()));
        mock_invocation_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| Ok(()));
        mock_client_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| Ok(()));
        mock_api_hook
            .expect_after()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| Ok(()));

        // finally: Provider, Invocation, Client, API
        mock_provider_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_invocation_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_client_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_api_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});

        provider
            .expect_hooks()
            .return_const(vec![HookWrapper::new(mock_provider_hook)]);
        provider.expect_initialize().return_const(());
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        api.set_provider(provider).await;
        api.add_hook(mock_api_hook).await;
        client = client.with_hook(mock_client_hook);

        let eval = EvaluationOptions::default().with_hook(mock_invocation_hook);
        let _ = client.get_bool_value("flag", None, Some(&eval)).await;
    }

    #[spec(
        number = "4.4.3",
        text = "If a finally hook abnormally terminates, evaluation MUST proceed, including the execution of any remaining finally hooks."
    )]
    #[test]
    fn finally_hook_not_throw_checked_by_type_system() {}

    #[spec(
        number = "4.4.4",
        text = "If an error hook abnormally terminates, evaluation MUST proceed, including the execution of any remaining error hooks."
    )]
    #[test]
    fn error_hook_not_throw_checked_by_type_system() {}

    #[spec(
        number = "4.4.5",
        text = "If an error occurs in the before or after hooks, the error hooks MUST be invoked."
    )]
    #[tokio::test]
    async fn error_hook_invoked_on_error() {
        let mut mock_hook = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_client();
        let mut mock_provider = MockFeatureProvider::default();

        let mut seq = mockall::Sequence::new();

        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider.expect_resolve_bool_value().never();
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        api.set_provider(mock_provider).await;

        mock_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| error());

        mock_hook
            .expect_error()
            .once()
            .in_sequence(&mut seq)
            .return_const(());

        mock_hook.expect_finally().return_const(());

        // evaluation
        client = client.with_hook(mock_hook);

        let flag_key = "flag";
        let eval_ctx = EvaluationContext::default().with_custom_field("is", "a test");

        let result = client.get_bool_value(flag_key, Some(&eval_ctx), None).await;

        assert!(result.is_err());
    }

    #[spec(
        number = "4.4.6",
        text = "If an error occurs during the evaluation of before or after hooks, any remaining hooks in the before or after stages MUST NOT be invoked."
    )]
    #[tokio::test]
    async fn do_not_evaluate_remaining_hooks_on_error() {
        let mut mock_api_hook = MockHook::new();
        let mut mock_client_hook = MockHook::new();
        let mut mock_provider_hook = MockHook::new();
        let mut mock_invocation_hook = MockHook::new();

        let mut api = OpenFeature::default();
        let mut client = api.create_client();
        let mut provider = MockFeatureProvider::default();

        let mut seq = mockall::Sequence::new();

        // before: API, Client, Invocation, Provider
        mock_api_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| Ok(None));
        mock_client_hook
            .expect_before()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _| error());

        // Remaining `before` and `after` hooks should not be called
        mock_invocation_hook.expect_before().never();
        mock_provider_hook.expect_before().never();

        // evaluation should not be called
        provider.expect_resolve_bool_value().never();

        // after: Provider, Invocation, Client, API
        mock_provider_hook.expect_after().never();
        mock_invocation_hook.expect_after().never();
        mock_client_hook.expect_after().never();
        mock_api_hook.expect_after().never();

        // error: Provider, Invocation, Client, API
        mock_provider_hook
            .expect_error()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_invocation_hook
            .expect_error()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_client_hook
            .expect_error()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_api_hook
            .expect_error()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});

        // finally: Provider, Invocation, Client, API
        mock_provider_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_invocation_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_client_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});
        mock_api_hook
            .expect_finally()
            .once()
            .in_sequence(&mut seq)
            .returning(|_, _, _| {});

        provider
            .expect_hooks()
            .return_const(vec![HookWrapper::new(mock_provider_hook)]);
        provider.expect_initialize().return_const(());
        provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());

        api.set_provider(provider).await;
        api.add_hook(mock_api_hook).await;
        client = client.with_hook(mock_client_hook);

        let eval = EvaluationOptions::default().with_hook(mock_invocation_hook);
        let result = client.get_bool_value("flag", None, Some(&eval)).await;

        assert!(result.is_err());
    }

    #[spec(
        number = "4.4.7",
        text = "If an error occurs in the before hooks, the default value MUST be returned."
    )]
    #[test]
    fn default_value_covered_by_implementing_default_trait() {}

    fn error<T>() -> Result<T, EvaluationError> {
        Err(EvaluationError {
            code: EvaluationErrorCode::General("error".to_string()),
            message: None,
        })
    }

    /// A provider whose bool resolution always yields `result`, for the hook data tests.
    fn provider_resolving_bool(
        result: EvaluationResult<ResolutionDetails<bool>>,
    ) -> MockFeatureProvider {
        let mut mock_provider = MockFeatureProvider::default();
        mock_provider.expect_hooks().return_const(vec![]);
        mock_provider.expect_initialize().return_const(());
        mock_provider
            .expect_metadata()
            .return_const(ProviderMetadata::default());
        mock_provider
            .expect_resolve_bool_value()
            .return_const(result);
        mock_provider
    }

    fn flag_not_found<T>() -> Result<T, EvaluationError> {
        Err(EvaluationError {
            code: EvaluationErrorCode::FlagNotFound,
            message: Some("flag not found".to_string()),
        })
    }

    /// Writes a value to its hook data in `before` and asserts every later stage reads it back.
    struct StateSharingHook {
        stages_run: Arc<std::sync::Mutex<Vec<&'static str>>>,
    }

    impl StateSharingHook {
        fn record(&self, stage: &'static str, context: &HookContext<'_>) {
            if stage == "before" {
                context
                    .data
                    .set("shared_key", "hello from before".to_string());
            } else {
                assert_eq!(
                    context.data.get::<String>("shared_key").as_deref(),
                    Some("hello from before"),
                    "`{stage}` did not see the data set in `before`"
                );
            }
            self.stages_run.lock().unwrap().push(stage);
        }
    }

    #[async_trait::async_trait]
    impl Hook for StateSharingHook {
        async fn before<'a>(
            &self,
            context: &HookContext<'a>,
            _hints: Option<&'a HookHints>,
        ) -> Result<Option<EvaluationContext>, EvaluationError> {
            self.record("before", context);
            Ok(None)
        }

        async fn after<'a>(
            &self,
            context: &HookContext<'a>,
            _details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) -> Result<(), EvaluationError> {
            self.record("after", context);
            Ok(())
        }

        async fn error<'a>(
            &self,
            context: &HookContext<'a>,
            _error: &EvaluationError,
            _hints: Option<&'a HookHints>,
        ) {
            self.record("error", context);
        }

        async fn finally<'a>(
            &self,
            context: &HookContext<'a>,
            _evaluation_details: &EvaluationDetails<Value>,
            _hints: Option<&'a HookHints>,
        ) {
            self.record("finally", context);
        }
    }

    /// Evaluates a flag against `result` with a single [`StateSharingHook`] and returns the stages
    /// that ran, in order.
    async fn stages_run_with(
        result: EvaluationResult<ResolutionDetails<bool>>,
    ) -> Vec<&'static str> {
        let stages = Arc::new(std::sync::Mutex::new(Vec::new()));
        let expect_ok = result.is_ok();

        let mut api = OpenFeature::default();
        let client = api.create_named_client("test").with_hook(StateSharingHook {
            stages_run: Arc::clone(&stages),
        });
        api.set_provider(provider_resolving_bool(result)).await;
        drop(api);

        let evaluation = client.get_bool_value("flag", None, None).await;
        assert_eq!(evaluation.is_ok(), expect_ok);

        let stages_run = stages.lock().unwrap().clone();
        stages_run
    }

    #[test]
    fn evaluation_future_with_hook_data_is_send() {
        // `HookContext` borrows `HookData` across `.await` points, so the evaluation future is only
        // `Send` (and thus spawnable on a multi-threaded runtime) while `HookData` is `Sync`.
        fn assert_send<T: Send>(_: T) {}

        let client = OpenFeature::default().create_client();
        assert_send(client.get_bool_value("flag", None, None));
    }

    #[spec(
        number = "4.3.2",
        text = "Hook data MUST be created before the first stage invoked in a hook for a specific evaluation and propagated between each stage of the hook. The hook data is not shared between different hooks."
    )]
    #[tokio::test]
    async fn hook_data_shared_across_stages_success() {
        assert_eq!(
            stages_run_with(Ok(ResolutionDetails::new(true))).await,
            vec!["before", "after", "finally"]
        );
    }

    #[spec(
        number = "4.3.2",
        text = "Hook data MUST be created before the first stage invoked in a hook for a specific evaluation and propagated between each stage of the hook. The hook data is not shared between different hooks."
    )]
    #[tokio::test]
    async fn hook_data_shared_across_stages_error() {
        assert_eq!(
            stages_run_with(flag_not_found()).await,
            vec!["before", "error", "finally"]
        );
    }

    #[spec(
        number = "4.3.2",
        text = "Hook data MUST be created before the first stage invoked in a hook for a specific evaluation and propagated between each stage of the hook. The hook data is not shared between different hooks."
    )]
    #[tokio::test]
    async fn hook_data_isolated_between_hooks() {
        // Each hook writes its own `id` under the SAME key in `before`, then in every later stage
        // asserts it reads back exactly what it wrote — proving hooks do not share a hook data
        // instance in any stage.
        struct IsolationHook {
            id: &'static str,
            violations: Arc<std::sync::Mutex<Vec<String>>>,
            checks: Arc<std::sync::atomic::AtomicUsize>,
        }

        impl IsolationHook {
            fn check(&self, stage: &str, context: &HookContext<'_>) {
                // A leak from another hook would surface a different owner here.
                if context.data.get::<String>("owner").as_deref() != Some(self.id) {
                    self.violations
                        .lock()
                        .unwrap()
                        .push(format!("{} in {stage}", self.id));
                }
                self.checks
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        }

        #[async_trait::async_trait]
        impl Hook for IsolationHook {
            async fn before<'a>(
                &self,
                context: &HookContext<'a>,
                _hints: Option<&'a HookHints>,
            ) -> Result<Option<EvaluationContext>, EvaluationError> {
                context.data.set("owner", self.id.to_string());
                Ok(None)
            }

            async fn after<'a>(
                &self,
                context: &HookContext<'a>,
                _details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) -> Result<(), EvaluationError> {
                self.check("after", context);
                Ok(())
            }

            async fn error<'a>(
                &self,
                context: &HookContext<'a>,
                _error: &EvaluationError,
                _hints: Option<&'a HookHints>,
            ) {
                self.check("error", context);
            }

            async fn finally<'a>(
                &self,
                context: &HookContext<'a>,
                _evaluation_details: &EvaluationDetails<Value>,
                _hints: Option<&'a HookHints>,
            ) {
                self.check("finally", context);
            }
        }

        // The success path covers `after` + `finally`, the error path `error` + `finally`.
        for result in [Ok(ResolutionDetails::new(true)), flag_not_found()] {
            let violations = Arc::new(std::sync::Mutex::new(Vec::new()));
            let checks = Arc::new(std::sync::atomic::AtomicUsize::new(0));

            let mut api = OpenFeature::default();
            let client = api
                .create_named_client("test")
                .with_hook(IsolationHook {
                    id: "hook_a",
                    violations: Arc::clone(&violations),
                    checks: Arc::clone(&checks),
                })
                .with_hook(IsolationHook {
                    id: "hook_b",
                    violations: Arc::clone(&violations),
                    checks: Arc::clone(&checks),
                });

            api.set_provider(provider_resolving_bool(result)).await;
            drop(api);

            let _ = client.get_bool_value("flag", None, None).await;

            // Without this the test would pass vacuously: `violations` is also empty when no hook
            // ran.
            assert_eq!(
                checks.load(std::sync::atomic::Ordering::SeqCst),
                4,
                "expected both hooks to check their data in two stages each"
            );
            let violations = violations.lock().unwrap();
            assert!(
                violations.is_empty(),
                "hooks observed another hook's data: {violations:?}"
            );
        }
    }

    #[spec(
        number = "4.3.2",
        text = "Hook data MUST be created before the first stage invoked in a hook for a specific evaluation and propagated between each stage of the hook. The hook data is not shared between different hooks."
    )]
    #[tokio::test]
    async fn hook_data_not_shared_between_evaluations() {
        // The SAME hook instance is reused across evaluations, but each evaluation must start with
        // a fresh, empty `HookData`. A `before` stage that observes a marker left by a previous
        // evaluation would prove data leaked across evaluations.
        struct PerEvaluationHook {
            leaked: Arc<std::sync::atomic::AtomicBool>,
            evaluations: Arc<std::sync::atomic::AtomicUsize>,
        }

        #[async_trait::async_trait]
        impl Hook for PerEvaluationHook {
            async fn before<'a>(
                &self,
                context: &HookContext<'a>,
                _hints: Option<&'a HookHints>,
            ) -> Result<Option<EvaluationContext>, EvaluationError> {
                self.evaluations
                    .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                // Nothing from a prior evaluation should be visible here.
                if context.data.contains_key("marker") {
                    self.leaked.store(true, std::sync::atomic::Ordering::SeqCst);
                }
                context.data.set("marker", true);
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

        let leaked = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let evaluations = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let mut api = OpenFeature::default();
        let client = api
            .create_named_client("test")
            .with_hook(PerEvaluationHook {
                leaked: Arc::clone(&leaked),
                evaluations: Arc::clone(&evaluations),
            });

        api.set_provider(provider_resolving_bool(Ok(ResolutionDetails::new(true))))
            .await;
        drop(api);

        // Two evaluations with the same client (and thus the same hook instance).
        assert!(client.get_bool_value("flag", None, None).await.is_ok());
        assert!(client.get_bool_value("flag", None, None).await.is_ok());

        assert_eq!(
            evaluations.load(std::sync::atomic::Ordering::SeqCst),
            2,
            "expected the hook to run for both evaluations"
        );
        assert!(
            !leaked.load(std::sync::atomic::Ordering::SeqCst),
            "hook data leaked from one evaluation into the next"
        );
    }
}
