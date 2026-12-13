//! Port of Symfony\Bundle\FrameworkBundle\Tests\DependencyInjection\FrameworkExtensionTestCase.php:
//! its test methods, each run by `php_framework_extension_test.rs` and
//! `yaml_framework_extension_test.rs` on their loader's fixtures. Names
//! and assertions are PHPUnit's; `assertEquals()` is PHP's `==`
//! (`loose_equals`) and `assertSame()` is `===` (`Value`'s equality).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle Tests/DependencyInjection/FrameworkExtensionTestCase.php

use php_value::compare::loose_equals;
use php_value::{Key, PhpArray, Value, php_array};
use symfony_dependency_injection::argument::ServiceLocatorArgument;
use symfony_dependency_injection::extension::ExtensionInterface;
use symfony_dependency_injection::{ContainerBuilder, Definition, InvalidBehavior, Reference};

/// `InvalidConfigurationException::class`.
const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

use std::sync::Arc;

use symfony_framework_bundle::dependency_injection::FrameworkExtension;

use crate::harness::{Case, FromFile, create_container_from_closure, platform};

/// `assertEquals($expected, $actual)`.
#[track_caller]
pub fn assert_equals(expected: impl Into<Value>, actual: impl Into<Value>) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        loose_equals(&expected, &actual),
        "Failed asserting that {actual:?} matches expected {expected:?}."
    );
}

/// `assertSame($expected, $actual)`.
#[track_caller]
pub fn assert_same(expected: impl Into<Value>, actual: impl Into<Value>) {
    assert_eq!(expected.into(), actual.into());
}

/// `$container->getDefinition($id)`.
#[track_caller]
pub fn definition(container: &ContainerBuilder, id: &str) -> Definition {
    container
        .get_definition(id)
        .unwrap_or_else(|e| panic!("{id}: {}", e.message()))
}

/// `$definition->getArgument($index)`.
#[track_caller]
pub fn argument(
    definition: &Definition,
    index: impl Into<symfony_dependency_injection::definition::Index>,
) -> Value {
    definition.argument(index).expect("argument")
}

/// `$container->getParameter($name)`.
#[track_caller]
pub fn parameter(container: &ContainerBuilder, name: &str) -> Value {
    container.get_parameter(name).expect("parameter")
}

/// `new Reference($id, ContainerInterface::NULL_ON_INVALID_REFERENCE)`.
pub fn null_reference(id: &str) -> Value {
    Value::from(Reference::with_behavior(id, InvalidBehavior::Null))
}

/// `$array[$key]` (null when it is not set).
#[track_caller]
pub fn at(array: &Value, key: impl Into<Key>) -> Value {
    let key = key.into();
    match array {
        Value::Array(a) => a.get(&key).cloned().unwrap_or(Value::Null),
        other => panic!("{other:?} is not an array (reading {key:?})"),
    }
}

/// An int value.
#[track_caller]
pub fn int(value: &Value) -> i64 {
    match value {
        Value::Int(i) => *i,
        other => panic!("{other:?} is not an int"),
    }
}

/// `\count($array)`.
#[track_caller]
pub fn count(array: &Value) -> usize {
    match array {
        Value::Array(a) => a.len(),
        other => panic!("{other:?} is not countable"),
    }
}

/// `array_keys($array)`.
#[track_caller]
pub fn keys(array: &Value) -> Vec<Value> {
    match array {
        Value::Array(a) => a
            .keys()
            .map(|k| match k {
                Key::Int(i) => Value::Int(*i),
                Key::Str(s) => Value::String(s.clone()),
            })
            .collect(),
        other => panic!("{other:?} is not an array"),
    }
}

/// `(string) $reference` of a reference, an alias or a string.
#[track_caller]
pub fn id_of(value: &Value) -> String {
    if let Some(reference) = Reference::from_value(value) {
        return reference.id().to_owned();
    }
    match value {
        Value::String(s) => s.to_string_lossy().into_owned(),
        other => panic!("{other:?} is not a reference"),
    }
}

