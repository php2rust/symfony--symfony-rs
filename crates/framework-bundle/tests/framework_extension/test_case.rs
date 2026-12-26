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
pub const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException";

use std::sync::Arc;

use symfony_config::resource::{DirectoryResource, FileResource};
use symfony_dependency_injection::argument::{IteratorArgument, ServiceClosureArgument};
use symfony_dependency_injection::compiler::{
    AddBehaviorDescribingTagsPass, Pass, PassType, ResolveBindingsPass,
    ResolveChildDefinitionsPass, ResolveTaggedIteratorArgumentPass,
};
use symfony_dependency_injection::container_builder::EnvFormat;
use symfony_framework_bundle::dependency_injection::FrameworkExtension;
use symfony_http_client::contracts::{HttpClientInterface, ResponseInterface};
use symfony_http_client::dependency_injection::services::{
    HttpClientObject, MOCK_RESPONSE, ResponseObject, SharedClient,
};
use symfony_http_client::response::mock_response::MockResponse;
use symfony_http_kernel::dependency_injection::LoggerPass;
use symfony_mime::header::{HeaderArg, Headers};

use crate::harness::{
    Case, FromFile, class_exists, class_file, class_metadata, create_container,
    create_container_from_closure, dir, platform, try_create_container_from_closure,
};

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
        let actual = at(args, index);
        assert_eq!(expected.len(), count(&actual));
        for (i, (place, weight)) in expected.iter().enumerate() {
            let arc = inline(&at(&actual, i64::try_from(i).unwrap()));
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
    let mut container = create_container(&php_array![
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

pub fn testRouterRequiresResourceOption(_t: &Case) {
    let mut container = create_container(&php_array![]);
    let loader = FrameworkExtension::new(platform());

    assert_throws(
        loader.load(&[php_array!["router" => true].into()], &mut container),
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

pub fn testAssets(t: &Case) {
    let container = t.create_container_from_file("assets");
    let packages = definition(&container, "assets.packages");

    // default package
    let default_package = definition(&container, &id_of(&argument(&packages, 0_i64)));
    assert_url_package(
        &container,
        &default_package,
        php_array!["http://cdn.example.com"],
        Some("SomeVersionScheme"),
        "%%s?version=%%s",
    );

    // packages
    let mut container = container;
    let package_tags = container
        .find_tagged_service_ids("assets.package", false)
        .unwrap();
    assert_eq!(10, package_tags.len());

    let mut packages = std::collections::HashMap::new();
    for (service_id, tag_attributes) in package_tags.iter() {
        let package = at(&at(&Value::Array(tag_attributes.clone()), 0), "package");
        packages.insert(id_of(&package), service_id.to_string());
    }
    let package = |name: &str| definition(&container, &packages[name]);

    assert_path_package(
        &container,
        &package("images_path"),
        "/foo",
        Some("SomeVersionScheme"),
        "%%s?version=%%s",
    );
    assert_url_package(
        &container,
        &package("images"),
        php_array!["http://images1.example.com", "http://images2.example.com"],
        Some("1.0.0"),
        "%%s?version=%%s",
    );
    assert_path_package(&container, &package("foo"), "", Some("1.0.0"), "%%s-%%s");
    assert_url_package(
        &container,
        &package("bar"),
        php_array!["https://bar2.example.com"],
        Some("SomeVersionScheme"),
        "%%s?version=%%s",
    );

    assert_equals(
        "assets.custom_version_strategy",
        id_of(&argument(&package("bar_version_strategy"), 1_i64)),
    );

    let version_strategy =
        |name: &str| definition(&container, &id_of(&argument(&package(name), 1_i64)));

    let strategy = version_strategy("json_manifest_strategy");
    assert_equals(
        "assets.json_manifest_version_strategy",
        strategy.parent().unwrap_or_default(),
    );
    assert_equals("/path/to/manifest.json", argument(&strategy, 0_i64));
    assert_same(false, argument(&strategy, 2_i64));

    let strategy = version_strategy("remote_manifest");
    assert_same(
        "assets.json_manifest_version_strategy",
        strategy.parent().unwrap_or_default(),
    );
    assert_same(
        "https://cdn.example.com/manifest.json",
        argument(&strategy, 0_i64),
    );

    let strategy = version_strategy("var_manifest");
    assert_same(
        "assets.json_manifest_version_strategy",
        strategy.parent().unwrap_or_default(),
    );
    assert_same(
        "https://cdn.example.com/manifest.json",
        argument(&strategy, 0_i64),
    );
    assert_same(false, argument(&strategy, 2_i64));

    let strategy = version_strategy("env_manifest");
    assert_same(
        "assets.json_manifest_version_strategy",
        strategy.parent().unwrap_or_default(),
    );
    // assertStringMatchesFormat('env_%s', ...)
    let manifest = id_of(&argument(&strategy, 0_i64));
    assert!(
        manifest.starts_with("env_") && manifest.len() > 4,
        "{manifest}"
    );
    assert_same(false, argument(&strategy, 2_i64));

    let strategy = version_strategy("strict_manifest_strategy");
    assert_equals(
        "assets.json_manifest_version_strategy",
        strategy.parent().unwrap_or_default(),
    );
    assert_equals("/path/to/manifest.json", argument(&strategy, 0_i64));
    assert_same(true, argument(&strategy, 2_i64));
}

pub fn testAssetsDefaultVersionStrategyAsService(t: &Case) {
    let container = t.create_container_from_file("assets_version_strategy_as_service");
    let packages = definition(&container, "assets.packages");

    // default package
    let default_package = definition(&container, &id_of(&argument(&packages, 0_i64)));
    assert_equals(
        "assets.custom_version_strategy",
        id_of(&argument(&default_package, 1_i64)),
    );
}

pub fn testWebLink(t: &Case) {
    let container = t.create_container_from_file("web_link");
    assert!(container.has_definition("web_link.add_link_header_listener"));
}

pub fn testControllerExpressionLanguageIsLazy(t: &Case) {
    let container = t.create_container_from_file("default_config");

    assert!(definition(&container, "controller.expression_language").is_lazy());
}

pub fn testCacheAttributeListenerUsesACachedExpressionLanguage(t: &Case) {
    let container = t.create_container_from_file("default_config");

    assert_equals(
        null_reference("controller.expression_language"),
        argument(
            &definition(&container, "controller.cache_attribute_listener"),
            0_i64,
        ),
    );
    assert_equals(
        null_reference("cache.controller_expression_language"),
        argument(
            &definition(&container, "controller.expression_language"),
            0_i64,
        ),
    );
    assert!(definition(&container, "controller.expression_language").is_lazy());
}

pub fn testMessengerServicesRemovedWhenDisabled(t: &Case) {
    let container = t.create_container_from_file("messenger_disabled");
    let messenger_definitions: Vec<String> = container
        .get_definitions()
        .iter()
        .map(|(name, _)| name.to_string())
        .filter(|name| name.starts_with("messenger."))
        .collect();

    assert_eq!(Vec::<String>::new(), messenger_definitions);
    for id in [
        "console.command.messenger_consume_messages",
        "console.command.messenger_debug",
        "console.command.messenger_stop_workers",
        "console.command.messenger_setup_transports",
        "console.command.messenger_failed_messages_retry",
        "console.command.messenger_failed_messages_show",
        "console.command.messenger_failed_messages_remove",
        "cache.messenger.restart_workers_signal",
    ] {
        assert!(!container.has_definition(id), "{id}");
    }
}

pub fn testMessenger(t: &Case) {
    let mut container = t
        .try_create_container_from_file(
            "messenger",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(ResolveTaggedIteratorArgumentPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let mut expected_factories = vec![Value::from(Reference::new(
        "scheduler.messenger_transport_factory",
    ))];
    if class_exists("Symfony\\Component\\Messenger\\Bridge\\Amqp\\Transport\\AmqpTransportFactory")
    {
        expected_factories.push("messenger.transport.amqp.factory".into());
    }
    if class_exists(
        "Symfony\\Component\\Messenger\\Bridge\\Redis\\Transport\\RedisTransportFactory",
    ) {
        expected_factories.push("messenger.transport.redis.factory".into());
    }
    expected_factories.push("messenger.transport.sync.factory".into());
    expected_factories.push("messenger.transport.in_memory.factory".into());
    if class_exists(
        "Symfony\\Component\\Messenger\\Bridge\\AmazonSqs\\Transport\\AmazonSqsTransportFactory",
    ) {
        expected_factories.push("messenger.transport.sqs.factory".into());
    }
    if class_exists(
        "Symfony\\Component\\Messenger\\Bridge\\Beanstalkd\\Transport\\BeanstalkdTransportFactory",
    ) {
        expected_factories.push("messenger.transport.beanstalkd.factory".into());
    }

    assert!(container.has_definition("messenger.receiver_locator"));
    assert!(container.has_definition("console.command.messenger_consume_messages"));
    assert!(container.has_alias("messenger.default_bus"));
    assert!(
        container
            .get_alias("messenger.default_bus")
            .unwrap()
            .is_public()
    );
    assert!(container.has_definition("messenger.transport_factory"));
    let transport_factory = definition(&container, "messenger.transport_factory");
    assert_eq!(
        Some("Symfony\\Component\\Messenger\\Transport\\TransportFactory".to_owned()),
        transport_factory.class()
    );
    let factories = IteratorArgument::from_value(&argument(&transport_factory, 0_i64))
        .filter(IteratorArgument::is_tagged)
        .expect("TaggedIteratorArgument");
    assert_equals(PhpArray::list(expected_factories), factories.values());
    assert!(container.has_definition("messenger.listener.reset_services"));
    assert_same(
        "messenger.listener.reset_services",
        id_of(&argument(
            &definition(&container, "console.command.messenger_consume_messages"),
            5_i64,
        )),
    );
}

pub fn testMessengerWithoutConsole(t: &Case) {
    // createPartialMock(FrameworkExtension::class, ['hasConsole', 'getAlias'])
    let extension = FrameworkExtension::new(platform()).with_has_console(false);

    let mut container = t
        .try_create_container_from_file(
            "messenger",
            FromFile {
                compile: false,
                extension: Some(Arc::new(extension)),
                ..FromFile::default()
            },
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(!container.has_definition("console.command.messenger_consume_messages"));
    assert!(container.has_alias("messenger.default_bus"));
    assert!(
        container
            .get_alias("messenger.default_bus")
            .unwrap()
            .is_public()
    );
    assert!(container.has_definition("messenger.transport_factory"));
    assert!(!container.has_definition("messenger.listener.reset_services"));
}

/// `$container->getDefinition($id)->getTag($name)[0]`.
#[track_caller]
fn first_tag(container: &ContainerBuilder, id: &str, name: &str) -> Value {
    at(&Value::Array(definition(container, id).tag(name)), 0)
}

/// The failure transports by transport name: the first value of each
/// `ServiceClosureArgument` in the locator the failure listener gets.
#[track_caller]
fn failure_transports(container: &ContainerBuilder) -> PhpArray {
    let locator = argument(
        &definition(
            container,
            "messenger.failure.send_failed_message_to_failure_transport_listener",
        ),
        0_i64,
    );
    let Value::Array(transports) = argument(&definition(container, &id_of(&locator)), 0_i64) else {
        panic!("the failure transports are not an array");
    };
    transports
        .iter()
        .map(|(key, closure)| {
            let closure =
                ServiceClosureArgument::from_value(closure).expect("ServiceClosureArgument");
            let first = closure.values().iter().next().map(|(_, v)| v.clone());
            (key.clone(), first.unwrap_or(Value::Null))
        })
        .collect()
}

/// `new Reference($id)`.
fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

pub fn testMessengerMultipleFailureTransports(t: &Case) {
    let container = t.create_container_from_file("messenger_multiple_failure_transports");

    assert_equals(
        php_array!["alias" => "failure_transport_1", "is_failure_transport" => true],
        first_tag(
            &container,
            "messenger.transport.failure_transport_1",
            "messenger.receiver",
        ),
    );
    assert_equals(
        php_array!["alias" => "failure_transport_3", "is_failure_transport" => true],
        first_tag(
            &container,
            "messenger.transport.failure_transport_3",
            "messenger.receiver",
        ),
    );

    // transport 2 exists but does not appear in the mapping
    assert!(!container.has_definition("messenger.transport.failure_transport_2"));

    assert_equals(
        php_array![
            "transport_1" => reference("messenger.transport.failure_transport_1"),
            "transport_3" => reference("messenger.transport.failure_transport_3"),
        ],
        failure_transports(&container),
    );
}

pub fn testMessengerMultipleFailureTransportsWithGlobalFailureTransport(t: &Case) {
    let container = t.create_container_from_file("messenger_multiple_failure_transports_global");

    assert_equals(
        "messenger.transport.failure_transport_global",
        container
            .get_alias("messenger.failure_transports.default")
            .unwrap()
            .id(),
    );
    assert_equals(
        php_array!["alias" => "failure_transport_1", "is_failure_transport" => true],
        first_tag(
            &container,
            "messenger.transport.failure_transport_1",
            "messenger.receiver",
        ),
    );
    assert_equals(
        php_array!["alias" => "failure_transport_3", "is_failure_transport" => true],
        first_tag(
            &container,
            "messenger.transport.failure_transport_3",
            "messenger.receiver",
        ),
    );

    let global = reference("messenger.transport.failure_transport_global");
    assert_equals(
        php_array![
            "failure_transport_1" => global.clone(),
            "failure_transport_3" => global.clone(),
            "failure_transport_global" => global.clone(),
            "transport_1" => reference("messenger.transport.failure_transport_1"),
            "transport_2" => global,
            "transport_3" => reference("messenger.transport.failure_transport_3"),
        ],
        failure_transports(&container),
    );
}

pub fn testMessengerTransports(t: &Case) {
    let container = t.create_container_from_file("messenger_transports");
    assert!(container.has_definition("messenger.transport.default"));
    let default = definition(&container, "messenger.transport.default");
    assert!(default.has_tag("messenger.receiver"));
    assert_equals(
        php_array![php_array!["alias" => "default", "is_failure_transport" => false]],
        default.tag("messenger.receiver"),
    );
    let transport_arguments = Value::Array(default.arguments());
    assert_equals(
        reference("messenger.default_serializer"),
        at(&transport_arguments, 2),
    );

    let create_transport = php_array![reference("messenger.transport_factory"), "createTransport"];

    assert!(container.has_definition("messenger.transport.customised"));
    let customised = definition(&container, "messenger.transport.customised");
    let transport_arguments = Value::Array(customised.arguments());
    assert_equals(create_transport.clone(), customised.factory());
    assert_eq!(3, count(&transport_arguments));
    assert_same(
        "amqp://localhost/%2f/messages?exchange_name=exchange_name",
        at(&transport_arguments, 0),
    );
    assert_equals(
        php_array![
            "queue" => php_array!["name" => "Queue"],
            "transport_name" => "customised",
        ],
        at(&transport_arguments, 1),
    );
    assert_equals(
        reference("messenger.transport.native_php_serializer"),
        at(&transport_arguments, 2),
    );

    assert!(container.has_definition("messenger.transport.amqp.factory"));

    for (id, dsn) in [
        (
            "messenger.transport.redis",
            "redis://127.0.0.1:6379/messages",
        ),
        (
            "messenger.transport.beanstalkd",
            "beanstalkd://127.0.0.1:11300",
        ),
        ("messenger.transport.schedule", "schedule://default"),
    ] {
        assert!(container.has_definition(id), "{id}");
        let transport = definition(&container, id);
        let transport_arguments = Value::Array(transport.arguments());
        assert_equals(create_transport.clone(), transport.factory());
        assert_eq!(3, count(&transport_arguments));
        assert_same(dsn, at(&transport_arguments, 0));
        if id != "messenger.transport.schedule" {
            assert!(container.has_definition(&format!("{id}.factory")));
        }
    }

    let strategy = definition(
        &container,
        "messenger.retry.multiplier_retry_strategy.customised",
    );
    assert_same(10, argument(&strategy, 0_i64));
    assert_same(7, argument(&strategy, 1_i64));
    assert_same(3, argument(&strategy, 2_i64));
    assert_same(100, argument(&strategy, 3_i64));

    let failed = reference("messenger.transport.failed");
    assert_equals(
        php_array![
            "beanstalkd" => failed.clone(),
            "customised" => failed.clone(),
            "default" => failed.clone(),
            "failed" => failed.clone(),
            "redis" => failed.clone(),
            "schedule" => failed,
        ],
        failure_transports(&container),
    );

    assert_equals(
        php_array!["customised" => reference("limiter.customised_worker")],
        argument(
            &definition(&container, "messenger.rate_limiter_locator"),
            0_i64,
        ),
    );
}

/// `DummyMessage::class`.
const DUMMY_MESSAGE: &str =
    "Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\DummyMessage";

/// The routing checks `testMessengerRouting` and its legacy twin share.
#[track_caller]
fn assert_messenger_routing(container: &ContainerBuilder) {
    let sender_locator_definition = definition(container, "messenger.senders_locator");

    let senders_mapping = argument(&sender_locator_definition, 0_i64);
    assert_equals(
        php_array!["amqp", "messenger.transport.audit"],
        at(&senders_mapping, DUMMY_MESSAGE),
    );
    let senders_locator = definition(
        container,
        &id_of(&argument(&sender_locator_definition, 1_i64)),
    );
    let senders = argument(&senders_locator, 0_i64);
    assert_same(
        PhpArray::list(keys(&senders)),
        php_array![
            "amqp",
            "audit",
            "messenger.transport.amqp",
            "messenger.transport.audit"
        ],
    );
    let first_value = |name: &str| {
        let closure = ServiceClosureArgument::from_value(&at(&senders, name))
            .expect("ServiceClosureArgument");
        at(&Value::Array(closure.values()), 0)
    };
    assert_equals(reference("messenger.transport.amqp"), first_value("amqp"));
    assert_equals(
        reference("messenger.transport.audit"),
        first_value("messenger.transport.audit"),
    );
}

pub fn testLegacyMessengerRouting(t: &Case) {
    let (container, deprecations) = symfony_deprecation_contracts::collect(|| {
        t.create_container_from_file("messenger_routing_legacy_senders")
    });
    let expected: &[u8] = b"Since symfony/framework-bundle 8.1: Using the \"senders\" nesting level for messenger routing configuration is deprecated and will be removed in version 9.0. Use a flat list of senders instead.";
    assert!(
        deprecations.iter().any(|d| d.message == expected),
        "Expected deprecation with message was not triggered: {deprecations:?}"
    );

    assert_messenger_routing(&container);
}

pub fn testMessengerRouting(t: &Case) {
    let container = t.create_container_from_file("messenger_routing");
    assert_messenger_routing(&container);
}

pub fn testMessengerRoutingSingle(t: &Case) {
    let container = t.create_container_from_file("messenger_routing_single");
    let sender_locator_definition = definition(&container, "messenger.senders_locator");

    let senders_mapping = argument(&sender_locator_definition, 0_i64);
    assert_equals(php_array!["amqp"], at(&senders_mapping, DUMMY_MESSAGE));
}

pub fn testMessengerTransportConfiguration(t: &Case) {
    let container = t.create_container_from_file("messenger_transport");

    assert_same(
        "messenger.transport.symfony_serializer",
        container
            .get_alias("messenger.default_serializer")
            .unwrap()
            .id(),
    );

    let serializer_transport_definition =
        definition(&container, "messenger.transport.symfony_serializer");
    assert_same("csv", argument(&serializer_transport_definition, 1_i64));
    assert_same(
        php_array!["enable_max_depth" => true],
        argument(&serializer_transport_definition, 2_i64),
    );
}

/// The default middleware of a bus with `default_middleware` enabled,
/// with `extra` before `send_message`.
fn default_middleware(bus: &str, extra: Vec<Value>) -> Value {
    let mut middleware = vec![
        php_array!["id" => "add_default_stamps_middleware"].into(),
        php_array!["id" => "add_bus_name_stamp_middleware", "arguments" => php_array![bus]].into(),
        php_array!["id" => "reject_redelivered_message_middleware"].into(),
        php_array!["id" => "dispatch_after_current_bus"].into(),
    ];
    if class_exists("Symfony\\Component\\Messenger\\Middleware\\DecodeFailedMessageMiddleware") {
        middleware.push(php_array!["id" => "decode_failed_message_middleware"].into());
    }
    middleware.push(php_array!["id" => "failed_message_processing_middleware"].into());
    middleware.extend(extra);
    middleware.push(php_array!["id" => "send_message", "arguments" => php_array![true]].into());
    middleware.push(
        php_array!["id" => "handle_message", "arguments" => php_array!["index_1" => false]].into(),
    );
    Value::Array(PhpArray::list(middleware))
}

/// `[['id' => 'send_message', 'arguments' => []], ['id' => 'handle_message', 'arguments' => []]]`.
fn plain_middleware() -> Vec<Value> {
    vec![
        php_array!["id" => "send_message", "arguments" => php_array![]].into(),
        php_array!["id" => "handle_message", "arguments" => php_array![]].into(),
    ]
}

/// `['id' => 'with_factory', 'arguments' => ['foo', true, ['bar' => 'baz']]]`.
fn with_factory() -> Value {
    php_array![
        "id" => "with_factory",
        "arguments" => php_array!["foo", true, php_array!["bar" => "baz"]],
    ]
    .into()
}

/// The checks of the two "multiple buses" tests; `deduplicate` adds the
/// deduplicate middleware.
#[track_caller]
fn assert_multiple_buses(container: &ContainerBuilder, deduplicate: bool) {
    let deduplicate_middleware = || -> Vec<Value> {
        if deduplicate {
            vec![php_array!["id" => "deduplicate_middleware"].into()]
        } else {
            vec![]
        }
    };

    assert!(container.has("messenger.bus.commands"));
    assert_same(
        php_array![],
        argument(&definition(container, "messenger.bus.commands"), 0_i64),
    );
    assert_equals(
        default_middleware("messenger.bus.commands", deduplicate_middleware()),
        parameter(container, "messenger.bus.commands.middleware"),
    );
    assert!(container.has("messenger.bus.events"));
    assert_same(
        php_array![],
        argument(&definition(container, "messenger.bus.events"), 0_i64),
    );
    let mut extra = deduplicate_middleware();
    extra.push(with_factory());
    assert_equals(
        default_middleware("messenger.bus.events", extra),
        parameter(container, "messenger.bus.events.middleware"),
    );
    assert!(container.has("messenger.bus.queries"));
    assert_same(
        php_array![],
        argument(&definition(container, "messenger.bus.queries"), 0_i64),
    );
    assert_equals(
        PhpArray::list(plain_middleware()),
        parameter(container, "messenger.bus.queries.middleware"),
    );

    assert!(container.has_alias("messenger.default_bus"));
    assert_same(
        "messenger.bus.commands",
        container.get_alias("messenger.default_bus").unwrap().id(),
    );
}

pub fn testMessengerWithMultipleBusesWithoutDeduplicateMiddleware(t: &Case) {
    let container =
        t.create_container_from_file("messenger_multiple_buses_without_deduplicate_middleware");
    assert_multiple_buses(&container, false);
}

pub fn testMessengerWithAddBusNameStampMiddleware(t: &Case) {
    let container = t.create_container_from_file("messenger_bus_name_stamp");

    assert!(container.has("messenger.bus.commands"));
    let mut commands = vec![
        php_array![
            "id" => "add_bus_name_stamp_middleware",
            "arguments" => php_array!["messenger.bus.commands"],
        ]
        .into(),
    ];
    commands.extend(plain_middleware());
    assert_equals(
        PhpArray::list(commands),
        parameter(&container, "messenger.bus.commands.middleware"),
    );
    assert!(container.has("messenger.bus.events"));
    assert_same(
        php_array![],
        argument(&definition(&container, "messenger.bus.events"), 0_i64),
    );
    assert_equals(
        default_middleware("messenger.bus.events", vec![]),
        parameter(&container, "messenger.bus.events.middleware"),
    );
}

pub fn testMessengerWithMultipleBusesWithDeduplicateMiddleware(t: &Case) {
    if !class_exists("Symfony\\Component\\Messenger\\Middleware\\DeduplicateMiddleware") {
        // markTestSkipped('DeduplicateMiddleware not available.')
        return;
    }

    let container =
        t.create_container_from_file("messenger_multiple_buses_with_deduplicate_middleware");
    assert_multiple_buses(&container, true);
}

pub fn testMessengerMiddlewareFactoryErroneousFormat(t: &Case) {
    assert_throws(
        t.try_create_container_from_file(
            "messenger_middleware_factory_erroneous_format",
            FromFile::default(),
        ),
        "InvalidArgumentException",
        Some(
            "Invalid middleware at path \"framework.messenger\": a map with a single factory id as key and its arguments as value was expected, {\"foo\":[\"qux\"],\"bar\":[\"baz\"]} given.",
        ),
    );
}

pub fn testMessengerInvalidTransportRouting(t: &Case) {
    assert_throws(
        t.try_create_container_from_file("messenger_routing_invalid_wildcard", FromFile::default()),
        "LogicException",
        Some(
            "Invalid Messenger routing configuration: invalid namespace \"Symfony\\*\\DummyMessage\" wildcard.",
        ),
    );
}

pub fn testMessengerInvalidWildcardRouting(t: &Case) {
    assert_throws(
        t.try_create_container_from_file(
            "messenger_routing_invalid_transport",
            FromFile::default(),
        ),
        "LogicException",
        Some(
            "Invalid Messenger routing configuration: the \"Symfony\\Bundle\\FrameworkBundle\\Tests\\Fixtures\\Messenger\\DummyMessage\" class is being routed to a sender called \"invalid\". This is not a valid transport or service id.",
        ),
    );
}

/// `in_array($needle, $haystack)` as `assertContains()` checks it.
#[track_caller]
fn assert_contains(needle: &str, haystack: &[String], message: &str) {
    assert!(
        haystack.iter().any(|f| f == needle),
        "{message}: {needle} is not in {haystack:?}"
    );
}

/// `\dirname((new \ReflectionClass($class))->getFileName())`.
#[track_caller]
fn class_dir(class: &str) -> String {
    let file = class_file(class).unwrap_or_else(|| panic!("{class} has no file"));
    file.rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_owned())
}

/// `realpath($path)` (the path itself when it does not exist).
fn realpath(path: &str) -> String {
    symfony_finder::fs::realpath(path.as_bytes()).map_or_else(
        || path.to_owned(),
        |p| String::from_utf8(p).expect("UTF-8 path"),
    )
}

/// `$container->getDefinition($id)->getMethodCalls()`, as `[name, args]` pairs.
#[track_caller]
fn method_calls(container: &ContainerBuilder, id: &str) -> Value {
    Value::Array(definition(container, id).method_calls())
}

pub fn testTranslator(t: &Case) {
    let container = t.create_container_from_file("full");
    assert!(
        container.has_definition("translator.default"),
        "->registerTranslatorConfiguration() loads translation.php"
    );
    assert_equals(
        "translator.default",
        container.get_alias("translator").unwrap().id(),
    );
    let options = argument(&definition(&container, "translator.default"), 4_i64);

    assert_has_key("cache_dir", &options);
    let cache_dir = parameter(&container, "kernel.cache_dir")
        .to_php_string()
        .unwrap();
    assert_same(
        format!("{}/translations", cache_dir.to_string_lossy()),
        at(&options, "cache_dir"),
    );

    let Value::Array(en) = at(&at(&options, "resource_files"), "en") else {
        panic!("no en resource files");
    };
    let files: Vec<String> = en.iter().map(|(_, f)| realpath(&id_of(f))).collect();
    assert_contains(
        &format!(
            "{}/Resources/translations/validators.en.xlf",
            class_dir("Symfony\\Component\\Validator\\Validation")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Validator translation resources",
    );
    assert_contains(
        &format!(
            "{}/Resources/translations/validators.en.xlf",
            class_dir("Symfony\\Component\\Form\\Form")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Form translation resources",
    );
    assert_contains(
        &format!(
            "{}/Resources/translations/security.en.xlf",
            class_dir("Symfony\\Component\\Security\\Core\\AuthenticationEvents")
        ),
        &files,
        "->registerTranslatorConfiguration() finds Security translation resources",
    );
    let tests = dir().unwrap();
    assert_contains(
        &format!("{tests}/Fixtures/translations/test_paths.en.yml"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources in custom paths",
    );
    assert_contains(
        &format!("{tests}/translations/test_default.en.xlf"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources in default path",
    );
    assert_contains(
        &format!("{tests}/Fixtures/translations/domain.with.dots.en.yml"),
        &files,
        "->registerTranslatorConfiguration() finds translation resources with dots in domain",
    );
    let overriding = format!("{tests}/translations/security.en.yaml");
    assert_contains(&overriding, &files, "");

    let position_overriding_translation_file =
        files.iter().position(|f| *f == realpath(&overriding));
    // Upstream looks in the monorepo, then in FrameworkBundle's vendor/;
    // here security-core is checked out beside framework-bundle.
    let core = realpath(&format!(
        "{tests}/../../../security-core/Resources/translations/security.en.xlf"
    ));
    assert_contains(&core, &files, "");
    let position_core_translation_file = files.iter().position(|f| *f == core);

    assert!(position_overriding_translation_file > position_core_translation_file);

    let calls = method_calls(&container, "translator.default");
    assert_equals(php_array!["fr"], at(&at(&at(&calls, 1), 1), 0));

    let Value::Array(scanned) = at(&options, "scanned_directories") else {
        panic!("no scanned_directories");
    };
    let non_existing_directories = scanned
        .iter()
        .filter(|(_, d)| !std::path::Path::new(&id_of(d)).exists())
        .count();
    assert!(
        non_existing_directories > 0,
        "FrameworkBundle should pass non existing directories to Translator"
    );

    assert_same(
        "Fixtures/translations",
        at(&at(&at(&options, "cache_vary"), "scanned_directories"), 3),
    );
}

pub fn testTranslatorProvidersMergedEnabledLocales(t: &Case) {
    let container = t.create_container_from_file("translator_providers");
    let locales = php_array!["es", "en", "fr", "de", "pl"];
    assert_same(
        locales.clone(),
        argument(
            &definition(&container, "console.command.translation_pull"),
            5_i64,
        ),
    );
    assert_same(
        locales,
        argument(
            &definition(&container, "console.command.translation_push"),
            3_i64,
        ),
    );
}

pub fn testTranslatorMultipleFallbacks(t: &Case) {
    let container = t.create_container_from_file("translator_fallbacks");

    let calls = method_calls(&container, "translator.default");
    assert_equals(php_array!["en", "fr"], at(&at(&at(&calls, 1), 1), 0));
}

pub fn testTranslatorCacheDirDisabled(t: &Case) {
    let container = t.create_container_from_file("translator_cache_dir_disabled");
    let options = argument(&definition(&container, "translator.default"), 4_i64);
    assert_same(Value::Null, at(&options, "cache_dir"));
}

pub fn testTranslatorGlobals(t: &Case) {
    let container = t.create_container_from_file("translator_globals");

    let calls = method_calls(&container, "translator.default");

    assert_eq!(7, count(&calls));
    assert_same(
        php_array!["addGlobalParameter", php_array!["{year}", 2025]],
        at(&calls, 5),
    );
    assert_same(
        php_array!["addGlobalParameter", php_array!["{ratio}", 0.5]],
        at(&calls, 6),
    );
    assert_same(
        php_array![
            "addGlobalParameter",
            php_array!["%%app_name%%", "My application"]
        ],
        at(&calls, 2),
    );
    assert_same(
        php_array!["addGlobalParameter", php_array!["{app_version}", "1.2.3"]],
        at(&calls, 3),
    );
    let call = at(&calls, 4);
    assert_same("addGlobalParameter", at(&call, 0));
    assert_same("{url}", at(&at(&call, 1), 0));
    let message = inline(&at(&at(&call, 1), 1));
    assert_eq!(
        Some("Symfony\\Component\\Translation\\TranslatableMessage".to_owned()),
        message.class()
    );
    assert_equals(
        php_array!["url", php_array!["scheme" => "https://"], "global"],
        message.arguments(),
    );
}

pub fn testTranslatorWithoutGlobals(t: &Case) {
    let container = t.create_container_from_file("translator_without_globals");

    let calls = method_calls(&container, "translator.default");

    assert_eq!(2, count(&calls));
}

pub fn testValidation(t: &Case) {
    let container = t.create_container_from_file("full");
    let project_dir = id_of(&parameter(&container, "kernel.project_dir"));

    let form = class_metadata("Symfony\\Component\\Form\\Form").expect("Form");
    let mut xml_mappings = vec![];
    if !form
        .attributes
        .iter()
        .any(|a| a.class == "Symfony\\Component\\Validator\\Constraints\\Traverse")
    {
        xml_mappings.push(Value::from(format!(
            "{}/Resources/config/validation.xml",
            class_dir("Symfony\\Component\\Form\\Form")
        )));
    }
    xml_mappings.push(Value::from(format!(
        "{project_dir}/config/validator/foo.xml"
    )));

    let calls = method_calls(&container, "validator.builder");

    let attributes = !class_exists("Symfony\\Bundle\\FullStack");

    assert_eq!(if attributes { 8 } else { 7 }, count(&calls));
    let name = |i: i64| at(&at(&calls, i), 0);
    let args = |i: i64| at(&at(&calls, i), 1);
    assert_same("setConstraintValidatorFactory", name(0));
    assert_equals(
        php_array![Value::from(Reference::new("validator.validator_factory"))],
        args(0),
    );
    assert_same("setGroupProviderLocator", name(1));
    assert!(ServiceLocatorArgument::from_value(&at(&args(1), 0)).is_some());
    assert_same("setTranslator", name(2));
    assert_equals(
        php_array![Value::from(Reference::with_behavior(
            "translator",
            InvalidBehavior::Ignore
        ))],
        args(2),
    );
    assert_same("setTranslationDomain", name(3));
    assert_same(php_array!["%validator.translation_domain%"], args(3));
    assert_same("addXmlMappings", name(4));
    assert_same(php_array![PhpArray::list(xml_mappings)], args(4));
    let mut i = 4;
    if attributes {
        i += 1;
        assert_same("enableAttributeMapping", name(i));
    }
    i += 1;
    assert_same("addMethodMapping", name(i));
    assert_same(php_array!["loadValidatorMetadata"], args(i));
    i += 1;
    assert_same("setMappingCache", name(i));
    assert_equals(
        php_array![Value::from(Reference::new(
            "validator.mapping.cache.adapter"
        ))],
        args(i),
    );
}

pub fn testFileLinkFormat(t: &Case) {
    // The xdebug.file_link_format skip does not apply: there is no Xdebug.
    let container = t.create_container_from_file("full");

    assert_equals(
        "file%link%format",
        parameter(&container, "debug.file_link_format"),
    );
}

/// `assertStringEndsWith($suffix, $string)`.
#[track_caller]
fn assert_ends_with(suffix: &str, string: &Value) {
    let string = id_of(string);
    assert!(
        string.ends_with(suffix),
        "Failed asserting that '{string}' ends with '{suffix}'."
    );
}

/// `(new \ReflectionClass(Form::class))->getAttributes(Traverse::class)` is empty.
fn form_has_no_traverse() -> bool {
    !class_metadata("Symfony\\Component\\Form\\Form")
        .expect("Form")
        .attributes
        .iter()
        .any(|a| a.class == "Symfony\\Component\\Validator\\Constraints\\Traverse")
}

pub fn testValidationAttributes(t: &Case) {
    let container = t.create_container_from_file("validation_attributes");

    let calls = method_calls(&container, "validator.builder");

    assert_eq!(8, count(&calls));
    assert_same("enableAttributeMapping", at(&at(&calls, 5), 0));
    assert_same("addMethodMapping", at(&at(&calls, 6), 0));
    assert_same(php_array!["loadValidatorMetadata"], at(&at(&calls, 6), 1));
    assert_same("setMappingCache", at(&at(&calls, 7), 0));
    assert_equals(
        php_array![Value::from(Reference::new(
            "validator.mapping.cache.adapter"
        ))],
        at(&at(&calls, 7), 1),
    );
    // no cache this time
}

/// The XML and YAML mapping checks of the two bundle path tests.
#[track_caller]
fn assert_bundle_validation_mappings(calls: &Value, bundle: &str) {
    let Value::Array(xml) = at(&at(&at(calls, 4), 1), 0) else {
        panic!("no XML mappings");
    };
    let mut xml_mappings: Vec<Value> = xml.iter().map(|(_, v)| v.clone()).collect();

    if form_has_no_traverse() {
        // Testing symfony/framework-bundle with deps=high
        assert_ends_with(
            "symfony/form/Resources/config/validation.xml",
            &xml_mappings[0],
        );
        xml_mappings.remove(0);
    }
    assert_eq!(2, xml_mappings.len());
    assert_ends_with(
        &format!("{bundle}/Resources/config/validation.xml"),
        &xml_mappings[0],
    );

    let yaml_mappings = at(&at(&at(calls, 5), 1), 0);
    assert_eq!(1, count(&yaml_mappings));
    assert_ends_with(
        &format!("{bundle}/Resources/config/validation.yml"),
        &at(&yaml_mappings, 0),
    );
}

pub fn testValidationPaths(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_with(
        "validation_attributes",
        php_array![
            "kernel.bundles" => php_array!["TestBundle" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\TestBundle"],
            "kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
                "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
                "path" => format!("{tests}/Fixtures/TestBundle"),
            ]],
        ],
    );

    let calls = method_calls(&container, "validator.builder");

    assert_eq!(9, count(&calls));
    assert_same("addXmlMappings", at(&at(&calls, 4), 0));
    assert_same("addYamlMappings", at(&at(&calls, 5), 0));
    assert_same("enableAttributeMapping", at(&at(&calls, 6), 0));
    assert_same("addMethodMapping", at(&at(&calls, 7), 0));
    assert_same(php_array!["loadValidatorMetadata"], at(&at(&calls, 7), 1));
    assert_same("setMappingCache", at(&at(&calls, 8), 0));
    assert_equals(
        php_array![Value::from(Reference::new(
            "validator.mapping.cache.adapter"
        ))],
        at(&at(&calls, 8), 1),
    );

    assert_bundle_validation_mappings(&calls, "TestBundle");
}

pub fn testValidationPathsUsingCustomBundlePath(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_with(
        "validation_attributes",
        php_array![
            "kernel.bundles" => php_array!["CustomPathBundle" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\CustomPathBundle"],
            "kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
                "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
                "path" => format!("{tests}/Fixtures/CustomPathBundle"),
            ]],
        ],
    );

    let calls = method_calls(&container, "validator.builder");
    assert_bundle_validation_mappings(&calls, "CustomPathBundle");
}

pub fn testValidationNoStaticMethod(t: &Case) {
    let container = t.create_container_from_file("validation_no_static_method");

    let calls = method_calls(&container, "validator.builder");

    let attributes = !class_exists("Symfony\\Bundle\\FullStack");

    assert_eq!(if attributes { 7 } else { 6 }, count(&calls));
    assert_same("addXmlMappings", at(&at(&calls, 4), 0));
    let mut i = 4;
    if attributes {
        i += 1;
        assert_same("enableAttributeMapping", at(&at(&calls, i), 0));
    }
    i += 1;
    assert_same("setMappingCache", at(&at(&calls, i), 0));
    assert_equals(
        php_array![Value::from(Reference::new(
            "validator.mapping.cache.adapter"
        ))],
        at(&at(&calls, i), 1),
    );
    // no cache, no attributes, no static methods
}

pub fn testEmailValidationModeIsPassedToEmailValidator(t: &Case) {
    let container = t.create_container_from_file("validation_email_validation_mode");

    assert_same(
        "html5-allow-no-tld",
        argument(&definition(&container, "validator.email"), 0_i64),
    );
}

pub fn testValidationTranslationDomain(t: &Case) {
    let container = t.create_container_from_file("validation_translation_domain");

    assert_same(
        "messages",
        parameter(&container, "validator.translation_domain"),
    );
}

pub fn testValidationPropertyMetadataExistenceCheck(t: &Case) {
    let container = t.create_container_from_file("validation_property_metadata_existence_check");

    let Value::Array(calls) = method_calls(&container, "validator.builder") else {
        unreachable!();
    };
    let methods: Vec<String> = calls.iter().map(|(_, call)| id_of(&at(call, 0))).collect();

    assert_contains("enablePropertyMetadataExistenceCheck", &methods, "");
}

pub fn testValidationMapping(t: &Case) {
    let container = t.create_container_from_file("validation_mapping");

    let calls = method_calls(&container, "validator.builder");

    assert_same("addXmlMappings", at(&at(&calls, 4), 0));

    assert_same("addYamlMappings", at(&at(&calls, 5), 0));
    let yaml = at(&at(&at(&calls, 5), 1), 0);
    assert_eq!(3, count(&yaml));
    assert!(id_of(&at(&yaml, 0)).contains("foo.yml"));
    assert!(id_of(&at(&yaml, 1)).contains("validation.yml"));
    assert!(id_of(&at(&yaml, 2)).contains("validation.yaml"));
}

pub fn testValidationAutoMapping(t: &Case) {
    let container = t.create_container_from_file("validation_auto_mapping");
    let expected = php_array![
        "App\\" => php_array!["services" => php_array!["foo", "bar"]],
        "Symfony\\" => php_array!["services" => php_array!["a", "b"]],
        "Foo\\" => php_array!["services" => php_array![]],
    ];

    assert_same(expected, parameter(&container, "validator.auto_mapping"));
    assert!(container.has_definition("validator.property_info_loader"));
}

pub fn testFormsCanBeEnabledWithoutCsrfProtection(t: &Case) {
    let container = t.create_container_from_file("form_no_csrf");

    assert_same(
        false,
        parameter(&container, "form.type_extension.csrf.enabled"),
    );
}

pub fn testFormCsrfFieldAttr(t: &Case) {
    let container = t.create_container_from_file("form_csrf_field_attr");

    let expected = php_array!["data-foo" => "bar", "data-bar" => "baz"];
    assert_same(
        expected,
        parameter(&container, "form.type_extension.csrf.field_attr"),
    );
}

pub fn testStopwatchEnabledWithDebugModeEnabled(t: &Case) {
    let container = t.create_container_from_file_with(
        "default_config",
        php_array!["kernel.container_class" => "foo", "kernel.debug" => true],
    );

    assert!(container.has("debug.stopwatch"));
}

pub fn testStopwatchEnabledWithDebugModeDisabled(t: &Case) {
    let container = t.create_container_from_file_with(
        "default_config",
        php_array!["kernel.container_class" => "foo"],
    );

    assert!(container.has("debug.stopwatch"));
}

/// `$container->getDefinition($id)->getTag($tag)[0]['priority']`.
#[track_caller]
fn tag_priority(definition: &Definition, tag: &str) -> Value {
    at(&at(&Value::Array(definition.tag(tag)), 0), "priority")
}

/// The class and the `serializer.normalizer` priority of a normalizer.
#[track_caller]
fn assert_normalizer(container: &ContainerBuilder, id: &str, class: &str, priority: i64) {
    let definition = definition(container, id);
    assert_equals(class, definition.class().unwrap_or_default());
    assert_equals(priority, tag_priority(&definition, "serializer.normalizer"));
}

pub fn testSerializerDisabled(t: &Case) {
    let container = t.create_container_from_file("default_config");
    assert_eq!(
        !class_exists("Symfony\\Bundle\\FullStack")
            && class_exists("Symfony\\Component\\Serializer\\Serializer"),
        container.has("serializer")
    );
}

pub fn testSerializerEnabled(t: &Case) {
    let container = t.create_container_from_file("full");
    assert!(container.has("serializer"));

    let argument0 = argument(
        &definition(&container, "serializer.mapping.chain_loader"),
        0_i64,
    );

    assert_eq!(2, count(&argument0));
    assert_equals(
        reference("serializer.mapping.attribute_loader"),
        at(&argument0, 0),
    );
    assert_equals(
        reference("serializer.name_converter.camel_case_to_snake_case"),
        argument(
            &definition(&container, "serializer.name_converter.metadata_aware"),
            1_i64,
        ),
    );
    assert_equals(
        Value::from(Reference::with_behavior(
            "property_info",
            InvalidBehavior::Ignore,
        )),
        argument(
            &definition(&container, "serializer.normalizer.object"),
            3_i64,
        ),
    );
}

pub fn testSerializerWithoutTranslator(t: &Case) {
    let container = t.create_container_from_file("serializer_without_translator");
    assert!(!container.has_definition("serializer.normalizer.translatable"));
}

pub fn testSerializerDefaultParameters(t: &Case) {
    let container = t.create_container_from_file("serializer_enabled");
    assert!(!container.has_parameter(".serializer.name_converter"));
    assert!(!container.has_parameter("serializer.default_context"));
    assert!(container.has_parameter(".serializer.named_serializers"));
    assert_same(
        php_array![],
        parameter(&container, ".serializer.named_serializers"),
    );
}

pub fn testSerializerParametersAreSet(t: &Case) {
    let container = t.create_container_from_file("full");
    assert!(container.has_parameter(".serializer.name_converter"));
    assert_same(
        "serializer.name_converter.camel_case_to_snake_case",
        parameter(&container, ".serializer.name_converter"),
    );
    assert!(container.has_parameter("serializer.default_context"));
    assert_same(
        php_array!["enable_max_depth" => true],
        parameter(&container, "serializer.default_context"),
    );
    assert!(container.has_parameter(".serializer.named_serializers"));
    assert_same(
        php_array!["api" => php_array![
            "include_built_in_normalizers" => true,
            "include_built_in_encoders" => true,
            "default_context" => php_array!["enable_max_depth" => false],
        ]],
        parameter(&container, ".serializer.named_serializers"),
    );
}

pub fn testRegisterSerializerExtractor(t: &Case) {
    let container = t.create_container_from_file("full");

    let serializer_extractor_definition =
        definition(&container, "property_info.serializer_extractor");

    assert_equals(
        "serializer.mapping.class_metadata_factory",
        id_of(&argument(&serializer_extractor_definition, 0_i64)),
    );
    assert!(serializer_extractor_definition.is_private());
    let tag = Value::Array(serializer_extractor_definition.tag("property_info.list_extractor"));
    assert_equals(php_array!["priority" => -999], at(&tag, 0));
}

pub fn testDataUriNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");
    assert_normalizer(
        &container,
        "serializer.normalizer.data_uri",
        "Symfony\\Component\\Serializer\\Normalizer\\DataUriNormalizer",
        -920,
    );
}

pub fn testDateIntervalNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");
    assert_normalizer(
        &container,
        "serializer.normalizer.dateinterval",
        "Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer",
        -915,
    );
}

pub fn testDateTimeNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");
    assert_normalizer(
        &container,
        "serializer.normalizer.datetime",
        "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer",
        -910,
    );
}

pub fn testFormErrorNormalizerRegistred(t: &Case) {
    let container = t.create_container_from_file("full");
    assert_normalizer(
        &container,
        "serializer.normalizer.form_error",
        "Symfony\\Component\\Serializer\\Normalizer\\FormErrorNormalizer",
        -915,
    );
}

pub fn testJsonSerializableNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");
    assert_normalizer(
        &container,
        "serializer.normalizer.json_serializable",
        "Symfony\\Component\\Serializer\\Normalizer\\JsonSerializableNormalizer",
        -950,
    );
}

pub fn testObjectNormalizerRegistered(t: &Case) {
    let mut container = t
        .try_create_container_from_file(
            "full",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(symfony_serializer::dependency_injection::SerializerPass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(ResolveBindingsPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    let definition = definition(&container, "serializer.normalizer.object");
    assert_equals(
        "Symfony\\Component\\Serializer\\Normalizer\\ObjectNormalizer",
        definition.class().unwrap_or_default(),
    );
    assert_equals(-1000, tag_priority(&definition, "serializer.normalizer"));

    assert_equals(
        php_array![
            "enable_max_depth" => true,
            "circular_reference_handler" => reference("my.circular.reference.handler"),
            "max_depth_handler" => reference("my.max.depth.handler"),
        ],
        argument(&definition, 6_i64),
    );
}

pub fn testConstraintViolationListNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");
    let id = "serializer.normalizer.constraint_violation_list";
    assert_normalizer(
        &container,
        id,
        "Symfony\\Component\\Serializer\\Normalizer\\ConstraintViolationListNormalizer",
        -915,
    );
    assert_equals(
        reference("serializer.name_converter.metadata_aware"),
        argument(&definition(&container, id), 1_i64),
    );
}

pub fn testTranslatableNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");

    let definition = definition(&container, "serializer.normalizer.translatable");
    assert_same(
        "Symfony\\Component\\Serializer\\Normalizer\\TranslatableNormalizer",
        definition.class().unwrap_or_default(),
    );
    assert_same(-920, tag_priority(&definition, "serializer.normalizer"));
    assert_equals(
        reference("translator"),
        argument(&definition, "$translator"),
    );
}

pub fn testBackedEnumNormalizerRegistered(t: &Case) {
    let container = t.create_container_from_file("full");

    let definition = definition(&container, "serializer.normalizer.backed_enum");
    assert_same(
        "Symfony\\Component\\Serializer\\Normalizer\\BackedEnumNormalizer",
        definition.class().unwrap_or_default(),
    );
    assert_same(-915, tag_priority(&definition, "serializer.normalizer"));
}

pub fn testSerializerCacheActivated(t: &Case) {
    let container = t.create_container_from_file("serializer_enabled");

    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));

    let cache = argument(
        &definition(
            &container,
            "serializer.mapping.cache_class_metadata_factory",
        ),
        1_i64,
    );
    assert_equals(reference("serializer.mapping.cache.symfony"), cache);
}

/// `['kernel.debug' => $debug, 'kernel.container_class' => __CLASS__]`.
fn debug_data(debug: bool) -> PhpArray {
    php_array![
        "kernel.debug" => debug,
        "kernel.container_class" => "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\FrameworkExtensionTestCase",
    ]
}

/// `debug_data(true)` with `TestBundle` in `kernel.bundles_metadata`.
fn debug_data_with_test_bundle() -> PhpArray {
    let mut data = debug_data(true);
    data.insert(
        "kernel.bundles_metadata",
        Value::from(php_array!["TestBundle" => php_array![
            "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
            "path" => format!("{}/Fixtures/TestBundle", dir().unwrap()),
        ]]),
    );
    data
}

pub fn testSerializerCacheUsedWithoutAttributesAndMappingFiles(t: &Case) {
    let container = t.create_container_from_file_with(
        "serializer_mapping_attributes_disabled",
        debug_data(true),
    );
    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

pub fn testSerializerCacheUsesTheClearablePoolInDebug(t: &Case) {
    let container = t.create_container_from_file_with(
        "serializer_mapping_attributes_disabled",
        debug_data(true),
    );

    let cache = argument(
        &definition(
            &container,
            "serializer.mapping.cache_class_metadata_factory",
        ),
        1_i64,
    );
    assert_equals(reference("cache.serializer"), cache);
}

/// The file resources and the directory resources (path => pattern) of
/// a container.
fn tracked_resources(
    container: &ContainerBuilder,
) -> (
    Vec<String>,
    std::collections::HashMap<String, Option<String>>,
) {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let mut files = vec![];
    let mut directories = std::collections::HashMap::new();
    for resource in container.get_resources() {
        let Some(any) = resource.as_any() else {
            continue;
        };
        if let Some(file) = any.downcast_ref::<FileResource>() {
            files.push(text(file.get_resource()));
        } else if let Some(directory) = any.downcast_ref::<DirectoryResource>() {
            directories.insert(
                text(directory.get_resource()),
                directory.get_pattern().map(text),
            );
        }
    }
    (files, directories)
}

pub fn testSerializerMappingFilesAreTrackedWhenCacheIsUsed(t: &Case) {
    let container = t.create_container_from_file_with(
        "serializer_mapping_attributes_disabled",
        debug_data_with_test_bundle(),
    );
    let config_dir = format!("{}/Fixtures/TestBundle/Resources/config", dir().unwrap());

    let (files, directories) = tracked_resources(&container);

    assert_contains(&format!("{config_dir}/serialization.yml"), &files, "");
    assert_contains(&format!("{config_dir}/serialization.xml"), &files, "");
    assert_contains(
        &format!("{config_dir}/serializer_mapping/serialization.yml"),
        &files,
        "",
    );
    assert_eq!(
        Some(&Some("/\\.(xml|ya?ml)$/".to_owned())),
        directories.get(&format!("{config_dir}/serializer_mapping/files"))
    );
}

pub fn testSerializerMappingFilesAreNotTrackedWhenCacheIsNotUsed(t: &Case) {
    let container =
        t.create_container_from_file_with("serializer_mapping", debug_data_with_test_bundle());
    let config_dir = format!("{}/Fixtures/TestBundle/Resources/config", dir().unwrap());

    let (files, directories) = tracked_resources(&container);
    assert!(!files.contains(&format!("{config_dir}/serialization.yml")));
    assert!(!files.contains(&format!(
        "{config_dir}/serializer_mapping/serialization.yml"
    )));
    assert_eq!(
        Some(&Some("/^$/".to_owned())),
        directories.get(&format!("{config_dir}/serializer_mapping/files"))
    );
}

pub fn testSerializerCacheUsedWithoutAttributesAndMappingFilesNoDebug(t: &Case) {
    let container = t.create_container_from_file_with(
        "serializer_mapping_attributes_disabled",
        debug_data(false),
    );
    assert!(container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

pub fn testSerializerCacheNotActivatedWithAttributes(t: &Case) {
    let container = t.create_container_from_file_with("serializer_mapping", debug_data(true));
    assert!(!container.has_definition("serializer.mapping.cache_class_metadata_factory"));
}

pub fn testSerializerMapping(t: &Case) {
    let tests = dir().unwrap();
    let container = t.create_container_from_file_with(
        "serializer_mapping_without_attributes",
        php_array!["kernel.bundles_metadata" => php_array!["TestBundle" => php_array![
            "namespace" => "Symfony\\Bundle\\FrameworkBundle\\Tests",
            "path" => format!("{tests}/Fixtures/TestBundle"),
        ]]],
    );
    let project_dir = id_of(&parameter(&container, "kernel.project_dir"));
    let config_dir = format!("{tests}/Fixtures/TestBundle/Resources/config");
    let expected_loaders: Vec<(&str, String)> = vec![
        (XML, format!("{config_dir}/serialization.xml")),
        (YAML, format!("{config_dir}/serialization.yml")),
        (YAML, format!("{project_dir}/config/serializer/foo.yml")),
        (
            XML,
            format!("{config_dir}/serializer_mapping/files/foo.xml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/files/foo.yml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/serialization.yml"),
        ),
        (
            YAML,
            format!("{config_dir}/serializer_mapping/serialization.yaml"),
        ),
    ];

    let loaders = argument(
        &definition(&container, "serializer.mapping.chain_loader"),
        0_i64,
    );
    assert_eq!(expected_loaders.len() + 1, count(&loaders));
    assert_equals(
        reference("serializer.mapping.attribute_loader"),
        at(&loaders, 0),
    );
    for (i, (class, file)) in expected_loaders.iter().enumerate() {
        let loader = inline(&at(&loaders, i64::try_from(i).unwrap() + 1));
        assert_eq!(Some((*class).to_owned()), loader.class(), "loader {i}");
        assert_equals(php_array![file.as_str()], loader.arguments());
    }
}

pub fn testSerializerServiceIsRegisteredWhenEnabled(t: &Case) {
    let container = t.create_container_from_file("serializer_enabled");

    assert!(container.has_definition("serializer"));
}

pub fn testSerializerServiceIsNotRegisteredWhenDisabled(t: &Case) {
    let container = t.create_container_from_file("serializer_disabled");

    assert!(!container.has_definition("serializer"));
}

pub fn testTypeInfoEnabled(t: &Case) {
    let container = t.create_container_from_file("type_info");
    assert!(container.has("type_info.resolver"));
}

pub fn testPropertyInfoEnabled(t: &Case) {
    let container = t.create_container_from_file("property_info");
    assert!(container.has("property_info"));
    assert!(container.has("property_info.constructor_extractor"));
}

pub fn testPropertyInfoWithConstructorExtractorDisabled(t: &Case) {
    let container = t.create_container_from_file("property_info_without_constructor_extractor");
    assert!(container.has("property_info"));
    assert!(!container.has("property_info.constructor_extractor"));
}

pub fn testPropertyInfoCacheActivated(t: &Case) {
    let container = t.create_container_from_file("property_info");

    assert!(container.has_definition("property_info.cache"));

    let cache = argument(&definition(&container, "property_info.cache"), 1_i64);
    assert_equals(reference("cache.property_info"), cache);
}

pub fn testPropertyInfoCacheDisabled(t: &Case) {
    let container = t.create_container_from_file_with("property_info", debug_data(true));
    assert!(!container.has_definition("property_info.cache"));
}

pub fn testCacheDefaultRedisProvider(t: &Case) {
    let container = t.create_container_from_file("cache");

    let redis_url = "redis://localhost";
    let provider_id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from(redis_url))
    );

    assert!(container.has_definition(&provider_id));

    let url = argument(&definition(&container, &provider_id), 0_i64);

    assert_same(redis_url, url);
}

pub fn testCacheDefaultValkeyProvider(t: &Case) {
    let container = t.create_container_from_file("cache");

    for id in ["cache.adapter.valkey", "cache.adapter.valkey_tag_aware"] {
        assert!(
            container.has_definition(id),
            "\"{id}\" should be a service, not an alias."
        );
        let tag = Value::Array(definition(&container, id).tag("cache.pool"));
        assert_same(
            "cache.default_valkey_provider",
            at(&at(&tag, 0), "provider"),
        );
    }

    let valkey_url = "valkey://valkey-host";
    let provider_id = format!(
        ".cache_connection.{}",
        ContainerBuilder::hash(&Value::from(valkey_url))
    );

    assert!(container.has_definition(&provider_id));
    assert_same(
        valkey_url,
        argument(&definition(&container, &provider_id), 0_i64),
    );
}

/// `assertCachePoolServiceDefinitionIsCreated()`.
#[track_caller]
fn assert_cache_pool_service_definition_is_created(
    container: &ContainerBuilder,
    id: &str,
    adapter: &str,
    default_lifetime: impl Into<Value>,
) {
    assert!(
        container.has(id),
        "Service definition \"{id}\" for cache pool of type \"{adapter}\" is registered"
    );

    let pool_definition = definition(container, id);

    assert!(
        pool_definition.parent().is_some(),
        "Cache pool \"{id}\" is based on an abstract cache pool."
    );

    assert!(
        pool_definition.has_tag("cache.pool"),
        "Service definition \"{id}\" is tagged with the \"cache.pool\" tag."
    );
    assert!(
        !pool_definition.is_abstract(),
        "Service definition \"{id}\" is not abstract."
    );

    let tag = at(&Value::Array(pool_definition.tag("cache.pool")), 0);
    assert_has_key("default_lifetime", &tag);
    assert_same(default_lifetime, at(&tag, "default_lifetime"));

    let mut parent_definition = pool_definition;
    while let Some(parent_id) = parent_definition.parent() {
        parent_definition = container.find_definition(&parent_id).unwrap();
    }

    let class = match adapter {
        "cache.adapter.apcu" => "Symfony\\Component\\Cache\\Adapter\\ApcuAdapter",
        "cache.app" | "cache.adapter.filesystem" => {
            "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter"
        }
        "cache.adapter.psr6" => "Symfony\\Component\\Cache\\Adapter\\ProxyAdapter",
        "cache.adapter.redis" => "Symfony\\Component\\Cache\\Adapter\\RedisAdapter",
        "cache.adapter.array" => "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter",
        other => panic!("Unresolved adapter: {other}"),
    };
    assert_eq!(Some(class.to_owned()), parent_definition.class());
}

#[expect(clippy::too_many_lines, reason = "one upstream test method")]
pub fn testCachePoolServices(t: &Case) {
    let mut container = t
        .try_create_container_from_file(
            "cache",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .set_parameter("cache.prefix.seed", "test")
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(symfony_cache::dependency_injection::CachePoolPass),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.foo",
        "cache.adapter.apcu",
        30,
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.baz",
        "cache.adapter.filesystem",
        7,
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.foobar",
        "cache.adapter.psr6",
        10,
    );
    assert_cache_pool_service_definition_is_created(&container, "cache.def", "cache.app", "PT11S");
    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.expr",
        "cache.app",
        "13 seconds",
    );

    let chain = definition(&container, "cache.chain");

    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\ChainAdapter".to_owned()),
        chain.class()
    );

    let chain_arguments = Value::Array(chain.arguments());
    assert_eq!(2, count(&chain_arguments));
    assert_eq!(3, count(&at(&chain_arguments, 0)));
    assert_same(12, argument(&chain, 1_i64));

    let Value::Array(adapter_values) = argument(&chain, 0_i64) else {
        panic!("the chain's adapters are not an array");
    };
    let adapters: Vec<Definition> = adapter_values
        .iter()
        .map(|(_, adapter)| match Reference::from_value(adapter) {
            Some(reference) => definition(&container, reference.id()),
            None => inline(adapter),
        })
        .collect();
    let expected_seed = argument(&adapters[1], 0_i64);
    // `ContainerConfigurator::extension()` has a third parameter since 7.x.
    let extension_parameters = class_metadata(
        "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\ContainerConfigurator",
    )
    .and_then(|c| c.declared_method("extension").map(|m| m.parameters.len()))
    .expect("ContainerConfigurator::extension()");
    let connection = if extension_parameters > 2 {
        "U5HliuY"
    } else {
        "kYdiLgf"
    };
    let expected = [
        ("cache.adapter.array", php_array!["index_0" => 12]),
        (
            "cache.adapter.filesystem",
            php_array!["index_0" => expected_seed.clone(), "index_1" => 12],
        ),
        (
            "cache.adapter.redis",
            php_array![
                "index_0" => reference(&format!(".cache_connection.{connection}")),
                "index_1" => expected_seed,
                "index_2" => 12,
            ],
        ),
    ];
    for (adapter, (parent, arguments)) in adapters.iter().zip(expected) {
        assert_eq!(Some(parent.to_owned()), adapter.parent());
        assert_equals(arguments, adapter.arguments());
    }

    // Test "tags: true" wrapping logic
    let tag_aware_definition = definition(&container, "cache.ccc");
    assert_eq!(
        Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter".to_owned()),
        tag_aware_definition.class()
    );
    assert_cache_pool_service_definition_is_created(
        &container,
        &id_of(&argument(&tag_aware_definition, 0_i64)),
        "cache.adapter.array",
        410,
    );

    assert_equals(
        php_array![php_array![
            "setLogger",
            php_array![Value::from(Reference::with_behavior(
                "logger",
                InvalidBehavior::Ignore
            ))],
        ]],
        tag_aware_definition.method_calls(),
    );
    assert_same(
        php_array![php_array!["channel" => "cache"]],
        tag_aware_definition.tag("monolog.logger"),
    );
}

/// `RedisTagAwareAdapter::class`.
const REDIS_TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter";

pub fn testRedisTagAwareAdapter(t: &Case) {
    let container = t.create_container_from_file("cache");

    let mut aliases_for_arguments = vec![];
    for argument_name in [
        "cacheRedisTagAwareFoo",
        "cacheRedisTagAwareFoo2",
        "cacheRedisTagAwareBar",
        "cacheRedisTagAwareBar2",
        "cacheRedisTagAwareBaz",
        "cacheRedisTagAwareBaz2",
    ] {
        for interface in [
            "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
            "Symfony\\Contracts\\Cache\\CacheInterface",
            "Psr\\Cache\\CacheItemPoolInterface",
        ] {
            aliases_for_arguments.push(format!("{interface} ${argument_name}"));
        }
    }

    for alias_for_argument_str in aliases_for_arguments {
        let alias_for_argument = container
            .get_alias(&alias_for_argument_str)
            .unwrap_or_else(|_| panic!("No alias found for '{alias_for_argument_str}'"));

        let def = definition(&container, &alias_for_argument.id());
        let parent = def
            .parent()
            .unwrap_or_else(|| panic!("No definition found for '{alias_for_argument_str}'"));

        let mut def_parent = definition(&container, &parent);
        if let Some(parent) = def_parent.parent() {
            def_parent = definition(&container, &parent);
        }

        assert_eq!(
            Some(REDIS_TAG_AWARE_ADAPTER.to_owned()),
            def_parent.class(),
            "'{alias_for_argument_str}' is not {REDIS_TAG_AWARE_ADAPTER}"
        );
    }
}

/// `appRedisTagAwareConfigProvider()`.
const APP_REDIS_TAG_AWARE_CONFIGS: [&str; 2] = [
    "cache_app_redis_tag_aware",
    "cache_app_redis_tag_aware_pool",
];

pub fn testAppRedisTagAwareAdapter(t: &Case) {
    for config_file in APP_REDIS_TAG_AWARE_CONFIGS {
        let container = t.create_container_from_file(config_file);

        for alias in [
            "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
            "Symfony\\Contracts\\Cache\\CacheInterface",
            "Psr\\Cache\\CacheItemPoolInterface",
        ] {
            let mut def = container.find_definition(alias).unwrap();
            while let Some(parent) = def.parent() {
                def = definition(&container, &parent);
            }

            assert_eq!(
                Some(REDIS_TAG_AWARE_ADAPTER.to_owned()),
                def.class(),
                "{config_file}"
            );
        }
    }
}

pub fn testCacheTaggableTagAppliedToPools(t: &Case) {
    let container = t.create_container_from_file("cache");

    for (id, expected_pool) in [
        ("cache.app.taggable", "cache.app"),
        ("cache.redis_tag_aware.bar", "cache.redis_tag_aware.bar"),
        (".cache.foobar.taggable", "cache.foobar"),
    ] {
        assert!(container.has_definition(id));

        let def = definition(&container, id);

        assert!(def.has_tag("cache.taggable"));
        assert_same(
            expected_pool,
            at(&at(&Value::Array(def.tag("cache.taggable")), 0), "pool"),
        );
    }
}

pub fn testCacheTaggableTagAppliedToRedisAwareAppPool(t: &Case) {
    for config_file in APP_REDIS_TAG_AWARE_CONFIGS {
        let container = t.create_container_from_file(config_file);

        let def = definition(&container, "cache.app");

        assert!(def.has_tag("cache.taggable"));
        assert_same(
            "cache.app",
            at(&at(&Value::Array(def.tag("cache.taggable")), 0), "pool"),
        );
    }
}

pub fn testCachePoolInvalidateTagsCommandRegistered(t: &Case) {
    let container = t.create_container_from_file("cache");
    assert!(container.has_definition("console.command.cache_pool_invalidate_tags"));

    let locator = ServiceLocatorArgument::from_value(&argument(
        &definition(&container, "console.command.cache_pool_invalidate_tags"),
        0_i64,
    ))
    .expect("ServiceLocatorArgument");

    let iterator = locator
        .tagged_iterator_argument()
        .filter(IteratorArgument::is_tagged)
        .expect("TaggedIteratorArgument");

    assert_eq!(Some("cache.taggable".to_owned()), iterator.tag());
    assert_eq!(Some("pool".to_owned()), iterator.index_attribute());
    assert!(iterator.needs_indexes());
}

pub fn testCachePoolClearerIsRegisteredInDebugWithoutTheProfiler(t: &Case) {
    let container = t
        .create_container_from_file_with("serializer_mapping_without_attributes", debug_data(true));

    assert!(!container.has_definition("data_collector.cache"));
    assert!(container.has_definition("cache_pool_clearer.cache_warmer"));
}

pub fn testCachePoolClearerIsNotRegisteredWithoutDebug(t: &Case) {
    let container = t.create_container_from_file_with(
        "serializer_mapping_without_attributes",
        debug_data(false),
    );

    assert!(!container.has_definition("cache_pool_clearer.cache_warmer"));
}

pub fn testSessionCookieSecureAuto(t: &Case) {
    let container = t.create_container_from_file("session_cookie_secure_auto");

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
    .expect("ServiceLocatorArgument");
    assert_equals(
        expected,
        PhpArray::list(keys(&Value::Array(locator.values()))),
    );
}

pub fn testRobotsTagListenerIsRegisteredInDebugMode(_t: &Case) {
    let extension = || FrameworkExtension::new(platform());

    let mut container = create_container(&php_array!["kernel.debug" => true]);
    extension().load(&[], &mut container).unwrap();
    assert!(
        container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should be registered"
    );

    let definition = definition(&container, "disallow_search_engine_index_response_listener");
    assert!(
        definition.has_tag("kernel.event_subscriber"),
        "DisallowRobotsIndexingListener should have the correct tag"
    );

    let mut container = create_container(&php_array!["kernel.debug" => true]);
    extension()
        .load(
            &[php_array!["disallow_search_engine_index" => false].into()],
            &mut container,
        )
        .unwrap();
    assert!(
        !container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should not be registered when explicitly disabled"
    );

    let mut container = create_container(&php_array!["kernel.debug" => false]);
    extension().load(&[], &mut container).unwrap();
    assert!(
        !container.has("disallow_search_engine_index_response_listener"),
        "DisallowRobotsIndexingListener should NOT be registered"
    );
}

/// `HttpClientInterface::class`.
const HTTP_CLIENT_INTERFACE: &str = "Symfony\\Contracts\\HttpClient\\HttpClientInterface";

pub fn testHttpClientDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_default_options");
    assert!(
        container.has_definition("http_client.transport"),
        "->registerHttpClientConfiguration() loads http_client.xml"
    );

    let default_options = php_array![
        "headers" => php_array![],
        "resolve" => php_array![],
        "extra" => php_array![],
    ];
    assert_same(
        php_array![default_options, 4, 0],
        definition(&container, "http_client.transport").arguments(),
    );

    assert!(definition(&container, "http_client").has_tag("kernel.reset"));

    assert!(
        container.has_definition("foo"),
        "should have the \"foo\" service."
    );
    let definition = definition(&container, "foo");
    assert_eq!(Some(HTTP_CLIENT_INTERFACE.to_owned()), definition.class());
    assert!(definition.has_tag("http_client.client"));
}

pub fn testScopedHttpClientWithoutQueryOption(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    assert!(
        container.has_definition("foo"),
        "should have the \"foo\" service."
    );
    assert_eq!(
        Some(HTTP_CLIENT_INTERFACE.to_owned()),
        definition(&container, "foo").class()
    );
}

pub fn testHttpClientOverrideDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_override_default_options");

    let transport = definition(&container, "http_client.transport");
    assert_same(
        php_array!["foo" => "bar"],
        at(&argument(&transport, 0_i64), "headers"),
    );
    assert_same(
        php_array!["foo" => "bar"],
        at(&argument(&transport, 0_i64), "extra"),
    );
    assert_same(4, argument(&transport, 1_i64));
    assert_same(
        "http://example.com",
        argument(&definition(&container, "foo.scoping"), 1_i64),
    );

    let expected = php_array![
        "headers" => php_array!["bar" => "baz"],
        "extra" => php_array!["bar" => "baz"],
        "query" => php_array![],
        "resolve" => php_array![],
    ];
    assert_equals(
        expected,
        argument(&definition(&container, "foo.scoping"), 2_i64),
    );
}

/// `$definition->getDecoratedService()[0]`.
#[track_caller]
fn decorated_id(definition: &Definition) -> String {
    definition
        .decorated_service()
        .expect("decorated service")
        .id
}

/// `assertInstanceOf(Reference::class, $value)` and its id.
#[track_caller]
fn reference_id(value: &Value) -> String {
    Reference::from_value(value)
        .unwrap_or_else(|| panic!("{value:?} is not a Reference"))
        .id()
        .to_owned()
}

pub fn testCachingHttpClient(t: &Case) {
    if !class_exists("Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException") {
        assert_throws(
            t.try_create_container_from_file("http_client_caching", FromFile::default()),
            "LogicException",
            None,
        );
        return;
    }

    let container = t.create_container_from_file("http_client_caching");

    assert!(container.has_definition("http_client.caching"));
    let definition_ = definition(&container, "http_client.caching");
    assert_eq!(Some(CACHING_HTTP_CLIENT.to_owned()), definition_.class());
    assert_same("http_client", decorated_id(&definition_));
    let arguments = Value::Array(definition_.arguments());
    assert_eq!(5, count(&arguments));
    assert_same(".inner", reference_id(&at(&arguments, 0)));
    assert_same("foo", reference_id(&at(&arguments, 1)));
    assert_has_key("headers", &at(&arguments, 2));
    assert_same(
        php_array!["X-powered" => "PHP"],
        at(&at(&arguments, 2), "headers"),
    );
    assert_same(false, at(&arguments, 3));
    assert_same(2, at(&arguments, 4));

    assert!(container.has_definition("bar.caching"));
    let definition_ = definition(&container, "bar.caching");
    assert_eq!(Some(CACHING_HTTP_CLIENT.to_owned()), definition_.class());
    let arguments = Value::Array(definition_.arguments());
    assert_same(".inner", reference_id(&at(&arguments, 0)));
    assert_same("baz", reference_id(&at(&arguments, 1)));
    assert_same(php_array![], at(&arguments, 2));
    let scoped_client = definition(&container, "bar.scoping");

    assert_same(".inner", id_of(&argument(&scoped_client, 0_i64)));
    assert_same("bar", decorated_id(&scoped_client));
}

pub fn testHttpClientRetry(t: &Case) {
    let container = t.create_container_from_file("http_client_retry");

    let strategy = definition(&container, "http_client.retry_strategy");
    assert_same(
        php_array![0 => 429, 500 => php_array!["GET", "HEAD"]],
        argument(&strategy, 0_i64),
    );
    assert_same(100, argument(&strategy, 1_i64));
    assert_same(2, argument(&strategy, 2_i64));
    assert_same(0, argument(&strategy, 3_i64));
    assert_same(0.3, argument(&strategy, 4_i64));
    assert_same(
        2,
        argument(&definition(&container, "http_client.retryable"), 2_i64),
    );

    assert_eq!(
        Some("Symfony\\Component\\HttpClient\\RetryableHttpClient".to_owned()),
        definition(&container, "foo.retryable").class()
    );
    assert_same(
        4,
        argument(&definition(&container, "foo.retry_strategy"), 2_i64),
    );
}

pub fn testHttpClientWithQueryParameterKey(t: &Case) {
    let container = t.create_container_from_file("http_client_xml_key");

    let options = argument(&definition(&container, "foo.scoping"), 2_i64);
    assert_same(php_array!["key" => "foo"], at(&options, "query"));
    assert_same(php_array!["host" => "127.0.0.1"], at(&options, "resolve"));
}

pub fn testHttpClientFullDefaultOptions(t: &Case) {
    let container = t.create_container_from_file("http_client_full_default_options");

    let default_options = argument(&definition(&container, "http_client.transport"), 0_i64);

    assert_same(
        php_array!["X-powered" => "PHP"],
        at(&default_options, "headers"),
    );
    assert_same(2, at(&default_options, "max_redirects"));
    // (float) $defaultOptions['http_version']
    let http_version = at(&default_options, "http_version");
    let version = match &http_version {
        Value::Float(f) => *f,
        Value::Int(i) => f64::from(i32::try_from(*i).unwrap()),
        other => id_of(other).parse().expect("a numeric http_version"),
    };
    assert_eq!(2.0, version);
    assert_same(
        php_array!["localhost" => "127.0.0.1"],
        at(&default_options, "resolve"),
    );
    assert_same("proxy.org", at(&default_options, "proxy"));
    assert_same(3.5, at(&default_options, "timeout"));
    assert_same(10.1, at(&default_options, "max_duration"));
    assert_same("127.0.0.1", at(&default_options, "bindto"));
    assert_same(true, at(&default_options, "verify_peer"));
    assert_same(true, at(&default_options, "verify_host"));
    assert_same("/etc/ssl/cafile", at(&default_options, "cafile"));
    assert_same("/etc/ssl", at(&default_options, "capath"));
    assert_same("/etc/ssl/cert.pem", at(&default_options, "local_cert"));
    assert_same("/etc/ssl/private_key.pem", at(&default_options, "local_pk"));
    assert_same("password123456", at(&default_options, "passphrase"));
    assert_same(
        "RC4-SHA:TLS13-AES-128-GCM-SHA256",
        at(&default_options, "ciphers"),
    );
    assert_same(
        php_array![
            "pin-sha256" => php_array!["14s5erg62v1v8471g2revg48r7==", "jsda84hjtyd4821bgfesd215bsfg5412="],
            "md5" => "sdhtb481248721thbr=",
        ],
        at(&default_options, "peer_fingerprint"),
    );
    assert_same(
        php_array!["foo" => php_array!["bar" => "baz"]],
        at(&default_options, "extra"),
    );
}

pub fn testHttpClientRateLimiter(t: &Case) {
    const THROTTLING: &str = "Symfony\\Component\\HttpClient\\ThrottlingHttpClient";
    if !class_exists(THROTTLING) {
        assert_throws(
            t.try_create_container_from_file("http_client_rate_limiter", FromFile::default()),
            "LogicException",
            None,
        );
        return;
    }

    let container = t.create_container_from_file("http_client_rate_limiter");

    for (id, decorated, limiter) in [
        (
            "http_client.throttling",
            "http_client",
            "http_client.throttling.limiter",
        ),
        ("foo.throttling", "foo", "foo.throttling.limiter"),
    ] {
        assert!(container.has_definition(id));
        let definition = definition(&container, id);
        assert_eq!(Some(THROTTLING.to_owned()), definition.class());
        assert_same(decorated, decorated_id(&definition));
        let arguments = Value::Array(definition.arguments());
        assert_eq!(2, count(&arguments));
        assert_same(".inner", reference_id(&at(&arguments, 0)));
        assert_same(limiter, reference_id(&at(&arguments, 1)));
    }
}

pub fn testRateLimiterAttributeListener(t: &Case) {
    let container = t.create_container_from_file("http_client_rate_limiter");

    assert!(container.has_definition("rate_limiter.attribute_listener"));
    let definition = definition(&container, "rate_limiter.attribute_listener");
    assert_eq!(
        Some(
            "Symfony\\Component\\HttpKernel\\EventListener\\RateLimitAttributeListener".to_owned()
        ),
        definition.class()
    );
    assert!(definition.has_tag("kernel.event_subscriber"));
}

/// `provideMailer()`: config file, transports, recipients, allowed recipients.
fn provide_mailer() -> Vec<(&'static str, PhpArray, PhpArray, PhpArray)> {
    vec![
        (
            "mailer_with_dsn",
            php_array!["main" => "smtp://example.com"],
            php_array!["redirected@example.org"],
            php_array!["foobar@example\\.org"],
        ),
        (
            "mailer_with_transports",
            php_array![
                "transport1" => "smtp://example1.com",
                "transport2" => "smtp://example2.com",
            ],
            php_array!["redirected@example.org", "redirected1@example.org"],
            php_array!["foobar@example\\.org", ".*@example\\.com"],
        ),
    ]
}

pub fn testMailer(t: &Case) {
    for (config_file, expected_transports, expected_recipients, expected_allowed_recipients) in
        provide_mailer()
    {
        let container = t.create_container_from_file(config_file);

        assert!(container.has_alias("mailer"));
        assert!(container.has_definition("mailer.transports"));
        assert_same(
            expected_transports,
            argument(&definition(&container, "mailer.transports"), 0_i64),
        );
        assert!(container.has_alias("mailer.default_transport"));
        assert!(container.has_definition("mailer.envelope_listener"));
        let l = definition(&container, "mailer.envelope_listener");
        assert_same("sender@example.org", argument(&l, 0_i64));
        assert_same(expected_recipients, argument(&l, 1_i64));
        assert_same(expected_allowed_recipients, argument(&l, 2_i64));
        assert_equals(
            null_reference("messenger.default_bus"),
            argument(&definition(&container, "mailer.mailer"), 1_i64),
        );

        assert!(container.has_definition("mailer.message_listener"));
        let l = definition(&container, "mailer.message_listener");
        let h = inline(&argument(&l, 0_i64));
        assert_eq!(3, h.method_calls().len());
    }
}

pub fn testMailerWithDisabledMessageBus(t: &Case) {
    let container = t.create_container_from_file("mailer_with_disabled_message_bus");

    assert_same(
        Value::Null,
        argument(&definition(&container, "mailer.mailer"), 1_i64),
    );
}

pub fn testLoggerListenerRegistration(_t: &Case) {
    // provideLoggerListenerRegistration()
    let profiler = || php_array!["profiler" => php_array!["enabled" => true]];
    for service_id in [
        "mailer.message_logger_listener",
        "notifier.notification_logger_listener",
    ] {
        let mut profiler_and_test = profiler();
        profiler_and_test.insert("test", Value::Bool(true));
        for (extra_config, expected_registered, expected_gated) in [
            // Nothing consumes the retained messages, so the listener is dropped.
            (php_array![], false, false),
            // The profiler consumes them, but only while it is collecting.
            (profiler(), true, true),
            // The assertions read the listener directly, so it must always collect.
            (php_array!["test" => true], true, false),
            (profiler_and_test.clone(), true, false),
        ] {
            let container = create_container_from_closure(move |container| {
                let mut config = php_array![
                    "http_method_override" => false,
                    "handle_all_throwables" => true,
                    "php_errors" => php_array!["log" => true],
                    "secret" => "s3cr3t",
                    "mailer" => php_array!["dsn" => "smtp://null"],
                    "notifier" => php_array!["texter_transports" => php_array![
                        "twilio" => "twilio://ACCOUNT:TOKEN@default?from=FROM",
                    ]],
                ];
                for (key, value) in extra_config.iter() {
                    config.insert(key.clone(), value.clone());
                }
                container.load_from_extension("framework", Some(config))?;
                Ok(())
            });

            assert_eq!(
                expected_registered,
                container.has_definition(service_id),
                "{service_id}"
            );

            if !expected_registered {
                continue;
            }

            let arguments = Value::Array(definition(&container, service_id).arguments());

            if expected_gated {
                assert_equals(
                    null_reference("profiler.is_disabled_state_checker"),
                    at(&arguments, 0),
                );
            } else {
                assert_same(php_array![], arguments);
            }
        }
    }
}

pub fn testMailerWithSpecificMessageBus(t: &Case) {
    let container = t.create_container_from_file("mailer_with_specific_message_bus");

    assert_equals(
        reference("app.another_bus"),
        argument(&definition(&container, "mailer.mailer"), 1_i64),
    );
}

/// `$container->getDefinition($id)->getArgument(0)`, asserted to hold one
/// reference, and that reference's id.
#[track_caller]
fn transport_of(container: &ContainerBuilder, id: &str) -> String {
    let arguments = argument(&definition(container, id), 0_i64);
    reference_id(&at(&arguments, 0))
}

pub fn testHttpClientNoMock(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    let arguments = argument(&definition(&container, "foo"), 0_i64);

    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));
}

