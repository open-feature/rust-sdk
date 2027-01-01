//! Runs the OpenFeature SDK Gherkin suite (`tests/conformance/features`, copied from
//! open-feature/spec at the commit in `SPEC_COMMIT`) against this crate.
//!
//! The deprecated `evaluation.feature` is not included. Where the SDK lacks an API a scenario
//! needs, the step fails with a message that names it. Most of these gaps sit in `compat.rs`.

mod compat;
mod provider;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use cucumber::{
    event::{ScenarioFinished, StepError},
    gherkin,
    gherkin::Step,
    given, then, when, writer,
    writer::Ext as _,
    writer::Stats as _,
    World,
};
use open_feature::{
    Client, EvaluationContext, EvaluationContextFieldValue, EvaluationDetails, EvaluationError,
    EvaluationErrorCode, EvaluationOptions, FlagMetadata, FlagMetadataValue, Hook, HookContext,
    HookHints, OpenFeature, Value,
};

use compat::{ConformanceProvider, Mode};
use provider::{FlagType, Gate, InMemoryFlags};

/// An evaluation result in a form the steps can assert on.
#[derive(Debug, Default)]
pub struct Outcome {
    pub flag_key: String,
    pub value: serde_json::Value,
    pub variant: Option<String>,
    pub reason: Option<String>,
    pub error_code: Option<String>,
    pub metadata: FlagMetadata,
    /// Set when the SDK returned `Err` instead of evaluation details; only `error_code` is known.
    pub error: Option<String>,
}

// ============================================================
//  Recording hook
// ============================================================

#[derive(Default)]
struct HookState {
    calls: Mutex<Vec<String>>,
    failing_stage: Mutex<Option<String>>,
    added_entry: Mutex<Option<(String, String)>>,
    details: Mutex<HashMap<String, EvaluationDetails<Value>>>,
    contexts: Mutex<HashMap<String, EvaluationContext>>,
}

struct RecordingHook {
    name: String,
    state: Arc<HookState>,
}

impl RecordingHook {
    fn record(&self, stage: &str, context: &HookContext<'_>) {
        self.state
            .calls
            .lock()
            .unwrap()
            .push(format!("{}:{stage}", self.name));
        self.state
            .contexts
            .lock()
            .unwrap()
            .insert(stage.into(), context.evaluation_context.clone());
    }

    fn fails(&self, stage: &str) -> bool {
        self.state.failing_stage.lock().unwrap().as_deref() == Some(stage)
    }
}

fn hook_error(stage: &str) -> EvaluationError {
    EvaluationError::builder()
        .code(EvaluationErrorCode::General(format!("{stage} hook failed")))
        .message(format!("{stage} hook failed"))
        .build()
}

#[open_feature::async_trait]
impl Hook for RecordingHook {
    async fn before<'a>(
        &self,
        context: &HookContext<'a>,
        _hints: Option<&'a HookHints>,
    ) -> Result<Option<EvaluationContext>, EvaluationError> {
        self.record("before", context);
        if self.fails("before") {
            return Err(hook_error("before"));
        }
        Ok(self
            .state
            .added_entry
            .lock()
            .unwrap()
            .clone()
            .map(|(key, value)| {
                context
                    .evaluation_context
                    .clone()
                    .with_custom_field(key, value)
            }))
    }

    async fn after<'a>(
        &self,
        context: &HookContext<'a>,
        details: &EvaluationDetails<Value>,
        _hints: Option<&'a HookHints>,
    ) -> Result<(), EvaluationError> {
        self.record("after", context);
        self.state
            .details
            .lock()
            .unwrap()
            .insert("after".into(), details.clone());
        if self.fails("after") {
            return Err(hook_error("after"));
        }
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
        details: &EvaluationDetails<Value>,
        _hints: Option<&'a HookHints>,
    ) {
        self.record("finally", context);
        self.state
            .details
            .lock()
            .unwrap()
            .insert("finally".into(), details.clone());
    }
}

// ============================================================
//  World
// ============================================================

#[derive(World)]
#[world(init = Self::new)]
pub struct OfWorld {
    api: OpenFeature,
    flags: InMemoryFlags,
    domain: String,
    client: Option<Client>,
    flag: Option<(FlagType, String, serde_json::Value)>,
    context: EvaluationContext,
    original_context: Option<EvaluationContext>,
    api_context: EvaluationContext,
    client_context: EvaluationContext,
    hook: Arc<HookState>,
    options_hooks: Option<Arc<HookState>>,
    levels: Vec<String>,
    outcome: Option<Outcome>,
    evaluated_concurrently: bool,
}