/// An inline definition (`assertInstanceOf(Definition::class, ...)`).
#[track_caller]
pub fn inline(value: &Value) -> Definition {
    Definition::from_value(value).unwrap_or_else(|| panic!("{value:?} is not a Definition"))
}

/// `assertArrayHasKey($key, $array)`.
#[track_caller]
pub fn assert_has_key(key: impl Into<Key>, array: &Value) {
    let key = key.into();
    match array {
        Value::Array(a) => assert!(
            a.contains_key(&key),
            "Failed asserting that an array has the key {key:?}."
        ),
        other => panic!("{other:?} is not an array"),
    }
}

/// What the test expects an exception to be: its class (or an ancestor)
/// and a part of its message.
#[track_caller]
pub fn assert_throws<T>(
    result: symfony_dependency_injection::Result<T>,
    class: &str,
    message: Option<&str>,
) {
    let Err(e) = result else {
        panic!("Failed asserting that exception of type \"{class}\" is thrown.");
    };
    assert!(
        e.instance_of(class),
        "{} is not a {class}: {}",
        e.class(),
        e.message()
    );
    if let Some(message) = message {
        assert!(
            e.message().contains(message),
            "Failed asserting that exception message '{}' contains '{message}'.",
            e.message()
        );
    }
}

pub fn testFormCsrfProtection(t: &Case) {
    let container = t.create_container_from_file("full");

    let def = definition(&container, "form.type_extension.csrf");

    assert_same(
        true,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
    assert_equals("%form.type_extension.csrf.enabled%", argument(&def, 1_i64));
    assert_equals(
        "_csrf",
        parameter(&container, "form.type_extension.csrf.field_name"),
    );
    assert_equals(
        "%form.type_extension.csrf.field_name%",
        argument(&def, 2_i64),
    );
}

pub fn testFormCsrfProtectionWithCsrfDisabled(t: &Case) {
    assert_throws(
        t.try_create_container_from_file("form_csrf_disabled", FromFile::default()),
        "LogicException",
        Some("To use form CSRF protection, \"framework.csrf_protection\" must be enabled."),
    );
}

pub fn testPropertyAccessWithDefaultValue(t: &Case) {
    let container = t.create_container_from_file("full");

    let def = definition(&container, "property_accessor");
    // PropertyAccessor::MAGIC_SET | PropertyAccessor::MAGIC_GET
    assert_same(2 | 1, argument(&def, 0_i64));
    // PropertyAccessor::THROW_ON_INVALID_PROPERTY_PATH
    assert_same(2, argument(&def, 1_i64));
}

pub fn testPropertyAccessWithOverriddenValues(t: &Case) {
    let container = t.create_container_from_file("property_accessor");
    let def = definition(&container, "property_accessor");
    // PropertyAccessor::MAGIC_GET | PropertyAccessor::MAGIC_CALL
    assert_same(1 | 4, argument(&def, 0_i64));
    // PropertyAccessor::THROW_ON_INVALID_INDEX
    assert_same(1, argument(&def, 1_i64));
}

pub fn testPropertyAccessCache(t: &Case) {
    let container = t.create_container_from_file("property_accessor");

    let cache = definition(&container, "cache.property_access");
    assert_same(
        php_array![
            "Symfony\\Component\\PropertyAccess\\PropertyAccessor",
            "createCache"
        ],
        cache.factory(),
    );
    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\AdapterInterface"),
        cache.class().as_deref()
    );
}

pub fn testPropertyAccessCacheWithDebug(t: &Case) {
    let container =
        t.create_container_from_file_with("property_accessor", php_array!["kernel.debug" => true]);

    let cache = definition(&container, "cache.property_access");
    assert_same(Value::Null, cache.factory());
    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"),
        cache.class().as_deref(),
        "ArrayAdapter should be used in debug mode"
    );
}