pub fn testHttpClientMockResponseFactory(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    assert!(container.has_definition(".http_client.mock_transport.my_factory"));
    assert!(container.has_definition(".http_client.mock_transport.my_other_factory"));

    // opted-out clients point at the undecorated real transport, renamed by the mock decoration
    assert_same(
        "http_client.transport.real",
        transport_of(&container, "notMocked"),
    );

    // "mocked" inherits the top-level factory, which decorates "http_client.transport" in place
    assert_same("http_client.transport", transport_of(&container, "mocked"));

    assert_same(
        ".http_client.mock_transport.my_other_factory",
        transport_of(&container, "mocked_custom_factory"),
    );
}

pub fn testHttpClientUseMockClientButOverrideInScopedClientsAndEnableFactories(t: &Case) {
    let container = t.create_container_from_file("http_client_mock");

    assert!(container.has_definition("http_client.mock_transport"));
    assert!(container.has_definition(".http_client.mock_transport.my_response_factory"));

    // opted-out clients point at the undecorated real transport, renamed by the mock decoration
    assert_same(
        "http_client.transport.real",
        transport_of(&container, "notMocked"),
    );

    // "mocked" inherits the top-level boolean factory, which decorates "http_client.transport" in place
    assert_same("http_client.transport", transport_of(&container, "mocked"));

    assert_same(
        ".http_client.mock_transport.my_response_factory",
        transport_of(&container, "mocked_with_factory"),
    );
}