impl fmt::Debug for OfWorld {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfWorld")
            .field("domain", &self.domain)
            .field("flag", &self.flag)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl OfWorld {
    fn new() -> Self {
        Self {
            api: OpenFeature::default(),
            flags: InMemoryFlags::load(),
            domain: String::new(),
            client: None,
            flag: None,
            context: EvaluationContext::default(),
            original_context: None,
            api_context: EvaluationContext::default(),
            client_context: EvaluationContext::default(),
            hook: Arc::default(),
            options_hooks: None,
            levels: Vec::new(),
            outcome: None,
            evaluated_concurrently: false,
        }
    }

    async fn use_provider(&mut self, domain: &str, mode: Mode) {
        let provider = ConformanceProvider::new(self.flags.clone(), mode);
        compat::register(&mut self.api, domain, provider).await;
        self.domain = domain.to_string();
        self.client = Some(if domain.is_empty() {
            self.api.create_client()
        } else {
            self.api.create_named_client(domain)
        });
    }

    fn client(&mut self) -> &mut Client {
        self.client.as_mut().expect("no client")
    }

    async fn evaluate(&mut self, options: Option<&EvaluationOptions>) {
        let (flag_type, key, _) = self.flag.clone().expect("no flag");
        let context = (self.context != EvaluationContext::default()).then_some(&self.context);
        let client = self.client.as_ref().expect("no client");
        self.outcome = Some(compat::evaluate(client, flag_type, &key, context, options).await);
    }

    /// Evaluate on a single-threaded runtime while the provider holds the resolution open until
    /// another task on that thread releases it. The evaluation finishes only if it yields the
    /// thread while it waits for the provider (spec 1.4.12).
    async fn evaluate_concurrently(&mut self) {
        let (flag_type, key, _) = self.flag.clone().expect("no flag");
        let context = (self.context != EvaluationContext::default()).then(|| self.context.clone());
        let client = self.client.take().expect("no client");
        let gate = Gate::default();
        *self.flags.gate.lock().unwrap() = Some(gate.clone());

        let (sender, receiver) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap();
            let outcome = runtime.block_on(async {
                let releaser = tokio::spawn(async move {
                    gate.started.notified().await;
                    gate.release.notify_one();
                });
                let outcome =
                    compat::evaluate(&client, flag_type, &key, context.as_ref(), None).await;
                releaser.await.unwrap();
                outcome
            });
            let _ = sender.send((client, outcome));
        });

        let (client, outcome) = tokio::time::timeout(Duration::from_secs(10), receiver)
            .await
            .expect("the evaluation blocked the thread while the provider was waiting")
            .expect("the evaluation thread panicked");
        self.client = Some(client);
        self.outcome = Some(outcome);
        self.evaluated_concurrently = true;
    }

    fn outcome(&self) -> &Outcome {
        self.outcome.as_ref().expect("flag was not evaluated")
    }

    /// The evaluation details, which the SDK does not return when an evaluation fails.
    fn details(&self) -> &Outcome {
        let outcome = self.outcome();
        if let Some(error) = &outcome.error {
            panic!("the SDK returned Err({error}) instead of evaluation details");
        }
        outcome
    }

    fn add_level_entry(&mut self, level: &str, key: &str, value: &str) {
        match level {
            "API" => {
                self.api_context.add_custom_field(key, value);
            }
            "Client" => {
                self.client_context.add_custom_field(key, value);
            }
            "Invocation" => {
                self.context.add_custom_field(key, value);
            }
            "Before Hooks" => {
                *self.hook.added_entry.lock().unwrap() = Some((key.into(), value.into()));
            }
            "Transaction" => panic!("the SDK has no transaction context propagation"),
            other => panic!("unknown level {other}"),
        }
    }
}

fn parse_typed(flag_type: FlagType, text: &str) -> serde_json::Value {
    match flag_type {
        FlagType::Boolean => text.parse::<bool>().unwrap().into(),
        FlagType::Integer => text.parse::<i64>().unwrap().into(),
        FlagType::Float => text.parse::<f64>().unwrap().into(),
        FlagType::String => text.into(),
        FlagType::Object => serde_json::from_str(text).unwrap(),
    }
}