pub fn testRequestAndSessionValueResolversRunBeforeEntityValueResolver(t: &Case) {
    let container = t.create_container_from_file("full");

    // DoctrineBundle ships EntityValueResolver at priority 110. Lower priorities trigger an
    // entity-manager bootstrap on every Request/Session controller argument before the
    // dedicated resolver is asked, costing tens of ms per request.
    let entity_value_resolver_priority = 110;

    let request_tag = Value::Array(
        definition(&container, "argument_resolver.request")
            .tag("controller.argument_value_resolver"),
    );
    assert!(int(&at(&at(&request_tag, 0), "priority")) > entity_value_resolver_priority);

    let session_tag = Value::Array(
        definition(&container, "argument_resolver.session")
            .tag("controller.argument_value_resolver"),
    );
    assert!(int(&at(&at(&session_tag, 0), "priority")) > entity_value_resolver_priority);
}

pub fn testCsrfProtectionNeedsSessionToBeEnabled(t: &Case) {
    assert_throws(
        t.try_create_container_from_file("csrf_needs_session", FromFile::default()),
        "LogicException",
        Some("CSRF protection needs sessions to be enabled."),
    );
}

pub fn testCsrfProtectionForFormsEnablesCsrfProtectionAutomatically(t: &Case) {
    let container = t.create_container_from_file("csrf");

    assert!(container.has_definition("security.csrf.token_manager"));
}

pub fn testFormsCsrfIsEnabledByDefault(t: &Case) {
    // class_exists(FullStack::class) is false in the recorded install.
    let container = t.create_container_from_file("form_default_csrf");

    assert!(container.has_definition("security.csrf.token_manager"));
    assert!(container.has_parameter("form.type_extension.csrf.enabled"));
    assert_same(
        true,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
}

pub fn testHttpMethodOverride(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(false, parameter(&container, "kernel.http_method_override"));
}

pub fn testAllowedHttpMethodOverride(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(
        Value::Null,
        parameter(&container, "kernel.allowed_http_method_override"),
    );
}

pub fn testAllowedHttpMethodOverrideWithSpecificMethods(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => true,
                "allowed_http_method_override" => php_array!["PUT", "DELETE"],
                "secret" => "s3cr3t",
            ]),
        )?;
        Ok(())
    });

    assert_same(true, parameter(&container, "kernel.http_method_override"));
    assert_equals(
        php_array!["PUT", "DELETE"],
        parameter(&container, "kernel.allowed_http_method_override"),
    );
}

pub fn testTrustXSendfileTypeHeader(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_same(
        true,
        parameter(&container, "kernel.trust_x_sendfile_type_header"),
    );
}

pub fn testEsi(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("esi"),
        "->registerEsiConfiguration() loads esi.xml"
    );
    assert!(
        container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is registered"
    );
}

pub fn testEsiDisabled(t: &Case) {
    let container = t.create_container_from_file("esi_disabled");

    assert!(
        !container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is not registered"
    );
    assert!(!container.has_definition("esi"));
}

pub fn testFragmentsAndHinclude(t: &Case) {
    let container = t.create_container_from_file("fragments_and_hinclude");
    assert!(container.has("fragment.uri_generator"));
    assert!(
        container
            .has_alias("Symfony\\Component\\HttpKernel\\Fragment\\FragmentUriGeneratorInterface")
    );
    assert!(container.has_parameter("fragment.renderer.hinclude.global_template"));
    assert_equals(
        "global_hinclude_template",
        parameter(&container, "fragment.renderer.hinclude.global_template"),
    );
}

pub fn testSsi(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("ssi"),
        "->registerSsiConfiguration() loads ssi.xml"
    );
    assert!(
        container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is registered"
    );
}

pub fn testSsiDisabled(t: &Case) {
    let container = t.create_container_from_file("ssi_disabled");

    assert!(
        !container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is not registered"
    );
    assert!(!container.has_definition("ssi"));
}