/// The root client's transport checks and the mock's decoration.
#[track_caller]
fn assert_root_client_mocked(container: &ContainerBuilder, mock: &str) {
    let arguments = argument(&definition(container, "http_client"), 0_i64);
    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));

    let decorated_service = definition(container, mock)
        .decorated_service()
        .expect("decorated service");
    assert_same("http_client.transport", decorated_service.id);
    assert_eq!(
        Some("http_client.transport.real".to_owned()),
        decorated_service.renamed_id
    );
    assert_eq!(i64::MAX, decorated_service.priority);
}

pub fn testHttpClientRootClientMockedFromTopLevelFactory(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    // The root client keeps using "http_client.transport"; the mock decorates it in place so decorators
    // registered on "http_client.transport" are preserved.
    assert_root_client_mocked(&container, ".http_client.mock_transport.my_factory");
}

pub fn testHttpClientRootClientMockedFromBooleanTopLevel(t: &Case) {
    let container = t.create_container_from_file("http_client_mock");

    assert_root_client_mocked(&container, "http_client.mock_transport");
}

pub fn testHttpClientMockResponseFactoryKeepsTransportDecoratable(t: &Case) {
    let container = t.create_container_from_file("http_client_mock_response_factory");

    // "http_client" keeps using "http_client.transport", so decorators registered on it stay in the chain.
    assert_same(
        "http_client.transport",
        id_of(&at(
            &argument(&definition(&container, "http_client"), 0_i64),
            0,
        )),
    );

    // The mock is wired as the innermost decorator of "http_client.transport", not as its replacement, so
    // decorators registered with any priority keep wrapping it.
    let decorated_service = definition(&container, ".http_client.mock_transport.my_factory")
        .decorated_service()
        .expect("The mock transport must decorate \"http_client.transport\".");
    assert_same("http_client.transport", decorated_service.id);
    assert_eq!(i64::MAX, decorated_service.priority);
}