/// Integers compare exactly. Other numbers compare as `f64`, so `1` equals `1.0`.
fn values_equal(left: &serde_json::Value, right: &serde_json::Value) -> bool {
    if let (Some(l), Some(r)) = (left.as_i64(), right.as_i64()) {
        return l == r;
    }
    match (left.as_f64(), right.as_f64()) {
        (Some(l), Some(r)) => l == r,
        _ => left == right,
    }
}

// ============================================================
//  Providers
// ============================================================

#[given("a stable provider")]
async fn stable_provider(world: &mut OfWorld) {
    world.use_provider("", Mode::Stable).await;
}

#[given("a stable provider with retrievable context is registered")]
async fn retrievable_context_provider(world: &mut OfWorld) {
    world.use_provider("", Mode::Stable).await;
}

#[given(regex = r"^a (not ready|error|fatal|stale) provider$")]
async fn provider_in_state(world: &mut OfWorld, state: String) {
    let mode = match state.as_str() {
        "not ready" => Mode::NotReady,
        "error" => Mode::Error,
        "fatal" => Mode::Fatal,
        _ => Mode::Stale,
    };
    world.use_provider(&state, mode).await;
}

#[then(regex = r#"^the provider status should be "(.*)"$"#)]
async fn provider_status(world: &mut OfWorld, expected: String) {
    let status = compat::provider_status(world.client.as_ref().unwrap())
        .await
        .expect("`Client` has no provider status accessor");
    assert_eq!(status, expected);
}

// ============================================================
//  Flags and context
// ============================================================

#[given(regex = r#"^an? ([A-Za-z]+)-flag with key "(.*)" and a fallback value "(.*)"$"#)]
async fn a_flag(world: &mut OfWorld, flag_type: String, key: String, default: String) {
    let flag_type = FlagType::parse(&flag_type);
    world.flag = Some((flag_type, key, parse_typed(flag_type, &default)));
}

#[given(regex = r#"^a context containing a key "(.*)", with type "(.*)" and with value "(.*)"$"#)]
async fn context_entry(world: &mut OfWorld, key: String, value_type: String, value: String) {
    let value: EvaluationContextFieldValue = match value_type.as_str() {
        "String" => value.into(),
        "Integer" => value.parse::<i64>().unwrap().into(),
        "Float" => value.parse::<f64>().unwrap().into(),
        "Boolean" => value.parse::<bool>().unwrap().into(),
        other => panic!("unknown context type {other}"),
    };
    world.context.add_custom_field(key, value);
}

#[given(regex = r#"^a context containing a key "(.*)" with null value$"#)]
async fn null_context_entry(world: &mut OfWorld, key: String) {
    let null = compat::null_field().expect("the SDK has no null context value");
    world.context.add_custom_field(key, null);
}

#[given("an evaluation context with modifiable data")]
async fn modifiable_context(world: &mut OfWorld) {
    world.context.add_custom_field("mutable", "original");
    world.original_context = Some(world.context.clone());
}

#[given("evaluation options containing specific hooks")]
async fn options_hooks(world: &mut OfWorld) {
    world.options_hooks = Some(Arc::default());
}

// ============================================================
//  Evaluation
// ============================================================

#[when(regex = r"^the flag was evaluated with details( asynchronously)?$")]
async fn evaluated(world: &mut OfWorld, asynchronously: String) {
    if asynchronously.is_empty() {
        world.evaluate(None).await;
    } else {
        world.evaluate_concurrently().await;
    }
}

#[when("the flag was evaluated with details using the evaluation options")]
async fn evaluated_with_options(world: &mut OfWorld) {
    let state = world.options_hooks.clone().expect("no evaluation options");
    let options = EvaluationOptions::default()
        .with_hook(RecordingHook {
            name: "first".into(),
            state: state.clone(),
        })
        .with_hook(RecordingHook {
            name: "second".into(),
            state,
        });
    world.evaluate(Some(&options)).await;
}

#[then(regex = r#"^the resolved details value should be "(.*)"$"#)]
async fn resolved_value(world: &mut OfWorld, expected: String) {
    let (flag_type, ..) = world.flag.clone().unwrap();
    let expected = parse_typed(flag_type, &expected);
    let actual = &world.details().value;
    assert!(values_equal(actual, &expected), "{actual} != {expected}");
}