pub fn testEsiAndSsiWithoutFragments(t: &Case) {
    let container = t.create_container_from_file("esi_and_ssi_without_fragments");

    assert!(
        !container.has_definition("fragment.renderer.hinclude"),
        "The HInclude fragment renderer is not registered"
    );
    assert!(
        container.has_definition("fragment.renderer.esi"),
        "The ESI fragment renderer is registered"
    );
    assert!(
        container.has_definition("fragment.renderer.ssi"),
        "The SSI fragment renderer is registered"
    );
}

pub fn testEnabledProfiler(t: &Case) {
    let container = t.create_container_from_file("profiler");

    assert!(
        container.has_definition("profiler"),
        "->registerProfilerConfiguration() loads profiling.xml"
    );
    assert!(
        container.has_definition("data_collector.config"),
        "->registerProfilerConfiguration() loads collectors.xml"
    );
    assert!(container.has_definition(".data_collector.command"));
}

pub fn testDisabledProfiler(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        !container.has_definition("profiler"),
        "->registerProfilerConfiguration() does not load profiling.xml"
    );
    assert!(
        !container.has_definition("data_collector.config"),
        "->registerProfilerConfiguration() does not load collectors.xml"
    );
}

pub fn testProfilerWithoutConsole(t: &Case) {
    // new class extends FrameworkExtension { protected function hasConsole(): bool { return false; } ... }
    let extension = FrameworkExtension::new(platform()).with_has_console(false);

    let mut container = t
        .try_create_container_from_file(
            "profiler",
            FromFile {
                compile: false,
                extension: Some(Arc::new(extension)),
                ..FromFile::default()
            },
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(!container.has_definition(".data_collector.command"));
}

pub fn testProfilerCollectSerializerDataEnabled(t: &Case) {
    let container = t.create_container_from_file("profiler");

    assert!(container.has_definition("profiler"));
    assert!(container.has_definition("serializer.data_collector"));
    assert!(container.has_definition("debug.serializer"));
}

pub fn testWorkflowCannotHaveBothSupportsAndSupportStrategy(t: &Case) {
    assert_throws(
        t.try_create_container_from_file(
            "workflow_with_support_and_support_strategy",
            FromFile::default(),
        ),
        INVALID_CONFIGURATION,
        Some("\"supports\" and \"support_strategy\" cannot be used together."),
    );
}

pub fn testWorkflowShouldHaveOneOfSupportsAndSupportStrategy(t: &Case) {
    assert_throws(
        t.try_create_container_from_file(
            "workflow_without_support_and_support_strategy",
            FromFile::default(),
        ),
        INVALID_CONFIGURATION,
        Some("\"supports\" or \"support_strategy\" should be configured."),
    );
}

pub fn testWorkflowWithSimplisticPlaceFollowedByComplexPlace(t: &Case) {
    let container = t.create_container_from_file(
        "workflow_with_simplistic_place_follow_by_complex_place_config",
    );

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is parsed and registered as a service"
    );
}

pub fn testWorkflowWithComplexPlaceFollowedBySimplisticPlace(t: &Case) {
    let container = t.create_container_from_file(
        "workflow_with_complex_place_follow_by_simplistic_place_config",
    );

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is parsed and registered as a service"
    );
}