pub fn testHttpClientRootClientNotMockedByDefault(t: &Case) {
    let container = t.create_container_from_file("http_client_scoped_without_query_option");

    let arguments = argument(&definition(&container, "http_client"), 0_i64);
    assert_eq!(1, count(&arguments));
    assert_same("http_client.transport", reference_id(&at(&arguments, 0)));
}

pub fn testRegisterParameterCollectingBehaviorDescribingTags(t: &Case) {
    let default_tags: Vec<Value> = class_metadata(
        "Symfony\\Component\\DependencyInjection\\Compiler\\AddBehaviorDescribingTagsPass",
    )
    .and_then(|c| {
        c.constants
            .iter()
            .find(|(name, _)| name == "DEFAULT_TAGS")
            .map(|(_, value)| value.clone())
    })
    .and_then(|value| match value {
        Value::Array(tags) => Some(tags.iter().map(|(_, t)| t.clone()).collect()),
        _ => None,
    })
    .unwrap_or_default();

    if !default_tags.contains(&Value::from("proxy")) {
        // markTestSkipped('Requires symfony/dependency-injection registering "proxy" ...')
        return;
    }

    let mut container = t
        .try_create_container_from_file(
            "default_config",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    let tags = |tags: &[&str]| tags.iter().map(|t| (*t).to_owned()).collect();
    container
        .add_compiler_pass(
            Pass::new(AddBehaviorDescribingTagsPass::new(tags(&[
                "container.do_not_inline",
                "container.service_locator",
                "container.service_subscriber",
                "kernel.event_subscriber",
                "kernel.event_listener",
                "kernel.reset",
            ]))),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(AddBehaviorDescribingTagsPass::new(tags(&[
                "kernel.locale_aware",
            ]))),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(container.has_parameter("container.behavior_describing_tags"));
    let mut expected = default_tags;
    for tag in [
        "kernel.event_subscriber",
        "kernel.event_listener",
        "kernel.reset",
        "kernel.locale_aware",
    ] {
        expected.push(tag.into());
    }
    assert_equals(
        PhpArray::list(expected),
        parameter(&container, "container.behavior_describing_tags"),
    );
}

pub fn testNotifierWithoutMailer(t: &Case) {
    let container = t.create_container_from_file("notifier_without_mailer");

    assert!(!container.has_definition("notifier.channel.email"));
}

pub fn testNotifierWithoutMessenger(t: &Case) {
    let container = t.create_container_from_file("notifier_without_messenger");

    assert!(
        !definition(&container, "notifier.failed_message_listener")
            .has_tag("kernel.event_subscriber")
    );
}

/// `assertPathPackage()`.
#[track_caller]
fn assert_path_package(
    container: &ContainerBuilder,
    package: &Definition,
    base_path: &str,
    version: Option<&str>,
    format: &str,
) {
    assert_equals("assets.path_package", package.parent().unwrap_or_default());
    assert_equals(base_path, argument(package, 0_i64));
    assert_version_strategy(container, &argument(package, 1_i64), version, format);
}

/// `assertUrlPackage()`.
#[track_caller]
fn assert_url_package(
    container: &ContainerBuilder,
    package: &Definition,
    base_urls: PhpArray,
    version: Option<&str>,
    format: &str,
) {
    assert_equals("assets.url_package", package.parent().unwrap_or_default());
    assert_equals(base_urls, argument(package, 0_i64));
    assert_version_strategy(container, &argument(package, 1_i64), version, format);
}

/// `assertVersionStrategy()`.
#[track_caller]
fn assert_version_strategy(
    container: &ContainerBuilder,
    reference: &Value,
    version: Option<&str>,
    format: &str,
) {
    let id = reference_id(reference);
    let version_strategy = definition(container, &id);
    match version {
        None => assert_equals("assets.empty_version_strategy", id),
        Some(version) => {
            assert_equals(
                "assets.static_version_strategy",
                version_strategy.parent().unwrap_or_default(),
            );
            assert_equals(version, argument(&version_strategy, 0_i64));
            assert_equals(format, argument(&version_strategy, 1_i64));
        }
    }
}

pub fn testNotificationLoggerListenerIsResettable(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_method_override" => false,
                "handle_all_throwables" => true,
                "php_errors" => php_array!["log" => true],
                "secret" => "s3cr3t",
                "test" => true,
                "notifier" => php_array!["texter_transports" => php_array![
                    "twilio" => "twilio://ACCOUNT:TOKEN@default?from=FROM",
                ]],
            ]),
        )?;
        Ok(())
    });

    // Otherwise a worker keeps every notification it ever sent, and the
    // collector reports the ones from previous messages.
    assert_same(
        php_array![php_array!["method" => "reset"]],
        definition(&container, "notifier.notification_logger_listener").tag("kernel.reset"),
    );
}

