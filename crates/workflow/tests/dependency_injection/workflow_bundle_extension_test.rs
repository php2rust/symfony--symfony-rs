//! Port of Tests/DependencyInjection/WorkflowBundleExtensionTest.php.
//!
//! The configuration files of `Fixtures` are the functions of
//! `workflow_files.rs`.
//!
//! Upstream: symfony/workflow Tests/DependencyInjection/WorkflowBundleExtensionTest.php

use std::cell::Cell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_workflow::bundle::WorkflowBundle;
use php2rs_rustfony_workflow::dependency_injection::services::{
    DEFINITION_VALIDATOR_INTERFACE, definition_validator_value, register_classes,
};
use php2rs_rustfony_workflow::dependency_injection::{
    WorkflowAttributePass, WorkflowDebugPass, WorkflowGuardListenerPass, WorkflowValidatorPass,
};
use php2rs_rustfony_workflow::metadata::InMemoryMetadataStore;
use php2rs_rustfony_workflow::support_strategy::InstanceOfSupportStrategy;
use php2rs_rustfony_workflow::validator::DefinitionValidatorInterface;
use php2rs_rustfony_workflow::{Result, WorkflowEvents};
use rstest::rstest;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::compiler::{Pass, PassType, RemoveMissingDependenciesPass};
use symfony_dependency_injection::kernel::BundleInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};
use symfony_event_dispatcher::dependency_injection::AddEventAliasesPass;

use super::places;
use super::support::{
    assert_compile_fails, assert_transition, at, compile, definition, id_of, transitions,
};
use super::workflow_files::{self as files, DEFINITION_VALIDATOR, EXTENSION_TEST};

const INVALID_CONFIGURATION_EXCEPTION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";
const INVALID_DEFINITION_EXCEPTION: &str =
    "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException";
const WORKFLOW_VALIDATOR_WITH_CONSTRUCTOR: &str =
    "Symfony\\Component\\Workflow\\Tests\\DependencyInjection\\WorkflowValidatorWithConstructor";

thread_local! {
    /// `DefinitionValidator::$called`.
    static CALLED: Cell<bool> = const { Cell::new(false) };
}

/// `Tests\Fixtures\DefinitionValidator`.
struct DefinitionValidator;

impl DefinitionValidatorInterface for DefinitionValidator {
    fn validate(
        &self,
        _definition: &php2rs_rustfony_workflow::Definition,
        _name: &str,
    ) -> Result<()> {
        CALLED.set(true);
        Ok(())
    }
}

/// A container with the classes of the test.
fn new_container(debug: bool) -> ContainerBuilder {
    let mut container = ContainerBuilder::new();
    let mut registry = (*container.class_registry()).clone();
    symfony_event_dispatcher::dependency_injection::register_classes(&mut registry);
    register_classes(&mut registry);
    // symfony/console is installed, with or without the port's feature
    if registry
        .class("Symfony\\Component\\Console\\Command\\Command")
        .is_none()
    {
        registry.add_class(ClassMetadata::class(
            "Symfony\\Component\\Console\\Command\\Command",
        ));
    }
    registry.add_class(ClassMetadata::class("DateTime"));
    registry.add_class(ClassMetadata::class("stdClass"));
    registry.add_class(ClassMetadata::class(EXTENSION_TEST));
    registry.add_class(places::metadata().with_file("Places.php"));
    registry.add_class(
        ClassMetadata::class(DEFINITION_VALIDATOR)
            .with_interfaces(&[DEFINITION_VALIDATOR_INTERFACE])
            .with_constructor(|_| {
                Ok(definition_validator_value(
                    DEFINITION_VALIDATOR,
                    Arc::new(DefinitionValidator),
                ))
            }),
    );
    registry.add_class(
        ClassMetadata::class(WORKFLOW_VALIDATOR_WITH_CONSTRUCTOR)
            .with_interfaces(&[DEFINITION_VALIDATOR_INTERFACE])
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![ParameterMetadata::new("enabled", Some("bool"))]),
            ),
    );
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("kernel.debug", debug).unwrap();
    container
}