/// `['place' => $place, 'weight' => $weight]` of an expected arc.
type Arc_ = (&'static str, i64);

/// `assertTransitionReference()`.
#[track_caller]
fn assert_transition_reference(
    container: &ContainerBuilder,
    expected_service_id: &str,
    expected_name: &str,
    expected_froms: &[Arc_],
    expected_tos: &[Arc_],
    transition: &Value,
) {
    assert_eq!(expected_service_id, id_of(transition));

    let args = definition(container, &id_of(transition)).arguments();
    assert_transition(
        expected_name,
        expected_froms,
        expected_tos,
        &Value::Array(args),
    );
}

/// `assertTransition()`.
#[track_caller]
fn assert_transition(
    expected_name: &str,
    expected_froms: &[Arc_],
    expected_tos: &[Arc_],
    args: &Value,
) {
    const ARC: &str = "Symfony\\Component\\Workflow\\Arc";
    assert_eq!(3, count(args));
    assert_same(expected_name, at(args, 0));

    for (index, expected) in [(1, expected_froms), (2, expected_tos)] {
        let arcs = at(args, index);
        assert_eq!(expected.len(), count(&arcs));
        for (i, (place, weight)) in expected.iter().enumerate() {
            let arc = inline(&at(&arcs, i as i64));
            assert_eq!(Some(ARC), arc.class().as_deref());
            let arc_args: Vec<Value> = arc.arguments().values().cloned().collect();
            assert_same(*place, arc_args[0].clone());
            assert_same(*weight, arc_args[1].clone());
        }
    }
}

pub fn testWorkflowMultipleTransitionsWithSameName(t: &Case) {
    let container =
        t.create_container_from_file("workflow_with_multiple_transitions_with_same_name");

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is registered as a service"
    );
    assert!(
        container.has_definition("workflow.article.definition"),
        "Workflow definition is registered as a service"
    );

    let workflow_definition = definition(&container, "workflow.article.definition");

    let transitions = argument(&workflow_definition, 1_i64);

    assert_eq!(5, count(&transitions));

    assert_transition_reference(
        &container,
        ".workflow.article.transition.0",
        "request_review",
        &[("draft", 1)],
        &[("wait_for_journalist", 1), ("wait_for_spellchecker", 1)],
        &at(&transitions, 0),
    );

    assert_transition_reference(
        &container,
        ".workflow.article.transition.1",
        "journalist_approval",
        &[("wait_for_journalist", 1)],
        &[("approved_by_journalist", 1)],
        &at(&transitions, 1),
    );

    assert_transition_reference(
        &container,
        ".workflow.article.transition.2",
        "spellchecker_approval",
        &[("wait_for_spellchecker", 1)],
        &[("approved_by_spellchecker", 1)],
        &at(&transitions, 2),
    );

    assert_transition_reference(
        &container,
        ".workflow.article.transition.3",
        "publish",
        &[
            ("approved_by_journalist", 1),
            ("approved_by_spellchecker", 1),
        ],
        &[("published", 1)],
        &at(&transitions, 3),
    );

    assert_transition_reference(
        &container,
        ".workflow.article.transition.4",
        "publish",
        &[("draft", 1)],
        &[("published", 2)],
        &at(&transitions, 4),
    );
}

pub fn testWorkflowEnumPlaces(t: &Case) {
    let container = t.create_container_from_file("workflow_enum_places");

    let workflow_definition = definition(&container, "state_machine.enum.definition");
    assert_same(
        php_array!["a", "b", "c"],
        argument(&workflow_definition, 0_i64),
    );
    assert_transition_reference(
        &container,
        ".state_machine.enum.transition.0",
        "one",
        &[("a", 1)],
        &[("b", 1)],
        &at(&argument(&workflow_definition, 1_i64), 0),
    );

    assert_transition_reference(
        &container,
        ".state_machine.enum.transition.1",
        "two",
        &[("b", 1)],
        &[("c", 1)],
        &at(&argument(&workflow_definition, 1_i64), 1),
    );
}

pub fn testWorkflowGlobPlaces(t: &Case) {
    let container = t.create_container_from_file("workflow_glob_places");

    let workflow_definition = definition(&container, "state_machine.enum.definition");
    assert_same(
        php_array!["a", "b", "c"],
        argument(&workflow_definition, 0_i64),
    );
}