pub fn testNotifierWithMailerAndMessenger(t: &Case) {
    let container = t.create_container_from_file("notifier");

    for id in [
        "notifier",
        "chatter",
        "texter",
        "notifier.channel.chat",
        "notifier.channel.email",
        "notifier.channel.sms",
        "notifier.channel_policy",
    ] {
        assert!(container.has_definition(id), "{id}");
    }
    assert!(
        definition(&container, "notifier.failed_message_listener")
            .has_tag("kernel.event_subscriber")
    );
}

pub fn testNotifierWithoutTransports(t: &Case) {
    let container = t.create_container_from_file("notifier_without_transports");

    assert!(container.has_definition("notifier"));
    assert!(!container.has_definition("chatter"));
    assert!(!container.has_alias("Symfony\\Component\\Notifier\\ChatterInterface"));
    assert!(!container.has_definition("texter"));
    assert!(!container.has_alias("Symfony\\Component\\Notifier\\TexterInterface"));
}

pub fn testIfNotifierTransportsAreKnownByFrameworkExtension(_t: &Case) {
    // markTestSkipped('This test can only run in fullstack test suites'):
    // there is no FullStack class outside the monorepo.
    assert!(!class_exists("Symfony\\Bundle\\FullStack"));
}

pub fn testLocaleSwitcherServiceRegistered(t: &Case) {
    if !class_exists("Symfony\\Component\\Translation\\LocaleSwitcher") {
        // markTestSkipped('LocaleSwitcher not available.')
        return;
    }

    let mut container = t
        .try_create_container_from_file(
            "full",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .add_compiler_pass(
            Pass::new(ResolveTaggedIteratorArgumentPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .unwrap();
    container.compile(false).unwrap();

    assert!(container.has("translation.locale_switcher"));

    let switcher_def = definition(&container, "translation.locale_switcher");

    assert_same("%kernel.default_locale%", argument(&switcher_def, 0_i64));
    let iterator = IteratorArgument::from_value(&argument(&switcher_def, 1_i64))
        .filter(IteratorArgument::is_tagged)
        .expect("TaggedIteratorArgument");
    assert_eq!(Some("kernel.locale_aware".to_owned()), iterator.tag());
    assert_equals(
        Value::from(Reference::with_behavior(
            "router.request_context",
            InvalidBehavior::Ignore,
        )),
        argument(&switcher_def, 2_i64),
    );

    let values = iterator.values();
    let mut locale_aware_services = values.iter().map(|(_, r)| reference_id(r));

    assert!(!locale_aware_services.any(|id| id == "translation.locale_switcher"));
}

/// A method call with its references written `'@'.$reference`.
fn call_with_named_references(call: &Value) -> Value {
    let Value::Array(args) = at(call, 1) else {
        return call.clone();
    };
    let args: PhpArray = args
        .iter()
        .map(|(k, arg)| {
            let arg = match Reference::from_value(arg) {
                Some(reference) => Value::from(format!("@{}", reference.id())),
                None => arg.clone(),
            };
            (k.clone(), arg)
        })
        .collect();
    php_array![at(call, 0), args, at(call, 2)].into()
}

/// `HtmlSanitizerInterface::class`.
const HTML_SANITIZER_INTERFACE: &str = "Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerInterface";

pub fn testHtmlSanitizer(t: &Case) {
    let container = t.create_container_from_file("html_sanitizer");

    // html_sanitizer service
    let sanitizer = definition(&container, "html_sanitizer.sanitizer.custom");
    assert_eq!(
        Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer".to_owned()),
        sanitizer.class()
    );
    let args = Value::Array(sanitizer.arguments());
    assert_eq!(1, count(&args));
    assert_same("html_sanitizer.config.custom", id_of(&at(&args, 0)));

    // config
    assert!(
        container.has_definition("html_sanitizer.config.custom"),
        "->registerHtmlSanitizerConfiguration() loads custom sanitizer"
    );
    let config = definition(&container, "html_sanitizer.config.custom");
    assert_eq!(
        Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig".to_owned()),
        config.class()
    );
    let calls = config.method_calls();
    assert_eq!(24, calls.len());

    // ['defaultAction', [HtmlSanitizerAction::Allow], true]: the case of
    // the enum (assertSame() of enum cases is identity of the case).
    let first = calls.get(&Key::Int(0)).cloned().unwrap_or(Value::Null);
    assert_same("defaultAction", at(&first, 0));
    assert_same(true, at(&first, 2));
    let action = format!("{:?}", at(&at(&first, 1), 0));
    assert!(
        action.contains("HtmlSanitizerAction") && action.contains("Allow"),
        "{action}"
    );

    let call = |name: &str, args: PhpArray| -> Value { php_array![name, args, true].into() };
    let expected = vec![
        call("allowSafeElements", php_array![]),
        call("allowStaticElements", php_array![]),
        call("allowElement", php_array!["iframe", "src"]),
        call(
            "allowElement",
            php_array!["custom-tag", php_array!["data-attr", "data-attr-1"]],
        ),
        call("allowElement", php_array!["custom-tag-2", "*"]),
        call("blockElement", php_array!["section"]),
        call("dropElement", php_array!["video"]),
        call("allowAttribute", php_array!["src", php_array!["iframe"]]),
        call("allowAttribute", php_array!["data-attr", "*"]),
        call(
            "dropAttribute",
            php_array!["data-attr", php_array!["custom-tag"]],
        ),
        call("dropAttribute", php_array!["data-attr-1", php_array![]]),
        call("dropAttribute", php_array!["data-attr-2", "*"]),
        call(
            "forceAttribute",
            php_array!["a", "rel", "noopener noreferrer"],
        ),
        call("forceAttribute", php_array!["h1", "class", "bp4-heading"]),
        call("forceHttpsUrls", php_array![true]),
        call(
            "allowLinkSchemes",
            php_array![php_array!["http", "https", "mailto"]],
        ),
        call("allowLinkHosts", php_array![php_array!["symfony.com"]]),
        call("allowRelativeLinks", php_array![true]),
        call(
            "allowMediaSchemes",
            php_array![php_array!["http", "https", "data"]],
        ),
        call("allowMediaHosts", php_array![php_array!["symfony.com"]]),
        call("allowRelativeMedias", php_array![true]),
        call(
            "withAttributeSanitizer",
            php_array!["@App\\Sanitizer\\CustomAttributeSanitizer"],
        ),
        call(
            "withoutAttributeSanitizer",
            php_array!["@App\\Sanitizer\\OtherCustomAttributeSanitizer"],
        ),
    ];
    // Convert references to their names for easier assertion
    let actual: Vec<Value> = calls
        .iter()
        .skip(1)
        .map(|(_, c)| call_with_named_references(c))
        .collect();
    assert_same(PhpArray::list(expected), PhpArray::list(actual));

    // Named alias
    assert_same(
        "html_sanitizer.sanitizer.all.sanitizer",
        container
            .get_alias(&format!("{HTML_SANITIZER_INTERFACE} $allSanitizer"))
            .unwrap()
            .id(),
    );
    assert!(!container.has_alias(&format!("{HTML_SANITIZER_INTERFACE} $default")));
}

pub fn testHtmlSanitizerDefaultNullAllowedLinkMediaHost(t: &Case) {
    let container =
        t.create_container_from_file("html_sanitizer_default_allowed_link_and_media_hosts");

    let calls: Vec<Value> = definition(&container, "html_sanitizer.config.custom_default")
        .method_calls()
        .iter()
        .map(|(_, c)| c.clone())
        .collect();
    for expected in [
        php_array!["allowLinkHosts", php_array![Value::Null], true],
        php_array!["allowRelativeLinks", php_array![false], true],
        php_array!["allowMediaHosts", php_array![Value::Null], true],
        php_array!["allowRelativeMedias", php_array![false], true],
    ] {
        let expected = Value::from(expected);
        assert!(
            calls.iter().any(|c| loose_equals(c, &expected)),
            "{expected:?} is not in {calls:?}"
        );
    }
}

pub fn testHtmlSanitizerDefaultConfig(t: &Case) {
    let container = t.create_container_from_file("html_sanitizer_default_config");

    // html_sanitizer service
    assert!(
        container.has_alias("html_sanitizer"),
        "->registerHtmlSanitizerConfiguration() loads default_config"
    );
    assert_same(
        "html_sanitizer.sanitizer.default",
        container.get_alias("html_sanitizer").unwrap().id(),
    );
    let sanitizer = definition(&container, "html_sanitizer.sanitizer.default");
    assert_eq!(
        Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizer".to_owned()),
        sanitizer.class()
    );
    let args = Value::Array(sanitizer.arguments());
    assert_eq!(1, count(&args));
    assert_same("html_sanitizer.config.default", id_of(&at(&args, 0)));

    // config
    assert!(
        container.has_definition("html_sanitizer.config.default"),
        "->registerHtmlSanitizerConfiguration() loads custom sanitizer"
    );
    let config = definition(&container, "html_sanitizer.config.default");
    assert_eq!(
        Some("Symfony\\Component\\HtmlSanitizer\\HtmlSanitizerConfig".to_owned()),
        config.class()
    );
    let calls = Value::Array(config.method_calls());
    assert_eq!(1, count(&calls));
    assert_same(
        php_array!["allowSafeElements", php_array![], true],
        at(&calls, 0),
    );

    // Named alias
    assert!(!container.has_alias(&format!("{HTML_SANITIZER_INTERFACE} $default")));

    // Default alias
    assert_same(
        "html_sanitizer",
        container.get_alias(HTML_SANITIZER_INTERFACE).unwrap().id(),
    );
}

/// The notifier services that get the message bus as argument 1.
const NOTIFIER_BUS_USERS: [&str; 5] = [
    "chatter",
    "texter",
    "notifier.channel.chat",
    "notifier.channel.email",
    "notifier.channel.sms",
];

pub fn testNotifierWithDisabledMessageBus(t: &Case) {
    let container = t.create_container_from_file("notifier_with_disabled_message_bus");

    for id in NOTIFIER_BUS_USERS {
        assert_same(Value::Null, argument(&definition(&container, id), 1_i64));
    }

    for (id, transports) in [
        ("notifier.channel.chat", "chatter.transports"),
        ("notifier.channel.email", "mailer.transports"),
        ("notifier.channel.sms", "texter.transports"),
        ("notifier.channel.push", "texter.transports"),
        ("notifier.channel.desktop", "texter.transports"),
    ] {
        assert_equals(
            reference(transports),
            argument(&definition(&container, id), 0_i64),
        );
    }
}

pub fn testNotifierWithSpecificMessageBus(t: &Case) {
    let container = t.create_container_from_file("notifier_with_specific_message_bus");

    for id in NOTIFIER_BUS_USERS {
        assert_equals(
            reference("app.another_bus"),
            argument(&definition(&container, id), 1_i64),
        );
    }
}

pub fn testTrustedProxiesWithPrivateRanges(t: &Case) {
    let container = t.create_container_from_file("trusted_proxies_private_ranges");

    assert_same(
        PhpArray::list(
            symfony_http_foundation::ip_utils::PRIVATE_RANGES
                .iter()
                .map(|s| Value::from(*s)),
        ),
        parameter(&container, "kernel.trusted_proxies"),
    );
}

/// `class_exists(WebhookController::class)`.
fn webhook_available() -> bool {
    class_exists("Symfony\\Component\\Webhook\\Controller\\WebhookController")
}

pub fn testWebhook(t: &Case) {
    if !webhook_available() {
        // markTestSkipped('Webhook not available.')
        return;
    }

    let container = t.create_container_from_file("webhook");

    assert!(container.has_alias(REQUEST_PARSER));
    assert_same(
        "webhook.request_parser",
        container.get_alias(REQUEST_PARSER).unwrap().id(),
    );
    assert_eq!(
        Some(REQUEST_PARSER.to_owned()),
        definition(&container, "webhook.request_parser").class()
    );

    assert!(!definition(&container, "webhook.transport").has_errors());
    assert_equals(
        "webhook.payload_serializer.serializer",
        id_of(&argument(
            &definition(&container, "webhook.body_configurator.json"),
            0_i64,
        )),
    );

    let headers = definition(&container, "webhook.headers_configurator");
    assert_same("Webhook-Event", argument(&headers, 0_i64));
    assert_same("Webhook-Id", argument(&headers, 1_i64));
    let signer = definition(&container, "webhook.signer");
    assert_same("sha256", argument(&signer, 0_i64));
    assert_same("Webhook-Signature", argument(&signer, 1_i64));
}

pub fn testWebhookRequestParserIsWiredWithTheConfiguredHeaderNames(_t: &Case) {
    if !webhook_available() {
        // markTestSkipped('Webhook not available.')
        return;
    }

    let container = create_container_from_closure(|container| {
        container.load_from_extension(
            "framework",
            Some(php_array![
                "http_client" => php_array!["enabled" => true],
                "webhook" => php_array![
                    "enabled" => true,
                    "signing_algorithm" => "sha512",
                    "signature_header_name" => "X-Signature",
                    "event_header_name" => "X-Event",
                    "id_header_name" => "X-Id",
                ],
            ]),
        )?;
        Ok(())
    });

    assert_same(
        php_array!["sha512", "X-Signature", "X-Event", "X-Id"],
        definition(&container, "webhook.request_parser").arguments(),
    );
}

pub fn testWebhookWithoutSerializer(t: &Case) {
    if !webhook_available() {
        // markTestSkipped('Webhook not available.')
        return;
    }

    let container = t.create_container_from_file("webhook_without_serializer");

    assert!(!definition(&container, "webhook.transport").has_errors());
    assert_equals(
        "webhook.payload_serializer.json",
        id_of(&argument(
            &definition(&container, "webhook.body_configurator.json"),
            0_i64,
        )),
    );
}

pub fn testAssetsPackageWithoutVersionKeepsTheBaseUrls(t: &Case) {
    let container = t.create_container_from_file("assets");

    let package = definition(&container, "assets._default_package_without_version");

    assert_eq!(Some("assets.url_package".to_owned()), package.parent());
    assert_same(
        php_array!["http://cdn.example.com"],
        argument(&package, 0_i64),
    );
    assert_equals(
        reference("assets.empty_version_strategy"),
        argument(&package, 1_i64),
    );
}

pub fn testAssetMapperWithoutAssets(t: &Case) {
    let container = t.create_container_from_file("asset_mapper_without_assets");

    assert!(container.has("asset_mapper"));
    assert_same(
        php_array![php_array!["method" => "reset", "on_invalid" => "ignore"]],
        definition(&container, "asset_mapper.cached_mapped_asset_factory").tag("kernel.reset"),
    );
    assert!(!container.has("asset_mapper.asset_package"));
    assert!(!container.has("assets.packages"));
    assert!(!container.has("assets._default_package"));
}

/// The framework config of the asset mapper tests.
fn asset_mapper_config(server: bool) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        "assets" => Value::Null,
        "asset_mapper" => php_array![
            "server" => server,
            "public_prefix" => "/assets_path/",
            "paths" => php_array!["assets/"],
        ],
    ]
}

pub fn testAssetMapperDevServerPrefix(_t: &Case) {
    // #[TestWith([true, '/assets_path/'])] #[TestWith([false, null])]
    for (server, expected_prefix) in [(true, Value::from("/assets_path/")), (false, Value::Null)] {
        let container = create_container_from_closure(move |container| {
            container.load_from_extension("framework", Some(asset_mapper_config(server)))?;
            Ok(())
        });

        assert_same(
            expected_prefix,
            argument(&definition(&container, "asset_mapper.asset_package"), 3_i64),
        );
    }
}

pub fn testAssetMapperAssetPackageSkipsTheVersionOfMappedAssets(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension("framework", Some(asset_mapper_config(false)))?;
        Ok(())
    });

    let definition = definition(&container, "asset_mapper.asset_package");

    assert_equals(
        null_reference("assets._default_package_without_version"),
        argument(&definition, 4_i64),
    );
    // unlike the dev server prefix, this one is passed whether the server runs or not
    assert_same("/assets_path/", argument(&definition, 5_i64));
}