#[then(regex = r#"^the reason should be "(.*)"$"#)]
async fn reason(world: &mut OfWorld, expected: String) {
    assert_eq!(world.details().reason.as_deref(), Some(expected.as_str()));
}

#[then(regex = r#"^the error-code should be "(.*)"$"#)]
async fn error_code(world: &mut OfWorld, expected: String) {
    assert_eq!(
        world.outcome().error_code.as_deref(),
        Some(expected.as_str())
    );
}

#[then(regex = r#"^the variant should be "(.*)"$"#)]
async fn variant(world: &mut OfWorld, expected: String) {
    assert_eq!(world.details().variant.as_deref(), Some(expected.as_str()));
}

#[then(regex = r#"^the flag key should be "(.*)"$"#)]
async fn flag_key(world: &mut OfWorld, expected: String) {
    assert_eq!(world.details().flag_key, expected);
}

#[then("the evaluation should complete without blocking")]
async fn completed(world: &mut OfWorld) {
    assert!(
        world.evaluated_concurrently,
        "the flag was not evaluated asynchronously"
    );
    world.outcome();
}

#[then("the resolved metadata should contain")]
async fn metadata_contains(world: &mut OfWorld, step: &Step) {
    let table = step.table.as_ref().unwrap();
    for row in table.rows.iter().skip(1) {
        let (key, kind, value) = (&row[0], &row[1], &row[2]);
        let expected = match kind.as_str() {
            "String" => FlagMetadataValue::String(value.clone()),
            "Integer" => FlagMetadataValue::Int(value.parse().unwrap()),
            "Float" => FlagMetadataValue::Float(value.parse().unwrap()),
            "Boolean" => FlagMetadataValue::Bool(value.parse().unwrap()),
            other => panic!("unknown metadata type {other}"),
        };
        assert_eq!(
            world.details().metadata.values.get(key),
            Some(&expected),
            "{key}"
        );
    }
}

#[then("the resolved metadata is empty")]
async fn metadata_empty(world: &mut OfWorld) {
    assert!(world.details().metadata.values.is_empty());
}

#[then("the specified hooks should execute during evaluation")]
async fn options_hooks_ran(world: &mut OfWorld) {
    let calls = world
        .options_hooks
        .as_ref()
        .unwrap()
        .calls
        .lock()
        .unwrap()
        .clone();
    assert!(calls.contains(&"first:before".into()) && calls.contains(&"second:before".into()));
}

#[then("the hook order should be maintained")]
async fn options_hooks_order(world: &mut OfWorld) {
    let calls = world
        .options_hooks
        .as_ref()
        .unwrap()
        .calls
        .lock()
        .unwrap()
        .clone();
    let position = |call: &str| calls.iter().position(|c| c == call).unwrap();
    assert!(position("first:before") < position("second:before"));
    assert!(position("second:after") < position("first:after"));
}

#[then("the original evaluation context should remain unmodified")]
async fn context_unmodified(world: &mut OfWorld) {
    assert_eq!(Some(&world.context), world.original_context.as_ref());
}

#[then("the evaluation details should be immutable")]
async fn details_immutable(world: &mut OfWorld) {
    world.details();
    assert!(
        compat::flag_metadata_is_immutable(),
        "FlagMetadata::values is public, so callers can change flag metadata"
    );
}

// ============================================================
//  Hooks
// ============================================================

#[given("a client with added hook")]
async fn client_with_hook(world: &mut OfWorld) {
    let hook = RecordingHook {
        name: "client".into(),
        state: world.hook.clone(),
    };
    let client = world.client.take().unwrap();
    world.client = Some(client.with_hook(hook));
}

#[given(regex = r#"^the "(.*)" hook returns an error$"#)]
async fn hook_returns_error(world: &mut OfWorld, stage: String) {
    *world.hook.failing_stage.lock().unwrap() = Some(stage);
}

#[given(regex = r#"^the "before" hook adds a context entry with key "(.*)" and value "(.*)"$"#)]
async fn hook_adds_entry(world: &mut OfWorld, key: String, value: String) {
    *world.hook.added_entry.lock().unwrap() = Some((key, value));
}