pub fn testWorkflowGuardExpressions(t: &Case) {
    let container = t.create_container_from_file("workflow_with_guard_expression");

    assert!(
        container.has_definition(".workflow.article.listener.guard"),
        "Workflow guard listener is registered as a service"
    );
    assert!(
        container.has_parameter("workflow.has_guard_listeners"),
        "Workflow guard listeners parameter exists"
    );
    assert!(
        Value::Bool(true) == parameter(&container, "workflow.has_guard_listeners"),
        "Workflow guard listeners parameter is enabled"
    );
    let guard_definition = definition(&container, ".workflow.article.listener.guard");
    assert_same(
        php_array![php_array![
            "event" => "workflow.article.guard.publish",
            "method" => "onTransition",
        ]],
        guard_definition.tag("kernel.event_listener"),
    );
    let guards_configuration = argument(&guard_definition, 0_i64);
    assert!(
        1 == count(&guards_configuration),
        "Workflow guard configuration contains one element per transition name"
    );
    let transition_guard_expressions = at(&guards_configuration, "workflow.article.guard.publish");
    let first = inline(&at(&transition_guard_expressions, 0));
    assert_eq!(
        ".workflow.article.transition.3",
        id_of(&argument(&first, 0_i64))
    );
    assert_same("!!true", argument(&first, 1_i64));
    let second = inline(&at(&transition_guard_expressions, 1));
    assert_eq!(
        ".workflow.article.transition.4",
        id_of(&argument(&second, 0_i64))
    );
    assert_same("!!false", argument(&second, 1_i64));
}

pub fn testWorkflowServicesCanBeEnabled(t: &Case) {
    let container = t.create_container_from_file("workflows_enabled");

    assert!(container.has_definition("workflow.registry"));
    assert!(container.has_definition("console.command.workflow_dump"));
}

pub fn testWorkflowsExplicitlyEnabled(t: &Case) {
    let container = t.create_container_from_file("workflows_explicitly_enabled");

    assert!(container.has_definition("workflow.foo.definition"));
}

pub fn testWorkflowsNamedExplicitlyEnabled(t: &Case) {
    let container = t.create_container_from_file("workflows_explicitly_enabled_named_workflows");

    assert!(container.has_definition("workflow.workflows.definition"));
}

pub fn testWorkflowsWithNoDispatchedEvents(t: &Case) {
    let container = t.create_container_from_file("workflow_with_no_events_to_dispatch");

    let events_to_dispatch = argument(
        &definition(&container, "state_machine.my_workflow"),
        "index_4",
    );

    assert_same(php_array![], events_to_dispatch);
}

pub fn testWorkflowsWithSpecifiedDispatchedEvents(t: &Case) {
    let container = t.create_container_from_file("workflow_with_specified_events_to_dispatch");

    let events_to_dispatch = argument(
        &definition(&container, "state_machine.my_workflow"),
        "index_4",
    );

    // [WorkflowEvents::LEAVE, WorkflowEvents::COMPLETED]
    assert_same(
        php_array!["workflow.leave", "workflow.completed"],
        events_to_dispatch,
    );
}

pub fn testWorkflowTransitionsPerformNoDeepMerging(t: &Case) {
    let mut container = t.create_container(&php_array![
        "kernel.charset" => "UTF-8",
        "kernel.secret" => "secret",
        "kernel.runtime_environment" => "test",
    ]);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));

    let container = t.load_from_file(container, "workflow_base_config").unwrap();

    let mut container = t
        .load_from_file(container, "workflow_override_config")
        .unwrap();

    container.compile(false).unwrap();

    let mut transitions = Vec::new();

    let workflow = inline(&argument(&definition(&container, "test_workflow"), 0_i64));
    let Value::Array(list) = argument(&workflow, 1_i64) else {
        panic!("transitions");
    };
    for transition_definition in list.values() {
        transitions.push(Value::Array(inline(transition_definition).arguments()));
    }

    assert_eq!(1, transitions.len());
    assert_transition(
        "base_transition",
        &[("middle", 1)],
        &[("alternative", 1)],
        &transitions[0],
    );
}

pub fn testEnabledPhpErrorsConfig(t: &Case) {
    let container = t.create_container_from_file("php_errors_enabled");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    assert_same(Value::Null, argument(&definition, 1_i64));
    assert_same(-1, parameter(&container, "debug.error_handler.throw_at"));
}

pub fn testDisabledPhpErrorsConfig(t: &Case) {
    let container = t.create_container_from_file("php_errors_disabled");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_same(Value::Null, argument(&definition, 0_i64));
    assert_same(Value::Null, argument(&definition, 1_i64));
    assert_same(0, parameter(&container, "debug.error_handler.throw_at"));
}