pub fn testTranslatorDefaultPathContainingAPercentSign(_t: &Case) {
    // two percent signs are required: "%2Fother%" is what the parameter bag reads as a reference
    let tmp = std::env::temp_dir();
    let project_dir = format!(
        "{}/sf_fwb_my%2Fother%2Fbranch_{}",
        tmp.to_string_lossy(),
        std::process::id()
    );
    std::fs::create_dir_all(format!("{project_dir}/translations")).unwrap();
    std::fs::write(
        format!("{project_dir}/translations/messages.en.yaml"),
        "hello: Hello there\n",
    )
    .unwrap();

    let _remove = RemoveDir(project_dir.clone());

    let container = try_create_container_from_closure(
        |container| {
            container.load_from_extension(
                "framework",
                Some(php_array![
                    "http_method_override" => false,
                    "handle_all_throwables" => true,
                    "php_errors" => php_array!["log" => true],
                    "translator" => php_array!["default_path" => "%kernel.project_dir%/translations"],
                ]),
            )?;
            Ok(())
        },
        &php_array!["kernel.project_dir" => project_dir.replace('%', "%%")],
        true,
    )
    .unwrap();

    let options = argument(&definition(&container, "translator.default"), 4_i64);
    let Value::Array(en) = at(&at(&options, "resource_files"), "en") else {
        panic!("no en resource files");
    };
    let files: Vec<String> = en
        .iter()
        .map(|(_, f)| id_of(f).replace("%%", "%"))
        .collect();

    assert_contains(
        &format!("{project_dir}/translations/messages.en.yaml"),
        &files,
        "",
    );
}