#[then(regex = r#"^the "(.*)" hooks? should have been executed$"#)]
async fn hook_executed(world: &mut OfWorld, stages: String) {
    let calls = world.hook.calls.lock().unwrap().clone();
    for stage in stages.split(", ") {
        assert!(
            calls.contains(&format!("client:{stage}")),
            "{stage} not executed: {calls:?}"
        );
    }
}

#[then(regex = r#"^the "(.*)" hooks should be called with evaluation details$"#)]
async fn hook_details(world: &mut OfWorld, stages: String, step: &Step) {
    let table = step.table.as_ref().unwrap();
    for stage in stages.split(", ") {
        let details = world.hook.details.lock().unwrap().get(stage).cloned();
        let details = details.unwrap_or_else(|| panic!("{stage} hook got no details"));
        for row in table.rows.iter().skip(1) {
            let (key, expected) = (&row[1], &row[2]);
            let expected = (expected != "null").then(|| expected.clone());
            let actual = match key.as_str() {
                "flag_key" => Some(details.flag_key.clone()),
                "value" => Some(match compat::value_to_json(&details.value) {
                    serde_json::Value::String(v) => v,
                    other => other.to_string(),
                }),
                "variant" => details.variant.clone(),
                "reason" => details.reason.as_ref().map(ToString::to_string),
                "error_code" => compat::details_error_code(&details),
                other => panic!("unknown detail {other}"),
            };
            assert_eq!(actual, expected, "{stage} hook {key}");
        }
    }
}

#[then(
    regex = r#"^the "(.*)" hooks should be called with a context entry with key "(.*)" and value "(.*)"$"#
)]
async fn hook_context_entry(world: &mut OfWorld, stages: String, key: String, value: String) {
    for stage in stages.split(", ") {
        let context = world
            .hook
            .contexts
            .lock()
            .unwrap()
            .get(stage)
            .cloned()
            .unwrap();
        assert_eq!(
            context.custom_fields.get(&key),
            Some(&EvaluationContextFieldValue::from(value.as_str())),
            "{stage}"
        );
    }
}

// ============================================================
//  Context merging
// ============================================================

#[given(
    regex = r#"^A context entry with key "(.*)" and value "(.*)" is added to the "(.*)" level$"#
)]
async fn level_entry(world: &mut OfWorld, key: String, value: String, level: String) {
    world.add_level_entry(&level, &key, &value);
}

#[given("A table with levels of increasing precedence")]
async fn levels_table(world: &mut OfWorld, step: &Step) {
    world.levels = step
        .table
        .as_ref()
        .unwrap()
        .rows
        .iter()
        .map(|row| row[0].clone())
        .collect();
}

#[given(
    regex = r#"^Context entries for each level from API level down to the "(.*)" level, with key "(.*)" and value "(.*)"$"#
)]
async fn level_entries(world: &mut OfWorld, last: String, key: String, value: String) {
    for level in world.levels.clone() {
        world.add_level_entry(&level, &key, &value);
        if level == last {
            break;
        }
    }
}

#[when("Some flag was evaluated")]
async fn some_flag_evaluated(world: &mut OfWorld) {
    world
        .api
        .set_evaluation_context(world.api_context.clone())
        .await;
    let context = world.client_context.clone();
    world.client().set_evaluation_context(context);

    let hook = RecordingHook {
        name: "client".into(),
        state: world.hook.clone(),
    };
    let client = world.client.take().unwrap();
    world.client = Some(client.with_hook(hook));

    world.flag = Some((FlagType::Boolean, "boolean-flag".into(), false.into()));
    world.evaluate(None).await;
}

#[then(regex = r#"^The merged context contains an entry with key "(.*)" and value "(.*)"$"#)]
async fn merged_context(world: &mut OfWorld, key: String, value: String) {
    let seen = world
        .flags
        .seen_context
        .lock()
        .unwrap()
        .clone()
        .expect("provider saw no context");
    assert_eq!(
        seen.custom_fields.get(&key),
        Some(&EvaluationContextFieldValue::from(value.as_str()))
    );
}

// ============================================================
//  Runner
// ============================================================

/// The scenarios expected to fail, one per line as `<file>:<line>: <scenario>`.
const EXPECTED_FAILURES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/conformance/expected-failures.txt"
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Passed,
    Failed,
    /// A step has no definition.
    Undefined,
    /// A step matches more than one definition.
    Ambiguous,
}