pub fn testPhpErrorsWithLogLevel(t: &Case) {
    let container = t.create_container_from_file("php_errors_log_level");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    assert_same(8, argument(&definition, 1_i64));
}

pub fn testPhpErrorsWithLogLevels(t: &Case) {
    let container = t.create_container_from_file("php_errors_log_levels");

    let definition = definition(&container, "debug.error_handler_configurator");
    assert_equals(null_reference("logger"), argument(&definition, 0_i64));
    // [\E_NOTICE => LogLevel::ERROR, \E_WARNING => LogLevel::ERROR]
    assert_same(
        php_array![8 => "error", 2 => "error"],
        argument(&definition, 1_i64),
    );
}

/// `assertEqualsCanonicalizing()` of two arrays: their values sorted,
/// then `==`.
#[track_caller]
fn assert_equals_canonicalizing(expected: Value, actual: Value) {
    fn sorted(value: Value) -> Vec<String> {
        let Value::Array(a) = value else {
            panic!("{value:?} is not an array");
        };
        let mut values: Vec<String> = a.values().map(|v| format!("{v:?}")).collect();
        values.sort();
        values
    }
    assert_eq!(sorted(expected), sorted(actual));
}

pub fn testExceptionsConfig(t: &Case) {
    const NS: &str = "Symfony\\Component\\HttpKernel\\Exception\\";
    let container = t.create_container_from_file("exceptions");

    let configuration = argument(&definition(&container, "exception_listener"), 3_i64);

    assert_same(
        Value::Array(PhpArray::list(
            [
                "BadRequestHttpException",
                "NotFoundHttpException",
                "ConflictHttpException",
                "ServiceUnavailableHttpException",
            ]
            .map(|c| Value::from(format!("{NS}{c}"))),
        )),
        Value::Array(PhpArray::list(keys(&configuration))),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => 422]
            .into(),
        at(
            &configuration,
            format!("{NS}BadRequestHttpException").as_str(),
        ),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => Value::Null].into(),
        at(&configuration, format!("{NS}NotFoundHttpException").as_str()),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => "info", "status_code" => Value::Null].into(),
        at(&configuration, format!("{NS}ConflictHttpException").as_str()),
    );

    assert_equals_canonicalizing(
        php_array!["log_channel" => Value::Null, "log_level" => Value::Null, "status_code" => 500]
            .into(),
        at(
            &configuration,
            format!("{NS}ServiceUnavailableHttpException").as_str(),
        ),
    );
}

pub fn testRouter(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has("router"),
        "->registerRouterConfiguration() loads routing.xml"
    );
    let arguments = Value::Array(container.find_definition("router").unwrap().arguments());
    let project_dir = parameter(&container, "kernel.project_dir")
        .to_php_string()
        .unwrap();
    assert_equals(
        format!("{}/config/routing.xml", project_dir.to_string_lossy()),
        parameter(&container, "router.resource"),
    );
    assert_equals("%router.resource%", at(&arguments, 1));
    assert_equals("xml", at(&at(&arguments, 2), "resource_type"));

    assert_same(
        php_array!["_locale" => "fr|en"],
        argument(&definition(&container, "routing.loader"), 2_i64),
    );
}

pub fn testRouterRequestContextInlinesHostAndScheme(t: &Case) {
    let container = t.create_container_from_file("full");

    // The host and scheme are inlined as plain values instead of being read through
    // ParameterBag::all() at runtime, which would eagerly resolve every env var and
    // fail during cache warmup when one of them is missing.
    let request_context = definition(&container, "router.request_context");
    assert_same("localhost", argument(&request_context, 1_i64));
    assert_same("http", argument(&request_context, 2_i64));
}

pub fn testRouterRequestContextUsesHostAndSchemeParameters(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.set_parameter("router.request_context.host", "example.com")?;
        container.set_parameter("router.request_context.scheme", "https")?;
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "router" => php_array!["resource" => "%kernel.project_dir%/config/routing.xml"],
            ]),
        )?;
        Ok(())
    });

    let request_context = definition(&container, "router.request_context");
    assert_same("example.com", argument(&request_context, 1_i64));
    assert_same("https", argument(&request_context, 2_i64));
}