/// `createContainer($debug)`.
fn create_container(debug: bool) -> ContainerBuilder {
    let mut container = new_container(debug);
    let extension = WorkflowBundle::bundle().get_container_extension().unwrap();
    container.register_extension(extension.unwrap());
    let passes = container.get_compiler_pass_config();
    passes.set_before_optimization_passes(Vec::new());
    passes.set_optimization_passes(Vec::new());
    passes.set_before_removing_passes(Vec::new());
    passes.set_removing_passes(Vec::new());
    passes.set_after_removing_passes(Vec::new());
    container
}

/// `createContainerFromFile($file, compile: false)`.
fn not_compiled(config: PhpArray) -> ContainerBuilder {
    let mut container = create_container(false);
    container
        .load_from_extension("workflow", Some(config))
        .unwrap();
    container
}

/// `createContainerFromFile($file)`.
#[track_caller]
fn compiled(config: PhpArray) -> ContainerBuilder {
    let mut container = not_compiled(config);
    compile(&mut container);
    container
}

fn add_validator_pass(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(WorkflowValidatorPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
}

/// `$definition->getTag($tag)[0][$key]`.
#[track_caller]
fn tag(definition: &Definition, tag: &str, key: &str) -> Value {
    at(definition.tag(tag), &[0.into(), key.into()])
}

#[expect(
    clippy::too_many_lines,
    reason = "one upstream test, kept in its order"
)]
#[test]
fn testWorkflows() {
    CALLED.set(false);

    let mut container = not_compiled(files::workflows());
    add_validator_pass(&mut container);
    compile(&mut container);

    let workflow = definition(&container, "workflow.article");
    assert_eq!(Some("workflow.abstract".to_owned()), workflow.parent());

    for index in ["index_0", "index_1", "index_3"] {
        workflow.argument(index).unwrap();
    }
    assert_eq!(
        Value::Null,
        workflow.argument("index_4").unwrap(),
        "Workflows has eventsToDispatch=null"
    );

    assert_eq!(
        php_array![php_array!["name" => "article"]],
        workflow.tag("workflow.workflow")
    );
    assert_eq!(Value::from("article"), tag(&workflow, "workflow", "name"));
    assert_eq!(
        Value::Array(php_array![EXTENSION_TEST]),
        tag(&workflow, "workflow", "supports")
    );
    assert_eq!(Value::Null, tag(&workflow, "workflow", "support_strategy"));
    assert_eq!(Value::Null, tag(&workflow, "workflow", "source_class"));
    let metadata = Value::Array(php_array![
        "title" => "article workflow",
        "description" => "workflow for articles",
    ]);
    assert_eq!(metadata, tag(&workflow, "workflow", "metadata"));

    assert!(CALLED.get(), "DefinitionValidator is called");

    let workflow_definition = definition(&container, "workflow.article.definition");
    assert_eq!(
        Value::Array(php_array![
            "draft",
            "wait_for_journalist",
            "approved_by_journalist",
            "wait_for_spellchecker",
            "approved_by_spellchecker",
            "published",
        ]),
        workflow_definition.argument(0_i64).unwrap(),
        "Places are passed to the workflow definition"
    );
    assert_eq!(
        4,
        transitions(&container, "workflow.article.definition").len()
    );
    assert_eq!(
        Value::Array(php_array!["draft"]),
        workflow_definition.argument(2_i64).unwrap()
    );
    let metadata_store = definition(&container, "workflow.article.metadata_store");
    assert_eq!(
        Some(InMemoryMetadataStore::CLASS.to_owned()),
        metadata_store.class()
    );
    assert_eq!(metadata, metadata_store.argument(0_i64).unwrap());

    let state_machine = definition(&container, "state_machine.pull_request");
    assert_eq!(
        Some("state_machine.abstract".to_owned()),
        state_machine.parent()
    );
    assert_eq!(
        php_array![php_array!["name" => "pull_request"]],
        state_machine.tag("workflow.state_machine")
    );
    assert_eq!(
        Value::from("pull_request"),
        tag(&state_machine, "workflow", "name")
    );
    let metadata = Value::Array(php_array!["title" => "workflow title"]);
    assert_eq!(metadata, tag(&state_machine, "workflow", "metadata"));

    let state_machine_definition = definition(&container, "state_machine.pull_request.definition");
    assert_eq!(
        Value::Array(php_array![
            "start", "coding", "travis", "review", "merged", "closed"
        ]),
        state_machine_definition.argument(0_i64).unwrap(),
        "Places are passed to the state machine definition"
    );
    assert_eq!(
        9,
        transitions(&container, "state_machine.pull_request.definition").len()
    );
    assert_eq!(
        Value::Array(php_array!["start"]),
        state_machine_definition.argument(2_i64).unwrap()
    );
    assert_eq!(
        "state_machine.pull_request.metadata_store",
        id_of(&state_machine_definition.argument(3_i64).unwrap())
    );

    let metadata_store = definition(&container, "state_machine.pull_request.metadata_store");
    assert_eq!(
        Some(InMemoryMetadataStore::CLASS.to_owned()),
        metadata_store.class()
    );
    assert_eq!(metadata, metadata_store.argument(0_i64).unwrap());
    assert_eq!(
        Value::Array(php_array!["title" => "place start title"]),
        at(metadata_store.argument(1_i64).unwrap(), &["start".into()])
    );

    let transitions_metadata =
        Definition::from_value(&metadata_store.argument(2_i64).unwrap()).unwrap();
    assert_eq!(
        Some("SplObjectStorage".to_owned()),
        transitions_metadata.class()
    );
    let call = at(transitions_metadata.method_calls(), &[0.into()]);
    assert_eq!(Value::from("offsetSet"), at(call.clone(), &[0.into()]));
    let params = at(call, &[1.into()]);
    assert_eq!(2, params.as_array().unwrap().len());
    assert_eq!(
        ".state_machine.pull_request.transition.0",
        id_of(&at(params, &[0.into()]))
    );

    let marking_store = definition(&container, "workflow.service_marking_store_workflow")
        .argument(1_i64)
        .unwrap();
    assert_eq!("workflow_service", id_of(&marking_store));

    assert!(
        !definition(&container, "workflow.registry")
            .method_calls()
            .is_empty()
    );
}