/// `$container->getDefinition($container->getDefinition($factory)->getArgument(0))`.
#[track_caller]
fn store_of(container: &ContainerBuilder, factory: &str) -> Definition {
    assert!(container.has_definition(factory), "{factory}");
    definition(
        container,
        &id_of(&argument(&definition(container, factory), 0_i64)),
    )
}

const SEMAPHORE_STORE: &str = "Symfony\\Component\\Lock\\Store\\SemaphoreStore";
const FLOCK_STORE: &str = "Symfony\\Component\\Lock\\Store\\FlockStore";

pub fn testDefaultLock(t: &Case) {
    let container = t.create_container_from_file("lock");

    assert!(container.has_definition("lock.default.factory"));
    let store_id = id_of(&argument(
        &definition(&container, "lock.default.factory"),
        0_i64,
    ));
    let store_def = definition(&container, &store_id);

    if class_exists(SEMAPHORE_STORE) && platform().semaphore_supported {
        assert_same(".lock.semaphore.store", store_id);
        assert_eq!(Some(SEMAPHORE_STORE.to_owned()), store_def.class());
        assert_same("%kernel.project_dir%", argument(&store_def, 0_i64));
        assert!(store_def.has_tag("lock.store"));
        assert!(!definition(&container, ".lock.flock.store").has_tag("lock.store"));
    } else {
        assert_same(".lock.flock.store", store_id);
        assert_eq!(Some(FLOCK_STORE.to_owned()), store_def.class());
        assert!(store_def.has_tag("lock.store"));
        assert!(!definition(&container, ".lock.semaphore.store").has_tag("lock.store"));
    }
}

pub fn testNamedLocks(t: &Case) {
    let container = t.create_container_from_file("lock_named");

    let store_id = id_of(&argument(
        &definition(&container, "lock.foo.factory"),
        0_i64,
    ));
    let store_def = store_of(&container, "lock.foo.factory");
    assert_same(".lock.semaphore.store", store_id);
    assert_eq!(Some(SEMAPHORE_STORE.to_owned()), store_def.class());
    assert_same("%kernel.project_dir%", argument(&store_def, 0_i64));
    assert!(store_def.has_tag("lock.store"));

    let store_id = id_of(&argument(
        &definition(&container, "lock.bar.factory"),
        0_i64,
    ));
    let store_def = store_of(&container, "lock.bar.factory");
    assert_same(".lock.flock.store", store_id);
    assert_eq!(Some(FLOCK_STORE.to_owned()), store_def.class());
    assert!(store_def.has_tag("lock.store"));

    let store_def = store_of(&container, "lock.baz.factory");
    let Value::Array(stores) = argument(&store_def, 0_i64) else {
        panic!("Failed asserting that the stores are an array.");
    };
    let stores: Vec<String> = stores.iter().map(|(_, s)| id_of(s)).collect();
    assert_eq!(vec![".lock.semaphore.store", ".lock.flock.store"], stores);

    let store_def = store_of(&container, "lock.qux.factory");
    assert!(id_of(&argument(&store_def, 0_i64)).contains("REDIS_DSN"));

    for (factory, dsn) in [
        ("lock.corge.factory", "in-memory"),
        ("lock.grault.factory", "mysql:host=localhost;dbname=test"),
        ("lock.garply.factory", "null"),
    ] {
        assert_same(dsn, argument(&store_of(&container, factory), 0_i64));
    }
}

/// `createContainerFromFile($file, [], true, false)`, then compiled with
/// only `ResolveChildDefinitionsPass` as optimization pass.
#[track_caller]
fn create_with_resolved_children(t: &Case, file: &str) -> ContainerBuilder {
    let mut container = t
        .try_create_container_from_file(
            file,
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap();
    container
        .get_compiler_pass_config()
        .set_optimization_passes(vec![Pass::new(ResolveChildDefinitionsPass::new())]);
    container.compile(false).unwrap();
    container
}

pub fn testLockWithService(t: &Case) {
    let container = create_with_resolved_children(t, "lock_service");

    let store_def = store_of(&container, "lock.default.factory");
    assert_equals(reference("my_service"), argument(&store_def, 0_i64));
}

pub fn testLockWithServiceAndEnv(t: &Case) {
    let container = create_with_resolved_children(t, "lock_service_and_env");

    assert!(container.has_definition("lock.foo.factory"));
    let store_def = store_of(&container, "lock.bar.factory");

    let connection = argument(&store_def, 0_i64);
    assert_equals("my_service", reference_id(&connection));
}

pub fn testDefaultSemaphore(t: &Case) {
    let container = t.create_container_from_file("semaphore");

    let store_def = store_of(&container, "semaphore.default.factory");
    assert_same("redis://localhost", argument(&store_def, 0_i64));
}

pub fn testNamedSemaphores(t: &Case) {
    let container = t.create_container_from_file("semaphore_named");

    let store_def = store_of(&container, "semaphore.foo.factory");
    assert_same("redis://paas.com", argument(&store_def, 0_i64));

    let store_def = store_of(&container, "semaphore.qux.factory");
    assert!(id_of(&argument(&store_def, 0_i64)).contains("REDIS_DSN"));
}

pub fn testSemaphoreWithService(t: &Case) {
    let container = create_with_resolved_children(t, "semaphore_service");

    let store_def = store_of(&container, "semaphore.default.factory");
    assert_equals(reference("my_service"), argument(&store_def, 0_i64));
}

/// `[SemaphoreStoreFactory::class, 'createStore']`.
fn create_semaphore_store() -> Value {
    php_array![
        "Symfony\\Component\\Semaphore\\Store\\StoreFactory",
        "createStore"
    ]
    .into()
}

/// `class_exists(LockStore::class)`.
fn lock_store_available() -> bool {
    class_exists("Symfony\\Component\\Semaphore\\Store\\LockStore")
}

pub fn testSemaphoreWithLock(t: &Case) {
    if !lock_store_available() {
        // markTestSkipped('LockStore not available')
        return;
    }

    let container = t.create_container_from_file("semaphore_lock");

    let store_def = store_of(&container, "semaphore.default.factory");
    assert_same(create_semaphore_store(), store_def.factory());
    assert_equals(
        reference("lock.default.factory"),
        argument(&store_def, 0_i64),
    );
}

pub fn testSemaphoreWithNamedLock(t: &Case) {
    if !lock_store_available() {
        // markTestSkipped('LockStore not available')
        return;
    }

    let container = t.create_container_from_file("semaphore_lock_named");

    for (factory, lock) in [
        ("semaphore.default.factory", "lock.default.factory"),
        ("semaphore.bar.factory", "lock.foo.factory"),
    ] {
        let store_def = store_of(&container, factory);
        assert_same(create_semaphore_store(), store_def.factory());
        assert_equals(reference(lock), argument(&store_def, 0_i64));
    }
}

pub fn testJsonStreamerEnabled(t: &Case) {
    let container = t.create_container_from_file("json_streamer");
    assert!(container.has("json_streamer.stream_writer"));
}

pub fn testObjectMapperEnabled(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension("framework", Some(php_array![]))?;
        Ok(())
    });
    assert!(container.has("object_mapper"));
}

/// The framework config of the secrets tests.
fn secrets_config(decryption_env_var: &str) -> PhpArray {
    php_array![
        "secrets" => php_array![
            "enabled" => true,
            "vault_directory" => "%kernel.project_dir%/config/secrets/%kernel.environment%",
            "decryption_env_var" => decryption_env_var,
        ],
    ]
}

pub fn testSecretsDecryptionEnvVarWithDot(_t: &Case) {
    let container = create_container_from_closure(|container| {
        container.load_from_extension("framework", Some(secrets_config("dynamic.var")))?;
        Ok(())
    });
    assert!(container.has_definition("secrets.vault"));
}

pub fn testSecretsDecryptionEnvVarWithInvalidCharacters(_t: &Case) {
    assert_throws(
        try_create_container_from_closure(
            |container| {
                container.load_from_extension("framework", Some(secrets_config("invalid@var")))?;
                Ok(())
            },
            &PhpArray::new(),
            true,
        ),
        "InvalidArgumentException",
        Some(
            "Invalid value \"invalid@var\" set as \"decryption_env_var\": only \"word\" and dot characters are allowed.",
        ),
    );
}

pub fn testEventDispatcherService(t: &Case) {
    let mut container = create_container(&php_array![
        "kernel.charset" => "UTF-8",
        "kernel.secret" => "secret",
    ]);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    container
        .get_compiler_pass_config()
        .set_before_optimization_passes(vec![Pass::new(LoggerPass::new())]);
    let mut container = t.load_from_file(container, "default_config").unwrap();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("dispatcher", Reference::new("event_dispatcher"));
    container.compile(false).unwrap();
    let Some(Value::Object(service)) = container.get("foo", InvalidBehavior::Exception).unwrap()
    else {
        panic!("foo is not an object");
    };
    let dispatcher = service
        .properties()
        .get(&Key::from("dispatcher"))
        .cloned()
        .unwrap_or(Value::Null);
    let Value::Object(dispatcher) = dispatcher else {
        panic!("the dispatcher is not an object: {dispatcher:?}");
    };
    let class = dispatcher.class().to_owned();
    // assertInstanceOf(EventDispatcherInterface::class, ...): the class
    // or one of its ancestors implements the interface.
    let implements = |class: &str| {
        let mut current = class_metadata(class);
        while let Some(metadata) = current {
            if metadata
                .interfaces
                .iter()
                .any(|i| i == "Symfony\\Component\\EventDispatcher\\EventDispatcherInterface")
            {
                return true;
            }
            current = metadata.parent.as_deref().and_then(class_metadata);
        }
        false
    };
    assert!(
        dispatcher.instance_of("Symfony\\Component\\EventDispatcher\\EventDispatcherInterface")
            || implements(&class),
        "{class} is not an EventDispatcherInterface"
    );
}

/// `#[RequiresMethod(JsonPathCrawlerInterface::class, 'crawl')]` is not met:
/// symfony/json-path is not in the install, so PHPUnit skips the test.
fn json_path_missing() -> bool {
    !class_exists("Symfony\\Component\\JsonPath\\JsonPathCrawlerInterface")
}

pub fn testJsonPathEnabled(_t: &Case) {
    assert!(json_path_missing(), "the recorded run skipped this test");
}

pub fn testJsonPathFunctionAttributeAutoconfiguration(_t: &Case) {
    assert!(json_path_missing(), "the recorded run skipped this test");
}

pub fn testJsonPathFunctionMetadataIsCollectedOnCompilation(_t: &Case) {
    assert!(json_path_missing(), "the recorded run skipped this test");
}

/// A class name the tests compare.
const XML: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\XmlFileLoader";

/// A class name the tests compare.
const YAML: &str = "Symfony\\Component\\Serializer\\Mapping\\Loader\\YamlFileLoader";

/// A class name the tests compare.
const CACHING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";

/// A class name the tests compare.
const REQUEST_PARSER: &str = "Symfony\\Component\\Webhook\\Client\\RequestParser";

/// `(new Filesystem())->remove($dir)` in a `finally` block.
struct RemoveDir(String);

impl Drop for RemoveDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn testValidationService(t: &Case) {
    let container = t
        .try_create_container_from_file(
            "validation_attributes",
            FromFile {
                data: php_array!["kernel.charset" => "UTF-8"],
                reset_compiler_passes: false,
                ..FromFile::default()
            },
        )
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    let (_container, validator) = validator_of(container);
    assert!(
        validator.as_object().is_some_and(
            |o| o.instance_of("Symfony\\Component\\Validator\\Validator\\ValidatorInterface")
        ),
        "{validator:?}"
    );
}

/// `MockClock` as a service object: `now()`.
#[derive(Debug)]
struct MockClockObject(symfony_clock::MockClock);

impl php_value::PhpObject for MockClockObject {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Clock\\MockClock"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn methods(&self) -> Vec<String> {
        vec!["now".to_owned()]
    }

    fn call_method(
        &self,
        name: &str,
        _arguments: &[Value],
    ) -> Option<Result<Value, php_value::Thrown>> {
        name.eq_ignore_ascii_case("now")
            .then(|| Ok(Value::new_object(self.0.now().into_inner())))
    }
}

/// A compiled container shared as a booted kernel's is, so its services
/// can be created (the validator resolves closures through it).
type Shared = Arc<std::sync::Mutex<symfony_dependency_injection::ContainerBuilder>>;

/// `$container->get('validator.alias')`, with the shared container that
/// must outlive the validator.
fn validator_of(container: symfony_dependency_injection::ContainerBuilder) -> (Shared, Value) {
    let container = Arc::new(std::sync::Mutex::new(container));
    let validator = {
        let mut builder = container
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        builder.set_shared(Arc::downgrade(&container));
        builder
            .get("validator.alias", InvalidBehavior::Exception)
            .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
            .unwrap_or_default()
    };
    (container, validator)
}

pub fn testComparisonAndRangeValidatorsUseTheClock(t: &Case) {
    use symfony_validator::constraints::abstract_comparison::ComparisonOptions;
    use symfony_validator::constraints::comparisons::{GreaterThan, LessThan};
    use symfony_validator::constraints::range::{Range, RangeOptions};
    use symfony_validator::dependency_injection::validator_services::ValidatorObject;
    use symfony_validator::validator::Constraints;

    let mut container = t
        .try_create_container_from_file(
            "validation_attributes",
            FromFile {
                data: php_array!["kernel.charset" => "UTF-8"],
                reset_compiler_passes: false,
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));
    let mut classes = (*container.class_registry()).clone();
    classes.add_implementation(
        symfony_dependency_injection::class_metadata::ClassMetadata::class(
            "Symfony\\Component\\Clock\\MockClock",
        )
        .with_constructor(|arguments| {
            let now = arguments
                .get(&Key::Int(0))
                .and_then(Value::to_php_string)
                .map_or_else(|| "now".to_owned(), |s| s.to_string_lossy().into_owned());
            let clock = symfony_clock::MockClock::new(now.as_str(), None)
                .map_err(|e| symfony_dependency_injection::Error::logic(format!("{e:?}")))?;
            Ok(Value::new_object(MockClockObject(clock)))
        }),
    );
    container.set_class_registry(Arc::new(classes));
    container
        .register("clock", Some("Symfony\\Component\\Clock\\MockClock"))
        .unwrap()
        .set_arguments(php_array!["2020-01-01 12:00:00"]);
    container.compile(false).unwrap();

    let (_container, validator) = validator_of(container);
    let validator = ValidatorObject::validator_of(&validator).expect("a validator");
    let value = Value::new_object(php_date::DateTimeImmutable::new("2020-02-01", None).unwrap());
    let count = |constraint: symfony_validator::constraint::ConstraintRef| {
        validator
            .validate(&value, Some(Constraints::One(constraint)), None)
            .unwrap()
            .count()
    };

    assert_eq!(
        0,
        count(Arc::new(
            Range::new(RangeOptions {
                min: Value::from("+48 hours"),
                max: Value::from("+1 year"),
                ..RangeOptions::default()
            })
            .unwrap()
        ))
    );
    assert_eq!(
        0,
        count(Arc::new(
            GreaterThan::new(ComparisonOptions {
                value: Value::from("+48 hours"),
                ..ComparisonOptions::default()
            })
            .unwrap()
        ))
    );
    assert_eq!(
        0,
        count(Arc::new(
            LessThan::new(ComparisonOptions {
                value: Value::from("+1 year"),
                ..ComparisonOptions::default()
            })
            .unwrap()
        ))
    );
}

/// `Fixtures\Workflow\Validator\DefinitionValidator`.
const DEFINITION_VALIDATOR: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\DependencyInjection\\Fixtures\\Workflow\\Validator\\DefinitionValidator";