/// The libtest arguments that `cargo test` passes to every test target. Each scenario is a test
/// named `conformance::<file>:<line>: <scenario>`, so `cargo test <filter>` selects scenarios
/// the same way it selects unit tests.
#[derive(Debug, Default)]
struct Args {
    filters: Vec<String>,
    skip: Vec<String>,
    exact: bool,
    list: bool,
    ignored: bool,
}

impl Args {
    fn parse() -> Self {
        let mut args = Self::default();
        let mut iter = std::env::args().skip(1);
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--exact" => args.exact = true,
                "--list" => args.list = true,
                "--ignored" => args.ignored = true,
                "--skip" => args.skip.extend(iter.next()),
                "--test-threads" | "--color" | "--format" | "--logfile" | "--shuffle-seed"
                | "-Z" => {
                    iter.next();
                }
                _ if arg.starts_with('-') => {}
                _ => args.filters.push(arg),
            }
        }
        args
    }

    fn selects(&self, name: &str) -> bool {
        let matches = |pattern: &String| {
            if self.exact {
                name == pattern
            } else {
                name.contains(pattern.as_str())
            }
        };
        !self.ignored
            && (self.filters.is_empty() || self.filters.iter().any(matches))
            && !self.skip.iter().any(matches)
    }

    fn selects_all(&self) -> bool {
        self.filters.is_empty() && self.skip.is_empty() && !self.ignored
    }
}

fn scenario_id(feature: &gherkin::Feature, scenario: &gherkin::Scenario) -> String {
    let file = feature
        .path
        .as_deref()
        .and_then(Path::file_name)
        .map_or_else(
            || feature.name.clone(),
            |f| f.to_string_lossy().into_owned(),
        );
    format!("{file}:{}: {}", scenario.position.line, scenario.name)
}

/// Select the scenarios that `args` names and that carry none of the `excluded` tags. With
/// `listed`, record their names instead of running them.
fn selector(
    args: Arc<Args>,
    excluded: Vec<&'static str>,
    listed: Option<Arc<Mutex<Vec<String>>>>,
) -> impl Fn(&gherkin::Feature, Option<&gherkin::Rule>, &gherkin::Scenario) -> bool {
    move |feature, rule, scenario| {
        let tagged = feature
            .tags
            .iter()
            .chain(rule.iter().flat_map(|rule| &rule.tags))
            .chain(&scenario.tags)
            .any(|tag| excluded.contains(&tag.as_str()));
        let name = format!("conformance::{}", scenario_id(feature, scenario));
        if tagged || !args.selects(&name) {
            return false;
        }
        match &listed {
            Some(listed) => {
                listed.lock().unwrap().push(name);
                false
            }
            None => true,
        }
    }
}

fn report(problem: &str, ids: &[&String]) -> bool {
    for id in ids {
        eprintln!("conformance: {problem}: {id}");
    }
    !ids.is_empty()
}