#[test]
fn testWorkflowAreValidated() {
    let mut container = not_compiled(files::workflow_not_valid());
    add_validator_pass(&mut container);

    assert_compile_fails(
        container,
        INVALID_DEFINITION_EXCEPTION,
        "A transition from a place/state must have an unique name. Multiple transitions named \"go\" from place/state \"first\" were found on StateMachine \"my_workflow\".",
    );
}

/// A state machine `article` with one transition to `$to`.
fn article(places: PhpArray, to: PhpArray) -> PhpArray {
    php_array![
        "type" => "state_machine",
        "supports" => php_array![EXTENSION_TEST],
        "places" => places,
        "transitions" => php_array![
            "a_to_b" => php_array!["from" => php_array!["a"], "to" => to],
        ],
    ]
}

#[test]
fn testWorkflowValidationStateMachine() {
    let mut container = not_compiled(php_array![
        "article" => article(php_array!["a", "b", "c"], php_array!["b", "c"]),
    ]);
    add_validator_pass(&mut container);

    assert_compile_fails(
        container,
        INVALID_DEFINITION_EXCEPTION,
        "A transition from a place/state must have an unique name. Multiple transitions named \"a_to_b\" from place/state \"a\" were found on StateMachine \"article\".",
    );
}

#[rstest]
#[case(
    "classDoesNotExist",
    "Invalid configuration for path \"workflow.workflows.article.definition_validators.0\": The validation class \"classDoesNotExist\" does not exist."
)]
#[case(
    "DateTime",
    "Invalid configuration for path \"workflow.workflows.article.definition_validators.0\": The validation class \"DateTime\" is not an instance of \"Symfony\\Component\\Workflow\\Validator\\DefinitionValidatorInterface\"."
)]
#[case(
    WORKFLOW_VALIDATOR_WITH_CONSTRUCTOR,
    "Invalid configuration for path \"workflow.workflows.article.definition_validators.0\": The \"Symfony\\\\Component\\\\Workflow\\\\Tests\\\\DependencyInjection\\\\WorkflowValidatorWithConstructor\" validation class constructor must not have any arguments."
)]
fn testWorkflowValidationCustomBroken(#[case] class: &str, #[case] message: &str) {
    let mut workflow = article(php_array!["a", "b"], php_array!["b"]);
    workflow.insert("definition_validators", Value::Array(php_array![class]));

    assert_compile_fails(
        not_compiled(php_array!["article" => workflow]),
        INVALID_CONFIGURATION_EXCEPTION,
        message,
    );
}