pub fn testRouterEnabledLocalesWithEnvPlaceholders(t: &Case) {
    let container = t.create_container_from_file("router_enabled_locales_env");
    let requirements = argument(&definition(&container, "routing.loader"), 2_i64);

    assert!(matches!(requirements, Value::Array(_)));
    assert_has_key("_locale", &requirements);

    let requirement_definition = inline(&at(&requirements, "_locale"));
    assert_same("implode", requirement_definition.factory());

    assert_same("|", argument(&requirement_definition, 0_i64));

    let array_map = inline(&argument(&requirement_definition, 1_i64));
    assert_same("array_map", array_map.factory());
    assert_same("preg_quote", argument(&array_map, 0_i64));
}

pub fn testRouterRequiresResourceOption(t: &Case) {
    let mut container = t.create_container(&php_array![]);
    let loader = FrameworkExtension::new(platform());

    assert_throws(
        loader.load(&[php_array!["router" => true]], &mut container),
        INVALID_CONFIGURATION,
        None,
    );
}

pub fn testSession(t: &Case) {
    let container = t.create_container_from_file("full");

    assert_equals("fr", parameter(&container, "kernel.default_locale"));
    assert_eq!(
        "session.storage.factory.native",
        container.get_alias("session.storage.factory").unwrap().id()
    );
    assert_eq!(
        "session.handler.native_file",
        container.get_alias("session.handler").unwrap().id()
    );

    let options = parameter(&container, "session.storage.options");
    assert_equals("_SYMFONY", at(&options, "name"));
    assert_equals(86400, at(&options, "cookie_lifetime"));
    assert_equals("/", at(&options, "cookie_path"));
    assert_equals("example.com", at(&options, "cookie_domain"));
    assert_same(true, at(&options, "cookie_secure"));
    assert_same(false, at(&options, "cookie_httponly"));
    assert_same(true, at(&options, "use_cookies"));
    assert_equals(108, at(&options, "gc_divisor"));
    assert_equals(1, at(&options, "gc_probability"));
    assert_equals(90000, at(&options, "gc_maxlifetime"));

    assert_equals(
        "/path/to/sessions",
        parameter(&container, "session.save_path"),
    );
}

pub fn testNullSessionHandler(t: &Case) {
    let container = t.create_container_from_file("session");

    assert_same(Value::Null, parameter(&container, "session.save_path"));
    assert_eq!(
        "session.handler.native",
        container.get_alias("session.handler").unwrap().id()
    );

    let expected = php_array![
        "session_factory",
        "logger",
        "session_collector",
        "request_stack"
    ];
    let locator = ServiceLocatorArgument::from_value(&argument(
        &definition(&container, "session_listener"),
        0_i64,
    ))
    .expect("a ServiceLocatorArgument");
    assert_equals(
        expected,
        Value::Array(PhpArray::list(keys(&Value::Array(locator.values())))),
    );
    assert_same(
        false,
        argument(
            &definition(&container, "session.storage.factory.native"),
            3_i64,
        ),
    );
}

pub fn testRequest(t: &Case) {
    let container = t.create_container_from_file("full");

    assert!(
        container.has_definition("request.add_request_formats_listener"),
        "->registerRequestConfiguration() loads request.xml"
    );
    let listener_def = definition(&container, "request.add_request_formats_listener");
    assert_equals(
        php_array![
            "csv" => php_array!["text/csv", "text/plain"],
            "pdf" => php_array!["application/pdf"],
        ],
        argument(&listener_def, 0_i64),
    );
}

pub fn testEmptyRequestFormats(t: &Case) {
    let container = t.create_container_from_file("request");

    assert!(
        !container.has_definition("request.add_request_formats_listener"),
        "->registerRequestConfiguration() does not load request.xml when no request formats are defined"
    );
}