#[tokio::main]
async fn main() {
    let args = Arc::new(Args::parse());
    let source = std::env::var("CONFORMANCE_FEATURES").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/conformance/features").to_string()
    });

    // The `gherkin` crate rejects `\"` inside table cells, which the spec's files use for JSON
    // values; the reference parser keeps unknown escapes as-is. Parse a copy with every `\"`
    // replaced by `"`. The spec's files use `\"` only in table cells.
    let features = Path::new(env!("CARGO_TARGET_TMPDIR")).join("conformance-features");
    let _ = std::fs::remove_dir_all(&features);
    std::fs::create_dir_all(&features).unwrap();
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "feature") {
            let text = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\\\"", "\"");
            std::fs::write(features.join(path.file_name().unwrap()), text).unwrap();
        }
    }

    // `CONFORMANCE_EXCLUDE=java` skips the tags the Java SDK excludes, for comparable numbers.
    let excluded: Vec<&'static str> = match std::env::var("CONFORMANCE_EXCLUDE").as_deref() {
        Ok("java") => vec![
            "deprecated",
            "reason-codes-cached",
            "async",
            "immutability",
            "evaluation-options",
        ],
        _ => vec!["deprecated"],
    };
    // Only a run of every bundled scenario may rewrite or fully check the baseline. A custom
    // `CONFORMANCE_FEATURES` directory can hold any subset of the spec's files.
    let complete = std::env::var_os("CONFORMANCE_FEATURES").is_none()
        && args.selects_all()
        && excluded == ["deprecated"];

    if args.list {
        let listed: Arc<Mutex<Vec<String>>> = Arc::default();
        let writer = OfWorld::cucumber()
            .with_writer(
                writer::Basic::new(
                    std::io::sink(),
                    writer::Coloring::Never,
                    writer::Verbosity::Default,
                )
                .summarized(),
            )
            .with_default_cli()
            .filter_run(features, selector(args, excluded, Some(listed.clone())))
            .await;
        if writer.parsing_errors() > 0 {
            eprintln!("conformance: the feature files did not parse");
            std::process::exit(1);
        }
        for name in listed.lock().unwrap().iter() {
            println!("{name}: test");
        }
        return;
    }

    let results = Arc::new(Mutex::new(BTreeMap::new()));
    let writer = OfWorld::cucumber()
        .fail_on_skipped()
        .after({
            let results = results.clone();
            move |feature, _rule, scenario, finished, _world| {
                let status = match finished {
                    ScenarioFinished::StepPassed => Status::Passed,
                    ScenarioFinished::StepSkipped => Status::Undefined,
                    ScenarioFinished::StepFailed(_, _, StepError::AmbiguousMatch(_)) => {
                        Status::Ambiguous
                    }
                    ScenarioFinished::StepFailed(..) | ScenarioFinished::BeforeHookFailed(_) => {
                        Status::Failed
                    }
                };
                results
                    .lock()
                    .unwrap()
                    .insert(scenario_id(feature, scenario), status);
                Box::pin(async {})
            }
        })
        .with_default_cli()
        .filter_run(features, selector(args, excluded, None))
        .await;

    if writer.parsing_errors() > 0 || writer.hook_errors() > 0 {
        eprintln!("conformance: the feature files did not parse or a hook failed");
        std::process::exit(1);
    }

    // Scenarios fail today because the SDK lacks APIs. The run fails when a scenario's result
    // differs from expected-failures.txt, so each change shows which scenarios it fixes.
    let results = results.lock().unwrap();
    let with = |status| {
        results
            .iter()
            .filter(move |(_, s)| **s == status)
            .map(|(id, _)| id)
    };
    let update = std::env::var_os("CONFORMANCE_UPDATE").is_some();
    if update && !complete {
        eprintln!(
            "conformance: CONFORMANCE_UPDATE needs a run of every bundled scenario; \
             expected-failures.txt is unchanged"
        );
        std::process::exit(1);
    }
    if update {
        let failures: String = with(Status::Failed).map(|id| format!("{id}\n")).collect();
        std::fs::write(
            EXPECTED_FAILURES,
            format!(
                "# Scenarios that fail on this SDK. Rewrite with CONFORMANCE_UPDATE=1.\n{failures}"
            ),
        )
        .unwrap();
    }
    let expected: BTreeSet<String> = std::fs::read_to_string(EXPECTED_FAILURES)
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect();

    let undefined: Vec<_> = with(Status::Undefined).collect();
    let failed: Vec<_> = with(Status::Failed)
        .filter(|id| !expected.contains(*id))
        .collect();
    let passed: Vec<_> = with(Status::Passed)
        .filter(|id| expected.contains(*id))
        .collect();
    let missing: Vec<_> = if complete {
        expected
            .iter()
            .filter(|id| !results.contains_key(*id))
            .collect()
    } else {
        Vec::new()
    };

    let ambiguous: Vec<_> = with(Status::Ambiguous).collect();

    let mut problems = report("a step has no definition", &undefined);
    problems |= report("a step matches more than one definition", &ambiguous);
    problems |= report("unexpected failure", &failed);
    problems |= report("now passes, remove it from expected-failures.txt", &passed);
    problems |= report("listed in expected-failures.txt but did not run", &missing);
    println!(
        "conformance: {} of {} scenarios passed",
        with(Status::Passed).count(),
        results.len()
    );
    if problems {
        eprintln!(
            "conformance: run with CONFORMANCE_UPDATE=1 to rewrite \
             tests/conformance/expected-failures.txt if the change is intended"
        );
        std::process::exit(1);
    }
}