#[test]
fn testWorkflowDefaultMarkingStoreDefinition() {
    let workflow_b = article(php_array!["a", "b"], php_array!["b"]);
    let mut workflow_a = workflow_b.clone();
    workflow_a.insert(
        "marking_store",
        Value::Array(php_array!["type" => "method", "property" => "status"]),
    );
    let container = compiled(php_array![
        "workflow_a" => workflow_a,
        "workflow_b" => workflow_b,
    ]);

    let marking_store = |id: &str| definition(&container, id).argument("index_1").unwrap();
    assert!(
        !marking_store("state_machine.workflow_a").is_null(),
        "workflow_a marking_store argument is not null"
    );
    assert!(
        marking_store("state_machine.workflow_b").is_null(),
        "workflow_b marking_store argument is null"
    );
}

#[test]
fn testSupportStrategyIsExposedOnTheTag() {
    let mut container = not_compiled(php_array!["article" => php_array![
        "type" => "workflow",
        "support_strategy" => "article_support",
        "places" => php_array!["draft", "published"],
        "transitions" => php_array![
            "publish" => php_array!["from" => "draft", "to" => "published"],
        ],
    ]]);
    container
        .register("article_support", Some(InstanceOfSupportStrategy::CLASS))
        .unwrap()
        .set_arguments(php_array!["stdClass"]);
    compile(&mut container);

    let workflow = definition(&container, "workflow.article");
    assert_eq!(
        Value::Array(PhpArray::new()),
        tag(&workflow, "workflow", "supports")
    );
    assert_eq!(
        Value::from("article_support"),
        tag(&workflow, "workflow", "support_strategy")
    );
}

#[test]
fn testWorkflowCannotHaveBothSupportsAndSupportStrategy() {
    assert_compile_fails(
        not_compiled(files::workflow_with_support_and_support_strategy()),
        INVALID_CONFIGURATION_EXCEPTION,
        "\"supports\" and \"support_strategy\" cannot be used together.",
    );
}

#[test]
fn testWorkflowWithoutSupportsNorSupportStrategyIsNotAddedToTheRegistry() {
    let container = compiled(files::workflow_without_support_and_support_strategy());

    assert!(container.has_definition("workflow.my_workflow"));
    assert_eq!(
        PhpArray::new(),
        definition(&container, "workflow.registry").method_calls()
    );
}

#[test]
fn testWorkflowWithSimplisticPlaceFollowedByComplexPlace() {
    let container =
        compiled(files::workflow_with_simplistic_place_follow_by_complex_place_config());

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is parsed and registered as a service"
    );
}

#[test]
fn testWorkflowWithComplexPlaceFollowedBySimplisticPlace() {
    let container =
        compiled(files::workflow_with_complex_place_follow_by_simplistic_place_config());

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is parsed and registered as a service"
    );
}

#[test]
fn testWorkflowWithSimplisticPlaceFollowedByComplexPlaceWithAlternativeSyntax() {
    assert_compile_fails(
        not_compiled(
            files::workflow_with_simplistic_place_follow_by_complex_place_config_with_alternative_syntax(),
        ),
        INVALID_CONFIGURATION_EXCEPTION,
        "Unrecognized option \"wait_for_journalist\" under \"workflow.workflows.article.places.1\". Available options are \"metadata\", \"name\".",
    );
}