thread_local! {
    /// `DefinitionValidator::$called`: per thread, as each test runs on
    /// its own thread.
    static DEFINITION_VALIDATOR_CALLED: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// `class DefinitionValidator implements DefinitionValidatorInterface`.
struct DefinitionValidator;

impl symfony_workflow::validator::DefinitionValidatorInterface for DefinitionValidator {
    fn validate(
        &self,
        _definition: &symfony_workflow::Definition,
        _name: &str,
    ) -> symfony_workflow::Result<()> {
        DEFINITION_VALIDATOR_CALLED.set(true);
        Ok(())
    }
}

/// Gives the recorded `DefinitionValidator` fixture its constructor.
pub fn register_definition_validator(
    registry: &mut symfony_dependency_injection::class_metadata::ClassRegistry,
) {
    let Some(class) = registry.class(DEFINITION_VALIDATOR) else {
        return;
    };
    registry.add_class((*class).clone().with_constructor(|_| {
        Ok(
            symfony_workflow::dependency_injection::services::definition_validator_value(
                DEFINITION_VALIDATOR,
                Arc::new(DefinitionValidator),
            ),
        )
    }));
}

/// `$container->addCompilerPass(new WorkflowValidatorPass())`.
fn add_workflow_validator_pass(container: &mut ContainerBuilder) {
    container
        .add_compiler_pass(
            Pass::new(symfony_workflow::dependency_injection::WorkflowValidatorPass::new()),
            PassType::BeforeOptimization,
            0,
        )
        .expect("addCompilerPass");
}

#[expect(
    clippy::too_many_lines,
    reason = "one upstream test, kept in its order"
)]
pub fn testWorkflows(t: &Case) {
    DEFINITION_VALIDATOR_CALLED.set(false);

    let mut container = t
        .try_create_container_from_file(
            "workflows",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));
    add_workflow_validator_pass(&mut container);
    container
        .compile(false)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    assert!(
        container.has_definition("workflow.article"),
        "Workflow is registered as a service"
    );
    assert_eq!(
        Some("workflow.abstract".to_owned()),
        definition(&container, "workflow.article").parent()
    );

    let args = Value::Array(definition(&container, "workflow.article").arguments());
    assert_has_key("index_0", &args);
    assert_has_key("index_1", &args);
    assert_has_key("index_3", &args);
    assert_has_key("index_4", &args);
    assert!(
        at(&args, "index_4").is_null(),
        "Workflows has eventsToDispatch=null"
    );

    let tags = Value::Array(definition(&container, "workflow.article").tags());
    assert_has_key("workflow", &tags);
    assert_has_key("workflow.workflow", &tags);
    assert_same(
        php_array![php_array!["name" => "article"]],
        at(&tags, "workflow.workflow"),
    );
    assert_same("article", at(&at(&at(&tags, "workflow"), 0), "name"));
    assert_same(
        php_array![
            "title" => "article workflow",
            "description" => "workflow for articles",
        ],
        at(&at(&at(&tags, "workflow"), 0), "metadata"),
    );

    assert!(
        container.has_definition("workflow.article.definition"),
        "Workflow definition is registered as a service"
    );
    assert!(
        DEFINITION_VALIDATOR_CALLED.get(),
        "DefinitionValidator is called"
    );

    let workflow_definition = definition(&container, "workflow.article.definition");

    assert_same(
        php_array![
            "draft",
            "wait_for_journalist",
            "approved_by_journalist",
            "wait_for_spellchecker",
            "approved_by_spellchecker",
            "published",
        ],
        argument(&workflow_definition, 0_i64),
    );
    assert_eq!(4, count(&argument(&workflow_definition, 1_i64)));
    assert_same(php_array!["draft"], argument(&workflow_definition, 2_i64));
    let metadata_store_definition = definition(&container, "workflow.article.metadata_store");
    assert_eq!(
        Some("Symfony\\Component\\Workflow\\Metadata\\InMemoryMetadataStore".to_owned()),
        metadata_store_definition.class()
    );
    assert_same(
        php_array![
            "title" => "article workflow",
            "description" => "workflow for articles",
        ],
        argument(&metadata_store_definition, 0_i64),
    );

    assert!(
        container.has_definition("state_machine.pull_request"),
        "State machine is registered as a service"
    );
    assert_eq!(
        Some("state_machine.abstract".to_owned()),
        definition(&container, "state_machine.pull_request").parent()
    );
    assert!(
        container.has_definition("state_machine.pull_request.definition"),
        "State machine definition is registered as a service"
    );

    let tags = Value::Array(definition(&container, "state_machine.pull_request").tags());
    assert_has_key("workflow", &tags);
    assert_has_key("workflow.state_machine", &tags);
    assert_same(
        php_array![php_array!["name" => "pull_request"]],
        at(&tags, "workflow.state_machine"),
    );
    assert_same("pull_request", at(&at(&at(&tags, "workflow"), 0), "name"));
    assert_same(
        php_array!["title" => "workflow title"],
        at(&at(&at(&tags, "workflow"), 0), "metadata"),
    );

    let state_machine_definition = definition(&container, "state_machine.pull_request.definition");

    assert_same(
        php_array!["start", "coding", "travis", "review", "merged", "closed"],
        argument(&state_machine_definition, 0_i64),
    );
    assert_eq!(9, count(&argument(&state_machine_definition, 1_i64)));
    assert_same(
        php_array!["start"],
        argument(&state_machine_definition, 2_i64),
    );

    let metadata_store_reference = argument(&state_machine_definition, 3_i64);
    assert!(Reference::from_value(&metadata_store_reference).is_some());
    assert_eq!(
        "state_machine.pull_request.metadata_store",
        id_of(&metadata_store_reference)
    );

    let metadata_store_definition =
        definition(&container, "state_machine.pull_request.metadata_store");
    assert_eq!(
        Some("Symfony\\Component\\Workflow\\Metadata\\InMemoryMetadataStore".to_owned()),
        metadata_store_definition.class()
    );

    let workflow_metadata = argument(&metadata_store_definition, 0_i64);
    assert_same(php_array!["title" => "workflow title"], workflow_metadata);

    let places_metadata = argument(&metadata_store_definition, 1_i64);
    assert_has_key("start", &places_metadata);
    assert_same(
        php_array!["title" => "place start title"],
        at(&places_metadata, "start"),
    );

    let transitions_metadata = inline(&argument(&metadata_store_definition, 2_i64));
    assert_eq!(
        Some("SplObjectStorage".to_owned()),
        transitions_metadata.class()
    );
    let transitions_metadata_call = at(&Value::Array(transitions_metadata.method_calls()), 0);
    assert_same("offsetSet", at(&transitions_metadata_call, 0));
    let params = at(&transitions_metadata_call, 1);
    assert_eq!(2, count(&params));
    assert!(Reference::from_value(&at(&params, 0)).is_some());
    assert_eq!(
        ".state_machine.pull_request.transition.0",
        id_of(&at(&params, 0))
    );

    let service_marking_store_workflow_definition =
        definition(&container, "workflow.service_marking_store_workflow");
    let marking_store_ref = argument(&service_marking_store_workflow_definition, 1_i64);
    assert!(Reference::from_value(&marking_store_ref).is_some());
    assert_eq!("workflow_service", id_of(&marking_store_ref));

    assert!(
        container.has_definition("workflow.registry"),
        "Workflow registry is registered as a service"
    );
    let registry_definition = definition(&container, "workflow.registry");
    assert!(!registry_definition.method_calls().is_empty());
}

pub fn testWorkflowAreValidated(t: &Case) {
    let result = t
        .try_create_container_from_file(
            "workflow_not_valid",
            FromFile {
                compile: false,
                ..FromFile::default()
            },
        )
        .and_then(|mut container| {
            add_workflow_validator_pass(&mut container);
            container.compile(false)
        });
    assert_throws(
        result,
        "Symfony\\Component\\Workflow\\Exception\\InvalidDefinitionException",
        Some(
            "A transition from a place/state must have an unique name. Multiple transitions named \"go\" from place/state \"first\" were found on StateMachine \"my_workflow\".",
        ),
    );
}

/// `framework_base() + $config`: `http_method_override`,
/// `handle_all_throwables` and `php_errors` as upstream's tests set them.
fn framework_config(key: &str, value: PhpArray) -> PhpArray {
    php_array![
        "http_method_override" => false,
        "handle_all_throwables" => true,
        "php_errors" => php_array!["log" => true],
        key => value,
    ]
}

pub fn testSessionDefaultSavePathUsesShareDir(_t: &Case) {
    let container = try_create_container_from_closure(
        |container| {
            container.load_from_extension(
                "framework",
                Some(framework_config(
                    "session",
                    php_array!["handler_id" => "session.handler.native_file"],
                )),
            )?;
            Ok(())
        },
        &php_array!["kernel.cache_dir" => "/cache", "kernel.share_dir" => "/share"],
        true,
    )
    .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()));

    assert_same(
        "/share/sessions",
        parameter(&container, "session.save_path"),
    );
}

pub fn testPropertyInfoWithTypeInfoEnabled(t: &Case) {
    let container = t.create_container_from_file("property_info_with_type_info");

    assert_equals(
        php_array![
            "$stringTypeResolver" => reference("type_info.resolver.string"),
            "$typeContextFactory" => reference("type_info.type_context_factory"),
        ],
        Value::Array(definition(&container, "property_info.phpstan_extractor").arguments()),
    );
}

pub fn testSessionListenerInTestMode(_t: &Case) {
    let mut container = create_container(&PhpArray::new());
    FrameworkExtension::new(platform())
        .load(
            &[php_array![
                "test" => true,
                "session" => php_array!["storage_factory_id" => "session.storage.factory.mock_file"],
            ]
            .into()],
            &mut container,
        )
        .unwrap();

    assert_eq!(
        "test.session.listener",
        container.get_alias("session_listener").unwrap().id()
    );

    let listener = container.find_definition("session_listener").unwrap();
    let locator =
        ServiceLocatorArgument::from_value(&argument(&listener, 0_i64)).expect("a service locator");
    assert_equals(
        php_array![
            "session_factory",
            "logger",
            "session_collector",
            "request_stack",
        ],
        PhpArray::list(keys(&Value::Array(locator.values()))),
    );
    assert_same(
        php_array![php_array!["method" => "reset"]],
        Value::Array(listener.tag("kernel.reset")),
    );
}

/// `static function (string $method, string $url, array $options)`: the
/// `mock_response_factory` of the caching tests.
fn response_factory(respond: impl Fn(&Value, &PhpArray) -> Value + Send + Sync + 'static) -> Value {
    symfony_dependency_injection::closure::Closure::object(move |arguments: &[Value]| {
        let options = arguments[2].as_array().cloned().unwrap_or_default();
        Ok(respond(&arguments[1], &options))
    })
}

/// The compiled container of the caching tests: the `http_client` config,
/// the cache pool `pool` and the public aliases, with the mocked response
/// factory `respond`.
fn caching_container(
    config: PhpArray,
    pool: &str,
    aliases: &[(&str, &str)],
    respond: impl Fn(&Value, &PhpArray) -> Value + Send + Sync + 'static,
) -> Shared {
    let mut container =
        create_container(&php_array!["kernel.charset" => "UTF-8", "kernel.secret" => "secret"]);
    container.register_extension(Arc::new(FrameworkExtension::new(platform())));
    container
        .get_compiler_pass_config()
        .set_before_optimization_passes(vec![Pass::new(LoggerPass::new())]);
    container
        .load_from_extension("framework", Some(framework_config("http_client", config)))
        .unwrap();
    container
        .register("mock_response_factory", None)
        .unwrap()
        .set_synthetic(true);
    let adapter = Definition::new(
        Some("Symfony\\Component\\Cache\\Adapter\\ArrayAdapter"),
        PhpArray::new(),
    );
    container
        .register(
            pool,
            Some("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter"),
        )
        .unwrap()
        .set_arguments(php_array![adapter]);
    for (alias, id) in aliases {
        container.set_alias(alias, *id).unwrap().set_public(true);
    }
    container.compile(false).unwrap();
    container
        .set("mock_response_factory", Some(response_factory(respond)))
        .unwrap();
    let shared = Arc::new(std::sync::Mutex::new(container));
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .set_shared(Arc::downgrade(&shared));
    shared
}

/// `$container->get($id)`, an HTTP client.
fn http_client(container: &Shared, id: &str) -> SharedClient {
    let client = container
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(id, InvalidBehavior::Exception)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
        .unwrap();
    HttpClientObject::of(&client).expect("an HTTP client")
}

pub fn testHttpClientsSharingACachePoolHaveTheirOwnNamespaceInIt(_t: &Case) {
    let caching = || php_array!["cache_pool" => "shared.cache"];
    let tenant = |key: &str| {
        php_array![
            "base_uri" => "https://api.example.com/",
            "headers" => php_array!["X-Api-Key" => key],
            "caching" => caching(),
        ]
    };
    let request_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = Arc::clone(&request_count);
    let container = caching_container(
        php_array![
            "mock_response_factory" => "mock_response_factory",
            "default_options" => php_array!["caching" => caching()],
            "scoped_clients" => php_array![
                "tenant_a" => tenant("A"),
                "tenant_b" => tenant("B"),
                "App\\Client" => tenant("C"),
            ],
        ],
        "shared.cache",
        &[
            ("test.default", "http_client"),
            ("test.tenant_a", "tenant_a"),
            ("test.tenant_b", "tenant_b"),
            ("test.tenant_c", "App\\Client"),
        ],
        move |_, options| {
            counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let key = options
                .get(&Key::from("normalized_headers"))
                .and_then(Value::as_array)
                .and_then(|headers| headers.get(&Key::from("x-api-key")))
                .map_or_else(|| "nobody".to_owned(), |values| id_of(&at(values, 0)));
            let response: Arc<dyn ResponseInterface> = MockResponse::new(
                format!("invoices of {key}").as_str(),
                php_array!["response_headers" => php_array!["Cache-Control" => "max-age=60"]],
            );
            ResponseObject::value(MOCK_RESPONSE, response)
        },
    );

    for (expected, id, url) in [
        ("invoices of X-Api-Key: A", "test.tenant_a", "invoices"),
        ("invoices of X-Api-Key: B", "test.tenant_b", "invoices"),
        ("invoices of X-Api-Key: C", "test.tenant_c", "invoices"),
        (
            "invoices of nobody",
            "test.default",
            "https://api.example.com/invoices",
        ),
        ("invoices of X-Api-Key: A", "test.tenant_a", "invoices"),
        (
            "invoices of nobody",
            "test.default",
            "https://api.example.com/invoices",
        ),
    ] {
        let response = http_client(&container, id)
            .request("GET", url.as_bytes(), PhpArray::new())
            .unwrap();
        assert_eq!(
            expected,
            response.get_content(true).unwrap().to_string_lossy(),
            "{id}"
        );
    }
    assert_eq!(4, request_count.load(std::sync::atomic::Ordering::SeqCst));
}

pub fn testScopedHttpClientWithCachingSendsTheOptionsOfTheScopeOnlyToUrlsInTheScope(_t: &Case) {
    let requests: Arc<std::sync::Mutex<Vec<Value>>> = Arc::default();
    let log = Arc::clone(&requests);
    let container = caching_container(
        php_array![
            "mock_response_factory" => "mock_response_factory",
            "scoped_clients" => php_array![
                "foo" => php_array![
                    "base_uri" => "https://foo.example.com/api/",
                    "auth_basic" => "user:pass",
                    "headers" => php_array!["X-Api-Key" => "SECRET"],
                    "caching" => php_array!["cache_pool" => "foo.cache"],
                ],
            ],
        ],
        "foo.cache",
        &[("test.foo", "foo")],
        move |url, options| {
            let mut headers: Vec<String> = options
                .get(&Key::from("headers"))
                .and_then(Value::as_array)
                .map_or_default(|headers| headers.values().map(id_of).collect());
            headers.sort_unstable();
            let headers = PhpArray::list(headers.iter().map(|h| Value::from(h.as_str())));
            log.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(Value::Array(php_array![url.clone(), headers]));
            let response: Arc<dyn ResponseInterface> = MockResponse::new("", PhpArray::new());
            ResponseObject::value(MOCK_RESPONSE, response)
        },
    );

    let client = http_client(&container, "test.foo");
    for url in [
        "users",
        "https://foo.example.com/api/groups",
        "https://foo.example.com/admin",
        "https://evil.example.com/",
        "//evil.example.com/path",
    ] {
        client
            .request("GET", url.as_bytes(), PhpArray::new())
            .and_then(|response| response.get_status_code())
            .unwrap();
    }

    let scoped = || {
        php_array![
            "Accept: */*",
            "Authorization: Basic dXNlcjpwYXNz",
            "X-Api-Key: SECRET",
        ]
    };
    let plain = || php_array!["Accept: */*"];
    let requests = requests
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_same(
        php_array![
            php_array!["https://foo.example.com/api/users", scoped()],
            php_array!["https://foo.example.com/api/groups", scoped()],
            php_array!["https://foo.example.com/admin", plain()],
            php_array!["https://evil.example.com/", plain()],
            php_array!["https://evil.example.com/path", plain()],
        ],
        PhpArray::list(requests),
    );
}

pub fn testMailerHeadersFromEnvVars(_t: &Case) {
    let mut container = create_container_from_closure(|container| {
        container.set_parameter("env(MAILER_FROM)", "from@example.org")?;
        container.set_parameter(
            "env(MAILER_BCC)",
            "[\"bcc1@example.org\", \"bcc2@example.org\"]",
        )?;
        container.load_from_extension(
            "framework",
            Some(framework_config(
                "mailer",
                php_array![
                    "dsn" => "smtp://example.com",
                    "headers" => php_array![
                        "From" => "%env(MAILER_FROM)%",
                        "Bcc" => "%env(json:MAILER_BCC)%",
                    ],
                ],
            )),
        )?;
        Ok(())
    });

    let listener = definition(&container, "mailer.message_listener");
    let calls = inline(&argument(&listener, 0_i64)).method_calls();
    let mut headers = Headers::default();
    for call in calls.values() {
        assert_same("addHeader", at(call, 0));
        let arguments = container
            .resolve_env_placeholders(at(call, 1), &EnvFormat::Resolve, None)
            .unwrap();
        let argument = match at(&arguments, 1) {
            Value::Array(array) => HeaderArg::from(array.values().map(id_of).collect::<Vec<_>>()),
            value => HeaderArg::from(id_of(&value).as_str()),
        };
        headers
            .add_header(&id_of(&at(&arguments, 0)), argument)
            .unwrap();
    }

    let body = |name: &str| {
        String::from_utf8(headers.get(name).unwrap().get_body_as_string().unwrap()).unwrap()
    };
    assert_eq!("from@example.org", body("From"));
    assert_eq!("bcc1@example.org, bcc2@example.org", body("Bcc"));
}

pub fn testNamesWithDashes(t: &Case) {
    let container = t.create_container_from_file("names_with_dashes");

    assert_cache_pool_service_definition_is_created(
        &container,
        "cache.my-pool",
        "cache.adapter.array",
        30,
    );
    assert_same(
        "my-limiter",
        at(
            &argument(&definition(&container, "limiter.my-limiter"), 0_i64),
            "id",
        ),
    );
    assert_same(
        php_array!["allowSafeElements", php_array![], true],
        at(
            &method_calls(&container, "html_sanitizer.config.my-sanitizer"),
            0,
        ),
    );
    assert_same(
        php_array!["draft", "in-review"],
        argument(
            &definition(&container, "workflow.my-workflow.definition"),
            0_i64,
        ),
    );
    assert_same(
        "to-review",
        argument(
            &definition(&container, ".workflow.my-workflow.transition.0"),
            0_i64,
        ),
    );
}