#[test]
fn testWorkflowWithComplexPlaceFollowedBySimplisticPlaceWithAlternativeSyntax() {
    assert_compile_fails(
        not_compiled(
            files::workflow_with_complex_place_follow_by_simplistic_place_config_with_alternative_syntax(),
        ),
        INVALID_CONFIGURATION_EXCEPTION,
        "Unrecognized option \"draft\" under \"workflow.workflows.article.places.0\". Available options are \"metadata\", \"name\".",
    );
}

/// The places of the arcs of a transition, with their weights.
type Arcs<'a> = &'a [(&'a str, i64)];

#[test]
fn testWorkflowMultipleTransitionsWithSameName() {
    let container = compiled(files::workflow_with_multiple_transitions_with_same_name());

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is registered as a service"
    );
    let transitions = transitions(&container, "workflow.article.definition");
    assert_eq!(5, transitions.len());

    let expected: [(&str, Arcs<'_>, Arcs<'_>); 5] = [
        (
            "request_review",
            &[("draft", 1)],
            &[("wait_for_journalist", 1), ("wait_for_spellchecker", 1)],
        ),
        (
            "journalist_approval",
            &[("wait_for_journalist", 1)],
            &[("approved_by_journalist", 1)],
        ),
        (
            "spellchecker_approval",
            &[("wait_for_spellchecker", 1)],
            &[("approved_by_spellchecker", 1)],
        ),
        (
            "publish",
            &[
                ("approved_by_journalist", 1),
                ("approved_by_spellchecker", 1),
            ],
            &[("published", 1)],
        ),
        ("publish", &[("draft", 1)], &[("published", 2)]),
    ];
    for (i, (name, from, to)) in expected.into_iter().enumerate() {
        assert_transition(
            &container,
            &format!(".workflow.article.transition.{i}"),
            name,
            from,
            to,
            &transitions[i],
        );
    }
}

#[test]
fn testWorkflowEnumPlaces() {
    let container = compiled(files::workflow_enum_places());

    assert_eq!(
        Value::Array(php_array!["a", "b", "c"]),
        definition(&container, "state_machine.enum.definition")
            .argument(0_i64)
            .unwrap()
    );
    let transitions = transitions(&container, "state_machine.enum.definition");
    for (i, (name, from, to)) in [("one", "a", "b"), ("two", "b", "c")]
        .into_iter()
        .enumerate()
    {
        assert_transition(
            &container,
            &format!(".state_machine.enum.transition.{i}"),
            name,
            &[(from, 1)],
            &[(to, 1)],
            &transitions[i],
        );
    }
}

#[test]
fn testWorkflowGlobPlaces() {
    let container = compiled(files::workflow_glob_places());

    assert_eq!(
        Value::Array(php_array!["a", "b", "c"]),
        definition(&container, "state_machine.enum.definition")
            .argument(0_i64)
            .unwrap()
    );
}

/// The variables that `GuardListener` gives its expressions, sorted.
#[cfg(feature = "security")]
fn guard_variables() -> Vec<String> {
    use std::sync::Mutex;

    use php2rs_compatibility_tools::value::PhpString;
    use php2rs_rustfony_workflow::event::GuardEvent;
    use php2rs_rustfony_workflow::event_listener::{Guard, GuardListener, expression_language};
    use php2rs_rustfony_workflow::{Marking, Transition};
    use symfony_security_core::authentication::token::storage::token_storage::TokenStorage;
    use symfony_security_core::role::role_hierarchy::RoleHierarchy;

    use crate::fixtures::Subject;

    let seen = Arc::new(Mutex::new(Vec::new()));
    let spy = Arc::clone(&seen);
    let mut language = expression_language::new().unwrap();
    language
        .register(
            "spy",
            |_| Ok(PhpString::from("true")),
            move |variables, _| {
                *spy.lock().unwrap() = variables
                    .keys()
                    .map(symfony_dependency_injection::bundle_support::config::key)
                    .collect();
                Ok(Value::Bool(true))
            },
        )
        .unwrap();
    let listener = GuardListener::new(
        vec![("guard".to_owned(), vec![Guard::from("spy()")])],
        Arc::new(language),
        Arc::new(TokenStorage::new()),
        Value::Null,
        Value::Null,
        Some(Arc::new(RoleHierarchy::new(vec![]))),
        Value::Null,
    );
    let mut event = GuardEvent::new(
        Subject::new().object(),
        Marking::default(),
        Arc::new(Transition::new("t", ["a"], ["b"]).unwrap()),
        None,
    );
    listener.on_transition(&mut event, "guard").unwrap();
    let mut variables = seen.lock().unwrap().clone();
    variables.sort();
    variables
}

#[test]
fn testWorkflowGuardExpressions() {
    let container = compiled(files::workflow_with_guard_expression());

    assert_eq!(
        Value::Bool(true),
        container
            .get_parameter("workflow.has_guard_listeners")
            .unwrap(),
        "Workflow guard listeners parameter is enabled"
    );
    let guard = definition(&container, ".workflow.article.listener.guard");
    assert_eq!(
        php_array![php_array![
            "event" => "workflow.article.guard.publish",
            "method" => "onTransition",
        ]],
        guard.tag("kernel.event_listener")
    );
    let guards = guard.argument(0_i64).unwrap();
    assert_eq!(
        1,
        guards.as_array().unwrap().len(),
        "Workflow guard configuration contains one element per transition name"
    );
    let guards = at(guards, &["workflow.article.guard.publish".into()]);
    for (i, (transition, expression)) in [
        (".workflow.article.transition.3", "!!true"),
        (".workflow.article.transition.4", "!!false"),
    ]
    .into_iter()
    .enumerate()
    {
        let index = i64::try_from(i).unwrap();
        let guard = Definition::from_value(&at(guards.clone(), &[index.into()])).unwrap();
        assert_eq!(transition, id_of(&guard.argument(0_i64).unwrap()));
        assert_eq!(Value::from(expression), guard.argument(1_i64).unwrap());
    }

    let expression_language = definition(&container, "workflow.security.expression_language");
    let cache = expression_language.argument(0_i64).unwrap();
    let cache = Reference::from_value(&cache).unwrap();
    assert_eq!("cache.workflow_expression_language", cache.id());
    assert_eq!(InvalidBehavior::Null, cache.invalid_behavior());
    let compiled = |key: &str| tag(&expression_language, "expression_language.compiled", key);
    assert_eq!(
        Value::Array(php_array!["!!true", "!!false"]),
        compiled("expressions")
    );
    assert_eq!(
        Value::from("the guards of the \"article\" workflow"),
        compiled("source")
    );

    #[cfg(feature = "security")]
    {
        let variables = guard_variables().into_iter().map(Value::from);
        let mut expected: Vec<Value> = compiled("variables")
            .as_array()
            .unwrap()
            .values()
            .cloned()
            .collect();
        expected.sort_by_key(|name| name.to_php_string().unwrap().to_string_lossy().into_owned());
        assert_eq!(expected, variables.collect::<Vec<_>>());
    }
}

/// `createContainerFromFile('workflows_enabled', compile: false, debug:
/// $debug)`: the file loads `null`.
fn workflows_enabled(debug: bool) -> ContainerBuilder {
    let mut container = create_container(debug);
    container.load_from_extension("workflow", None).unwrap();
    container
}

#[test]
fn testWorkflowServicesCanBeEnabled() {
    let mut container = workflows_enabled(false);
    compile(&mut container);

    assert!(container.has_definition("workflow.registry"));
    assert!(container.has_definition("console.command.workflow_dump"));
    assert!(
        !definition(&container, "workflow.security.expression_language")
            .has_tag("expression_language.compiled")
    );
}

#[test]
fn testWorkflowServicesAreEnabledByDefault() {
    let container = compiled(PhpArray::new());

    assert!(container.has_definition("workflow.registry"));
    assert!(container.has_definition("console.command.workflow_dump"));
}

#[test]
fn testWorkflowServicesCanBeDisabled() {
    let container = compiled(php_array!["enabled" => false]);

    assert!(!container.has_definition("workflow.registry"));
    assert!(!container.has_definition("console.command.workflow_dump"));
}

#[rstest]
#[case::without_debug(false)]
#[case::with_debug(true)]
fn testDataCollectorFollowsTheProfiler(#[case] debug: bool) {
    for profiler in [false, true] {
        let mut container = workflows_enabled(debug);
        if profiler {
            container.register("profiler", Some("stdClass")).unwrap();
        }
        container
            .get_compiler_pass_config()
            .set_before_optimization_passes(vec![Pass::new(RemoveMissingDependenciesPass)]);
        compile(&mut container);

        assert_eq!(
            profiler,
            container.has_definition("data_collector.workflow")
        );
    }
}

#[test]
fn testBuildRegistersTheCompilerPasses() {
    let passes = |debug: bool| -> Vec<String> {
        let mut container = new_container(debug);
        WorkflowBundle::bundle().build(&mut container).unwrap();
        container
            .get_compiler_pass_config()
            .get_before_optimization_passes()
            .iter()
            .map(Pass::class)
            .collect()
    };

    let without_debug = passes(false);
    for pass in [
        AddEventAliasesPass::CLASS,
        WorkflowGuardListenerPass::CLASS,
        WorkflowAttributePass::CLASS,
        WorkflowValidatorPass::CLASS,
    ] {
        assert!(without_debug.iter().any(|class| class == pass), "{pass}");
    }
    let has_debug_pass =
        |passes: &[String]| passes.iter().any(|class| class == WorkflowDebugPass::CLASS);
    assert!(!has_debug_pass(&without_debug));
    assert!(has_debug_pass(&passes(true)));
}

#[test]
fn testWorkflowsExplicitlyEnabled() {
    let container = compiled(files::workflows_explicitly_enabled());

    assert!(container.has_definition("workflow.foo.definition"));
}

#[test]
fn testWorkflowsNamedExplicitlyEnabled() {
    let container = compiled(files::workflows_explicitly_enabled_named_workflows());

    assert!(container.has_definition("workflow.workflows.definition"));
}

/// The `$eventsToDispatch` argument of `state_machine.my_workflow`.
#[track_caller]
fn events_to_dispatch(config: PhpArray) -> Value {
    definition(&compiled(config), "state_machine.my_workflow")
        .argument("index_4")
        .unwrap()
}

#[test]
fn testWorkflowsWithNoDispatchedEvents() {
    assert_eq!(
        Value::Array(PhpArray::new()),
        events_to_dispatch(files::workflow_with_no_events_to_dispatch())
    );
}

#[test]
fn testWorkflowsWithSpecifiedDispatchedEvents() {
    assert_eq!(
        Value::Array(php_array![WorkflowEvents::LEAVE, WorkflowEvents::COMPLETED]),
        events_to_dispatch(files::workflow_with_specified_events_to_dispatch())
    );
}

#[test]
fn testWorkflowsWithDisabledEvents() {
    assert_eq!(
        Value::Array(php_array![format!("!{}", WorkflowEvents::ANNOUNCE)]),
        events_to_dispatch(files::workflow_with_disabled_events())
    );
}

#[test]
fn testWorkflowTransitionsPerformNoDeepMerging() {
    let mut container = not_compiled(files::workflow_base_config());
    container
        .load_from_extension("workflow", Some(files::workflow_override_config()))
        .unwrap();
    compile(&mut container);

    let transitions = transitions(&container, "workflow.test_workflow.definition");
    assert_eq!(1, transitions.len());
    assert_transition(
        &container,
        ".workflow.test_workflow.transition.0",
        "base_transition",
        &[("middle", 1)],
        &[("alternative", 1)],
        &transitions[0],
    );
}
