//! Tests/Dumper/PhpDumperTest.php at symfony/dependency-injection
//! v8.2.2: the tests of what a dumped container does. Names and
//! assertions are PHPUnit's.
//!
//! The owner's decision (December 16): the Rust emitter
//! (`symfony-di-emitter`'s `compile_container()`) replaces `PhpDumper`.
//! So `new PhpDumper($container)` and `$dumper->dump()` are
//! `Graph::from_container_builder()` and `compile_container()`, and the
//! container class a test `eval()`s is the one `build.rs` compiled from
//! the same builder (`src/scenarios.rs`), created with the fixture
//! classes. Assertions on the PHP text of the dump are left out (tests
//! with nothing else are n/a in the manifest).
//!
//! `putenv()` is a symfony-dotenv `Globals` of the test, which the
//! container's `EnvVarProcessor` reads. testAddServiceWithoutCompilation
//! uses an empty builder, not `containers/container9.php`: the dumper
//! refuses any uncompiled builder before it reads it. The container9
//! tests (and testOverrideServiceWhenUsingADumpedContainer, whose
//! `services9_compiled.php` is container9's dump) share one compiled
//! container9; a service's `setFile()` is left out by the emitter, as the
//! file's classes are in the class registry.
//!
//! Upstream: symfony/dependency-injection Tests/Dumper/PhpDumperTest.php

#![allow(non_snake_case, reason = "test names are PHPUnit's")]

use std::sync::{Arc, Mutex};

use php_dumper_fixture::classes::{
    CIRCULAR_SETTER_B, COMPILER_FOO, DEPENDENCY_CONTAINER, DEPENDENCY_CONTAINER_INTERFACE,
    EXPRESSION_SELF_REFERENCE, EXPRESSION_SELF_REFERENCE_STRATEGY, FOO_UNIT_ENUM,
    INLINE_ADAPTER_CONSUMER, LAZY_CLOSURE_CONSUMER, LISTENER_RESOLVER, LISTENER1, LISTENER2,
    MY_INLINE_SERVICE, failing_setup_attempts, reentrant_instance, registry,
    reset_failing_setup_attempts, reset_fails_once_configurator, reset_reentrant_factory,
    reset_tagged_iterator_service, tagged_iterator_service_constructed,
};
use php_dumper_fixture::scenarios::{self, builder, percent_spans_with_whitespace, public_alias};
use php_dumper_fixture::*;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use rstest::rstest;
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object::{
    ServiceObject, call_method, clone_object, initialize_lazy_object,
};
use symfony_dependency_injection::{
    Container, ContainerBuilder, Definition, EnvVarProcessor, Error, ErrorKind, InvalidBehavior,
    Reference, Result,
};
use symfony_deprecation_contracts::collect;
use symfony_di_emitter::{DumperParameters, Graph, Output, RuntimeConfig, compile_container};
use symfony_dotenv::Globals;
use symfony_expression_language::Expression;

const FIXTURES_NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";

/// `$dumper->dump()`: the builder read and compiled to Rust, or the
/// dumper's message.
fn dump(container: &ContainerBuilder) -> std::result::Result<Output, String> {
    Graph::from_container_builder(container, &DumperParameters::from_seed(b"test"))
        .and_then(|graph| compile_container(&graph, &RuntimeConfig::default()))
        .map_err(|e| e.message)
}

/// `$container->get($id)`.
fn get(container: &Container, id: &str) -> Result<Value> {
    Ok(container
        .get(id, InvalidBehavior::Exception)?
        .unwrap_or_default())
}

/// `$value instanceof $class`.
fn object_is(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class() == class || o.instance_of(class))
}

/// `$object->$name`.
fn property(object: &Value, name: &str) -> Value {
    object
        .as_object()
        .and_then(|o| o.properties().get(&name.into()).cloned())
        .unwrap_or_default()
}

/// A PHP list of strings.
fn strings(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testAddService() {
    // The first half compares the PHP text of services9_compiled.php.
    let mut container = builder();
    container
        .register("foo", Some("FooClass"))
        .unwrap()
        .add_argument(StdClass::object(PhpArray::new()))
        .set_public(true);
    container.compile(false).unwrap();
    assert_eq!(
        Err(
            "Unable to dump a service container if a parameter is an object or a resource, got \"stdClass\"."
                .to_owned()
        ),
        dump(&container).map(|_| ()),
        "->dump() throws a RuntimeException if the container to be dumped has reference to objects or resources"
    );
}

#[test]
fn testAddServiceWithoutCompilation() {
    assert_eq!(
        Err("Cannot dump an uncompiled container.".to_owned()),
        dump(&builder()).map(|_| ())
    );
}

#[rstest]
#[case::empty_class(&["", "method"])]
#[case::empty_method(&["class", ""])]
#[case::dots_class(&["...", "method"])]
#[case::dots_method(&["class", "..."])]
fn testInvalidFactories(#[case] factory: &[&str]) {
    let mut container = builder();
    let definition = Definition::new(Some("stdClass"), PhpArray::new());
    definition.set_public(true);
    definition.set_factory(strings(factory));
    container.set_definition("bar", definition).unwrap();
    container.compile(false).unwrap();
    let message = dump(&container).map(|_| ()).unwrap_err();
    assert!(message.contains("Cannot dump definition"), "{message}");
}

#[test]
fn testFrozenContainerWithoutAliases() {
    let container = frozen_no_aliases::container(registry()).unwrap();
    assert!(!container.has("foo"));
}

#[test]
fn testParameterWithMixedCase() {
    let container = parameter_with_mixed_case::container(registry()).unwrap();
    assert_eq!(Value::from("bar"), container.get_parameter("Foo").unwrap());
    assert_eq!(Value::from("foo"), container.get_parameter("BAR").unwrap());
}

#[test]
fn testDotPrefixedParametersAreNotAccessibleInDumpedContainer() {
    let dumped = dot_prefixed::container(registry()).unwrap();
    assert!(dumped.has_parameter("regular_param"));
    assert_eq!(
        Value::from("public_value"),
        dumped.get_parameter("regular_param").unwrap()
    );
    assert!(!dumped.has_parameter(".build_param"));
    let e = dumped.get_parameter(".build_param").unwrap_err();
    assert!(e.is(&ErrorKind::ParameterNotFound), "{e}");
}

#[test]
fn testUnusedEnvParameter() {
    let mut container = builder();
    container.get_parameter("env(FOO)").unwrap();
    container.compile(false).unwrap();
    assert_eq!(
        Err(
            "Environment variables \"FOO\" are never used. Please, check your container's configuration."
                .to_owned()
        ),
        dump(&container).map(|_| ())
    );
}

#[test]
fn testDumpedBase64EnvParameters() {
    let container = base64_parameters::container(registry()).unwrap();
    assert_eq!(
        Value::from("world"),
        container.get_parameter("hello").unwrap()
    );
}

#[test]
fn testDumpedCsvEnvParameters() {
    let container = csv_parameters::container(registry()).unwrap();
    assert_eq!(
        strings(&["foo", "bar"]),
        container.get_parameter("hello").unwrap()
    );
}

#[test]
fn testDumpedDefaultEnvParameters() {
    let container = default_parameters::container(registry()).unwrap();
    assert_eq!(
        Value::from("baz"),
        container.get_parameter("hello").unwrap()
    );
    assert_eq!(
        Value::from("foobaz"),
        container.get_parameter("hello-bar").unwrap()
    );
}

#[test]
fn testDumpedJsonEnvParameters() {
    // putenv('foobar="hello"') names a variable the container does not read.
    let container = json_parameters::container(registry()).unwrap();
    assert_eq!(
        strings(&["foo", "bar"]),
        container.get_parameter("hello").unwrap()
    );
    assert_eq!(Value::Null, container.get_parameter("hello-bar").unwrap());
}

#[test]
fn testDumpedQueryEnvParameters() {
    let container = query_string_parameters::container(registry()).unwrap();
    assert_eq!(
        Value::Array(php_array!["foo" => "bar", "baz" => php_array!["qux"]]),
        container.get_parameter("hello").unwrap()
    );
}

#[test]
fn testDumpedUrlEnvParameters() {
    let container = url_parameters::container(registry()).unwrap();
    assert_eq!(
        Value::Array(php_array![
            "scheme" => "postgres",
            "host" => "localhost",
            "port" => 5432,
            "user" => "user",
            "path" => "database",
            "query" => "sslmode=disable",
            "pass" => Value::Null,
            "fragment" => Value::Null,
        ]),
        container.get_parameter("hello").unwrap()
    );
}

#[test]
fn testCustomEnvParameters() {
    let container = rot13_parameters::container(registry()).unwrap();
    assert_eq!(
        Value::from("world"),
        container.get_parameter("hello").unwrap()
    );
}

#[test]
fn testResolvedBase64EnvParameters() {
    let mut container = builder();
    container.set_parameter("env(foo)", "d29ybGQ=").unwrap();
    container
        .set_parameter("hello", "%env(base64:foo)%")
        .unwrap();
    container.compile(true).unwrap();
    assert_eq!(
        &php_array!["env(foo)" => "d29ybGQ=", "hello" => "world"],
        container.get_parameter_bag().all()
    );
}

#[test]
fn testFileEnvProcessor() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php_dumper_test.rs");
    let mut container = builder();
    container.set_parameter("env(foo)", file).unwrap();
    container
        .set_parameter("random", "%env(file:foo)%")
        .unwrap();
    container.compile(true).unwrap();
    assert_eq!(
        Value::String(PhpString::from(std::fs::read(file).unwrap())),
        container.get_parameter("random").unwrap()
    );
}

#[test]
fn testCircularDynamicEnv() {
    let container = circular_dynamic_env::container(registry()).unwrap();
    let mut globals = Globals::new();
    globals.putenv(b"DUMMY_ENV_VAR=%foo%");
    let globals = Arc::new(Mutex::new(globals));
    container.set_default_env_var_processor(Arc::new(move |c: &Container| {
        let this = c.downgrade().upgrade().expect("the container is alive");
        Arc::new(EnvVarProcessor::new(this, None).with_globals(globals.clone()))
    }));
    let e = container.get_parameter("bar").unwrap_err();
    assert!(e.is(&ErrorKind::ParameterCircularReference), "{e}");
    assert_eq!(
        "Circular reference detected for parameter \"env(resolve:DUMMY_ENV_VAR)\" (\"env(resolve:DUMMY_ENV_VAR)\" > \"env(resolve:DUMMY_ENV_VAR)\").",
        e.message()
    );
}

/// `Bar` and `EnvAutowireWithMissingArgument` (`autowiring_classes.php`).
fn env_classes(container: &mut ContainerBuilder) {
    let mut registry = ClassRegistry::new();
    php_dumper_fixture::classes::register(&mut registry);
    registry.add_class(
        ClassMetadata::class(&format!("{FIXTURES_NS}Bar")).with_method(
            MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("quz", None).with_default(Value::Null),
            ]),
        ),
    );
    let mut env = ParameterMetadata::new("env", Some("string"));
    env.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php_array!["env" => "SOME_ENV"],
    });
    registry.add_class(
        ClassMetadata::class(&format!("{FIXTURES_NS}EnvAutowireWithMissingArgument")).with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![env, ParameterMetadata::new("missing", Some("string"))]),
        ),
    );
    container.set_class_registry(Arc::new(registry));
}

#[test]
fn testEnvInAbstractDefinitionIsIgnoredWhenDefinitionIsRemoved() {
    let mut container = ContainerBuilder::new();
    env_classes(&mut container);
    container
        .register("abstract_service", Some(&format!("{FIXTURES_NS}Bar")))
        .unwrap()
        .set_abstract(true)
        .set_argument("$quz", "%env(FOO)%");
    container.compile(false).unwrap();

    dump(&container).unwrap();

    assert!(
        container
            .get_env_counters()
            .get("FOO")
            .copied()
            .unwrap_or(0)
            > 0
    );
}

#[test]
fn testEnvUsedByRemovedAutowiredServiceIsNotReportedAsNeverUsed() {
    let mut container = ContainerBuilder::new();
    env_classes(&mut container);
    container
        .register(
            "foo",
            Some(&format!("{FIXTURES_NS}EnvAutowireWithMissingArgument")),
        )
        .unwrap()
        .set_autowired(true);
    container.compile(false).unwrap();

    dump(&container).unwrap();

    assert!(
        container
            .get_env_counters()
            .get("SOME_ENV")
            .copied()
            .unwrap_or(0)
            > 0
    );
}

/// `containers/container_deprecated_parameters.php`, compiled: its
/// deprecations.
fn compile_deprecated_parameters() -> Result<(ContainerBuilder, Vec<String>)> {
    let mut container = builder();
    container.set_parameter("foo_class", "FooClass\\Foo")?;
    container.deprecate_parameter("foo_class", "symfony/test", "6.3", None)?;
    container
        .register("foo", Some("%foo_class%"))?
        .set_public(true);

    let (result, deprecations) = collect(|| container.compile(false));
    result?;
    let messages = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    Ok((container, messages))
}

const DEPRECATED_FOO_CLASS: &str =
    "Since symfony/test 6.3: The parameter \"foo_class\" is deprecated.";

#[test]
fn testDeprecatedParameters() {
    let (container, messages) = compile_deprecated_parameters().unwrap();
    assert!(
        messages.contains(&DEPRECATED_FOO_CLASS.to_owned()),
        "{messages:?}"
    );
    dump(&container).unwrap();
}

#[test]
fn testDeprecatedParametersAsFiles() {
    // The `as_files` dump differs from the other only in its PHP text.
    let (container, messages) = compile_deprecated_parameters().unwrap();
    assert!(
        messages.contains(&DEPRECATED_FOO_CLASS.to_owned()),
        "{messages:?}"
    );
    dump(&container).unwrap();
}

#[test]
fn testDumpServiceWithAbstractArgument() {
    let class = format!("{FIXTURES_NS}FooWithAbstractArgument");
    let mut registry = ClassRegistry::new();
    php_dumper_fixture::classes::register(&mut registry);
    registry.add_class(ClassMetadata::class(&class).with_method(
        MethodMetadata::public("__construct").with_parameters(vec![
            ParameterMetadata::new("baz", Some("string")),
            ParameterMetadata::new("bar", Some("string")),
        ]),
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register(&class, Some(&class))
        .unwrap()
        .set_argument(
            "$baz",
            symfony_dependency_injection::argument::AbstractArgument::new(
                "should be defined by Pass",
            ),
        )
        .set_argument("$bar", "test")
        .set_public(true);
    container.compile(false).unwrap();

    assert_eq!(
        Err("Argument \"$baz\" of service \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooWithAbstractArgument\" is abstract: should be defined by Pass.".to_owned()),
        dump(&container).map(|_| ())
    );
}

#[test]
fn testDumpHandlesLiteralClassWithRootNamespace() {
    let container = literal_class_with_root_namespace::container(registry()).unwrap();
    assert!(
        get(&container, "foo")
            .unwrap()
            .as_object()
            .is_some_and(|o| o.class() == "stdClass")
    );
}

#[test]
fn testDumpHandlesObjectClassNames() {
    let container = object_class_name::container(registry()).unwrap();
    assert!(
        get(&container, "bar")
            .unwrap()
            .as_object()
            .is_some_and(|o| o.class() == "stdClass")
    );
}

#[test]
fn testScalarService() {
    let container = scalar_service::container(registry()).unwrap();
    assert_eq!(
        Value::from("some value"),
        property(&get(&container, "bar").unwrap(), "foo")
    );
}

#[test]
fn testPrivateWithIgnoreOnInvalidReference() {
    let container = private_with_ignore_on_invalid_reference::container(registry()).unwrap();
    let bar = get(&container, "bar").unwrap();
    let baz = call_method(&bar, "getBaz", &[]).unwrap();
    assert!(
        baz.as_object().is_some_and(|o| o.class() == "BazClass"),
        "{baz:?}"
    );
}

#[test]
fn testSyntheticServiceWithNullOnInvalidReference() {
    let container = synthetic_null_on_invalid::container(registry()).unwrap();

    // Without the synthetic service being set, bar is created with synth=null.
    let bar = get(&container, "bar").unwrap();
    assert_eq!(Value::Null, property(&bar, "synth"));

    // After setting the synthetic service, it is injected.
    let service = ServiceObject::new("stdClass")
        .with_property("test", Value::Int(123))
        .into_value();
    container
        .set("synthetic_service", Some(service.clone()))
        .unwrap();
    let bar2 = get(&container, "bar").unwrap();
    assert!(property(&bar2, "synth").identical(&service));
    assert_eq!(Value::Int(123), property(&property(&bar2, "synth"), "test"));
}

#[test]
fn testAliasCanBeFoundInTheDumpedContainerWhenBothTheAliasAndTheServiceArePublic() -> Result<()> {
    let container = public_alias()?;

    // Bar is found in the compiled container.
    assert!(container.get_service_ids().contains(&"bar".to_owned()));

    let container = public_alias::container(registry())?;

    // Bar is still found in the dumped container.
    assert!(container.get_service_ids().contains(&"bar".to_owned()));
    Ok(())
}

/// `$container->get($id)`, with the deprecations it triggers.
fn get_with_deprecations(container: &Container, id: &str) -> Result<(Value, Vec<String>)> {
    let (service, deprecations) = collect(|| get(container, id));
    let messages = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    Ok((service?, messages))
}

#[test]
fn testDirectlyAccessingDeprecatedPublicService() {
    let container = directly_accessing_deprecated_public_service::container(registry()).unwrap();
    let (_, messages) = get_with_deprecations(&container, "bar").unwrap();
    assert_eq!(
        vec![
            "Since foo/bar 3.8: Accessing the \"bar\" service directly from the container is deprecated, use dependency injection instead."
                .to_owned()
        ],
        messages
    );
}

#[test]
fn testReferencingDeprecatedPublicService() {
    let container = referencing_deprecated_public_service::container(registry()).unwrap();
    // No deprecation should be triggered.
    let (_, messages) = get_with_deprecations(&container, "bar_user").unwrap();
    assert_eq!(Vec::<String>::new(), messages);
}

#[test]
fn testDeprecatedAliasWithUnsupportedCharacters() {
    // The docblock assertion checks the PHP text of the dump.
    let container = deprecated_alias_with_unsupported_characters::container(registry()).unwrap();
    assert!(container.has("foo*/alias"));
}

#[test]
fn testInitializePropertiesBeforeMethodCalls() {
    let container = properties_before_method_calls::container(registry()).unwrap();
    let bar = get(&container, "bar").unwrap();
    assert_eq!(
        Value::Bool(true),
        call_method(&bar, "callPassed", &[]).unwrap(),
        "->dump() initializes properties before method calls"
    );
}

#[test]
fn testDeepServiceGraph() {
    let container = deep_graph::container(registry()).unwrap();
    let foo = get(&container, "foo").unwrap();
    assert!(
        foo.as_object()
            .is_some_and(|o| o.class() == php_dumper_fixture::classes::FOO_FOR_DEEP_GRAPH)
    );
    // assertEquals((object) ['p2' => (object) ['p3' => (object) []]], $foo->bClone)
    let b_clone = property(&foo, "bClone");
    let p2 = property(&b_clone, "p2");
    let p3 = property(&p2, "p3");
    for (object, properties) in [(&b_clone, 1), (&p2, 1), (&p3, 0)] {
        let object = object.as_object().unwrap();
        assert_eq!("stdClass", object.class());
        assert_eq!(properties, object.properties().len());
    }
}

/// `$container->get($id)`'s `\RuntimeException` message, or `null`.
fn runtime_error(container: &Container, id: &str) -> Option<String> {
    match get(container, id) {
        Err(e) if e.is(&ErrorKind::Runtime) => Some(e.message()),
        _ => None,
    }
}

#[test]
fn testDumpedContainerEvictsCircularServicesOnFailure() {
    reset_fails_once_configurator();
    let dumped_container = evict_circular::container(registry()).unwrap();

    assert_eq!(
        Some("First attempt fails.".to_owned()),
        runtime_error(&dumped_container, "a"),
        "->get() should throw when configuring a service of the circular graph fails"
    );

    assert!(!dumped_container.initialized("a"));
    assert!(!dumped_container.initialized("b"));

    let a = get(&dumped_container, "a").unwrap();
    let b = property(&a, "b");
    assert!(
        b.as_object()
            .is_some_and(|o| o.class() == CIRCULAR_SETTER_B)
    );
    assert!(property(&b, "a").identical(&a));
}

#[test]
fn testDumpedContainerEvictsPrivateSharedServiceOnFailure() {
    reset_failing_setup_attempts();
    let dumped_container = evict_private::container(registry()).unwrap();

    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "consumer1"),
        "->get() should throw when building a private dependency fails"
    );
    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "consumer1"),
        "->get() should throw again instead of returning a partially-configured service"
    );
    assert_eq!(2, failing_setup_attempts());
}

#[test]
fn testDumpedContainerEvictsSharedServiceOnConfiguratorFailure() {
    reset_failing_setup_attempts();
    let dumped_container = evict_configurator::container(registry()).unwrap();

    assert_eq!(
        Some("Configuration failed.".to_owned()),
        runtime_error(&dumped_container, "foo"),
        "->get() should throw when the configurator fails"
    );
    assert_eq!(
        Some("Configuration failed.".to_owned()),
        runtime_error(&dumped_container, "foo"),
        "->get() should throw again instead of returning a partially-configured service"
    );
    assert_eq!(2, failing_setup_attempts());
}

#[test]
fn testDumpedContainerEvictsSharedServiceOnPropertyTypeError() {
    let dumped_container = evict_property_type_error::container(registry()).unwrap();

    let first = get(&dumped_container, "foo").err();
    assert_eq!(
        Some("TypeError"),
        first.as_ref().map(Error::class).as_deref(),
        "->get() should throw when injecting a property fails"
    );
    let second = get(&dumped_container, "foo").err();
    assert_eq!(
        Some("TypeError"),
        second.as_ref().map(Error::class).as_deref(),
        "->get() should throw again instead of returning a partially-configured service"
    );
}

#[test]
fn testDumpedContainerEvictsSharedServiceOnMethodCallFailure() {
    reset_failing_setup_attempts();
    let dumped_container = evict_method_call::container(registry()).unwrap();

    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "foo"),
        "->get() should throw when a method call fails"
    );
    assert!(!dumped_container.initialized("foo"));
    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "foo"),
        "->get() should throw again instead of returning a partially-configured service"
    );
    assert_eq!(2, failing_setup_attempts());
}

#[test]
fn testDumpedContainerEvictsWitherServiceOnSetupFailure() {
    let dumped_container = evict_wither::container(registry()).unwrap();

    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "wither"),
        "->get() should throw when a method call fails after the last wither"
    );
    assert!(!dumped_container.initialized("wither"));
    assert_eq!(
        Some("Setup failed.".to_owned()),
        runtime_error(&dumped_container, "wither"),
        "->get() should throw again instead of returning a partially-configured service"
    );
}

#[test]
fn testPercentSpansWithWhitespaceAreNotParameters() {
    let expected = Value::Array(PhpArray::list(
        [
            "50% of 100%",
            "%a b%",
            "%a\tb%",
            "%a\nb%",
            "x%a\x0cb%y",
            "50%\n%x",
            "bar is 50% of 100% and %foo%",
        ]
        .map(Value::from),
    ));
    let container = std::sync::Mutex::new(percent_spans_with_whitespace().unwrap());
    let foo = {
        use symfony_dependency_injection::ContainerInterface;
        container
            .get("foo", InvalidBehavior::Exception)
            .unwrap()
            .unwrap_or_default()
    };
    assert_eq!(expected, call_method(&foo, "getArrayCopy", &[]).unwrap());

    let container = percent_spans_with_whitespace::container(registry()).unwrap();
    let foo = get(&container, "foo").unwrap();
    assert_eq!(expected, call_method(&foo, "getArrayCopy", &[]).unwrap());
}

#[test]
fn testCircularWitherWithBackslashesInServiceIdIsShared() {
    let dumped_container = circular_wither_backslashes::container(registry()).unwrap();
    let first = get(&dumped_container, "a\\\\b").unwrap();
    assert!(first.identical(&get(&dumped_container, "a\\\\b").unwrap()));
}

#[test]
fn testClosureOfStaticMethodString() {
    let container = closure_of_static_method_string::container(registry()).unwrap();
    let closure = get(&container, "closure").unwrap();
    assert_eq!(
        Value::from("bar_tag_class"),
        Closure::from_value(&closure).unwrap().invoke(&[]).unwrap()
    );
}

#[test]
fn testCurrentFactoryInlining() {
    let container = current_factory_inlining::container(registry()).unwrap();
    let foo = get(&container, "inlined_current").unwrap();
    assert!(
        foo.as_object()
            .is_some_and(|o| o.class() == php_dumper_fixture::classes::FOO)
    );
    assert!(foo.identical(&get(&container, "not_inlined_current").unwrap()));
}

/// `iterator_to_array($iterator, false)`.
fn iterator_values(iterator: &Value) -> Result<Vec<Value>> {
    let Some(generator) = downcast::<RewindableGenerator>(iterator) else {
        return Ok(Vec::new());
    };
    generator
        .get_iterator()
        .map(|item| item.map(|(_, value)| value))
        .collect()
}

#[test]
fn testTaggedIteratorServicesRemainSharedWhenUsedByFactory() {
    reset_tagged_iterator_service();
    let compiled = tagged_iterator_factory::container(registry()).unwrap();
    let wrapper = get(&compiled, "wrapper").unwrap();

    let first_iteration =
        iterator_values(&call_method(&wrapper, "getTaggedServices", &[]).unwrap()).unwrap();
    let second_iteration =
        iterator_values(&call_method(&wrapper, "getTaggedServices", &[]).unwrap()).unwrap();

    assert_eq!(1, first_iteration.len());
    assert_eq!(first_iteration.len(), second_iteration.len());
    assert!(first_iteration[0].identical(&second_iteration[0]));
    assert_eq!(1, tagged_iterator_service_constructed());
}

#[test]
fn testEnvExpressionFunction() {
    let container = env_expression_function::container(registry()).unwrap();
    let mut globals = Globals::new();
    // $_ENV['BAR_FOO'] = 'Foo value';
    globals.env.insert("BAR_FOO", Value::from("Foo value"));
    let globals = Arc::new(Mutex::new(globals));
    container.set_default_env_var_processor(Arc::new(move |c: &Container| {
        let this = c.downgrade().upgrade().expect("the container is alive");
        Arc::new(EnvVarProcessor::new(this, None).with_globals(globals.clone()))
    }));

    assert_eq!(
        Value::from("Foo value"),
        property(&get(&container, "bar").unwrap(), "foo")
    );
}

#[test]
fn testExpressionInFactory() {
    let container = expression_in_factory::container(registry()).unwrap();

    assert!(Value::Int(247).identical(&property(&get(&container, "foo").unwrap(), "bar")));
}

#[test]
fn testConstructorExpressionSelfReferenceRemainsCircular() {
    let mut container = builder();
    container
        .register("configuration", Some(EXPRESSION_SELF_REFERENCE))
        .unwrap()
        .set_public(true)
        .add_argument(Expression::object(
            "service(\"configuration\").getDirectory()",
        ));

    let error = container.compile(false).unwrap_err();
    assert!(error.is(&ErrorKind::ServiceCircularReference), "{error:?}");
}

#[test]
fn testDumpedContainerSharesBeforeSetupOnExpressionSelfReference() {
    // The PHP text assertions (share before `setStrategy()`) are left out:
    // the emitter shares a service before its setup.
    let container = expression_self_reference::container(registry()).unwrap();
    let configuration = get(&container, "configuration").unwrap();
    let strategy = property(&configuration, "strategy");

    assert_eq!(
        Some(EXPRESSION_SELF_REFERENCE_STRATEGY),
        strategy.as_object().map(|o| o.class())
    );
}

#[rstest]
#[case("ghost")]
#[case("non_shared_ghost")]
#[case("proxy")]
fn testLazyServicesReferencingThemselvesInTheirConstructor(#[case] id: &str) {
    let container = lazy_constructor_self_reference::container(registry()).unwrap();
    let builder = Arc::new(Mutex::new(
        scenarios::lazy_constructor_self_reference().unwrap(),
    ));
    builder.lock().unwrap().set_shared(Arc::downgrade(&builder));

    let services = [
        get(&container, id).unwrap(),
        builder
            .lock()
            .unwrap()
            .get(id, InvalidBehavior::Exception)
            .unwrap()
            .unwrap(),
    ];

    // reading a property initializes a lazy object
    assert!(services.iter().all(|service| {
        let object = initialize_lazy_object(service).unwrap();
        service.identical(&property(&object, "self"))
    }));
}

#[test]
fn testInlinedServiceReferencingItsConsumerDirectlyAndLazily() {
    let container = inlined_service_referencing_its_consumer::container(registry()).unwrap();

    let foo = get(&container, "foo").unwrap();
    assert!(object_is(&foo, "ArrayObject"));
    let bar = call_method(&foo, "offsetGet", &[Value::Int(0)]).unwrap();
    assert!(foo.identical(&property(&bar, "foo")));
    assert!(foo.identical(&invoke(&property(&bar, "lazyFoo")).unwrap()));
}

#[test]
fn testEnvClosureUnescapesPercentSigns() {
    let container = env_closure_percent_sign::container(registry()).unwrap();

    let consumer = get(&container, "consumer").unwrap();
    assert!(Value::from("p%ss").identical(&invoke(&property(&consumer, "getFoo")).unwrap()));
    assert!(
        property(&consumer, "getTemplate")
            .to_php_string_or_stringable()
            .is_some_and(|s| s.as_bytes() == b"100%-p%ss")
    );
}

#[test]
fn testWitherWithStaticReturnType() {
    let container = wither_static_return_type::container(registry()).unwrap();

    let wither = get(&container, "wither").unwrap();
    let foo = property(&wither, "foo");
    assert_eq!(Some(COMPILER_FOO), foo.as_object().map(|o| o.class()));
}

/// `$value()` of a closure.
fn invoke(value: &Value) -> Result<Value> {
    match Closure::from_value(value) {
        Some(closure) => closure.invoke(&[]),
        None => Err(symfony_dependency_injection::Error::runtime(
            "not a closure",
        )),
    }
}

/// `$value instanceof \Stringable`.
fn is_stringable(value: &Value) -> bool {
    value.as_object().is_some_and(|o| o.is_stringable())
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    value
        .to_php_string_or_stringable()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

#[test]
fn testAutowireCallableWithServiceLocator() {
    let container = autowire_callable_with_service_locator::container(registry()).unwrap();

    let listener_resolver = get(&container, LISTENER_RESOLVER).unwrap();
    let locator = property(&listener_resolver, "container");
    for listener in [LISTENER1, LISTENER2] {
        assert_eq!(
            Value::Bool(true),
            call_method(&locator, "has", &[Value::from(listener)]).unwrap()
        );
        let service = call_method(&locator, "get", &[Value::from(listener)]).unwrap();
        assert!(Closure::from_value(&property(&service, "closure")).is_some());
    }
}

#[test]
fn testAutowireClosure() {
    let container = autowire_closure::container(registry()).unwrap();

    let foo = get(&container, "foo").unwrap();
    assert!(object_is(&foo, COMPILER_FOO));
    let bar = get(&container, "bar").unwrap();
    assert!(object_is(&bar, LAZY_CLOSURE_CONSUMER));
    for name in ["foo", "baz", "buz", "getFoo"] {
        assert!(
            Closure::from_value(&property(&bar, name)).is_some(),
            "{name}"
        );
    }
    for name in ["getBar", "getDsn", "getDsnFromParam"] {
        assert!(is_stringable(&property(&bar, name)), "{name}");
    }
    assert!(foo.identical(&invoke(&property(&bar, "foo")).unwrap()));
    assert!(
        get(&container, "baz")
            .unwrap()
            .identical(&property(&bar, "baz"))
    );
    let foo_clone = invoke(&property(&bar, "buz")).unwrap();
    assert!(object_is(&foo_clone, COMPILER_FOO));
    assert!(!foo.identical(&foo_clone));
    assert_eq!(
        Value::from("foo"),
        invoke(&property(&bar, "getFoo")).unwrap()
    );
    assert_eq!("foo", string(&property(&bar, "getBar")));
    assert_eq!(
        "redis://example.com:6379",
        string(&property(&bar, "getDsn"))
    );
    assert_eq!(
        "redis://example.com:6379",
        string(&property(&bar, "getDsnFromParam"))
    );
}

#[test]
fn testInlineAdapterConsumer() {
    let container = inline_adapter_consumer::container(registry()).unwrap();

    assert!(object_is(
        &get(&container, INLINE_ADAPTER_CONSUMER).unwrap(),
        INLINE_ADAPTER_CONSUMER
    ));
    let foo_service = get(&container, "foo").unwrap();
    let bar_service = get(&container, "bar").unwrap();
    assert!(object_is(&foo_service, INLINE_ADAPTER_CONSUMER));
    assert!(object_is(&bar_service, INLINE_ADAPTER_CONSUMER));
    assert!(!foo_service.identical(&bar_service));
    let pairs = [
        ("inlined", "inlinedWithParams"),
        ("inlinedWithParams", "factoredFromClass"),
        ("factoredFromClass", "factoredFromClassWithParams"),
        ("factoredFromClassWithParams", "factoredFromService"),
        ("factoredFromService", "factoredFromClass"),
        ("factoredFromService", "factoredFromServiceWithParam"),
        ("factoredFromServiceWithParam", "inlined"),
    ];
    for service in [&foo_service, &bar_service] {
        for (a, b) in pairs {
            let (a, b) = (property(service, a), property(service, b));
            assert!(object_is(&a, MY_INLINE_SERVICE), "{a:?}");
            assert!(!a.identical(&b), "{a:?} and {b:?}");
        }
    }
}

/// `$wither->foo` of a lazy `Wither`: reading the property initializes it.
fn lazy_wither_foo(wither: &Value) -> Result<Value> {
    lazy_property(wither, "foo")
}

/// `$object->$name` of a lazy object: reading a property initializes it.
fn lazy_property(object: &Value, name: &str) -> Result<Value> {
    use symfony_dependency_injection::service_object::initialize_lazy_object;
    Ok(property(&initialize_lazy_object(object)?, name))
}

#[test]
fn testLazyWither() {
    use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
    let container = lazy_wither::container(registry()).unwrap();

    let wither = get(&container, "wither").unwrap();
    assert!(is_uninitialized_lazy_object(&wither));
    assert!(object_is(&lazy_wither_foo(&wither).unwrap(), COMPILER_FOO));
}

#[test]
fn testLazyWitherNonShared() {
    use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
    let container = lazy_wither_non_shared::container(registry()).unwrap();

    let wither1 = get(&container, "wither").unwrap();
    assert!(is_uninitialized_lazy_object(&wither1));
    assert!(object_is(&lazy_wither_foo(&wither1).unwrap(), COMPILER_FOO));

    let wither2 = get(&container, "wither").unwrap();
    assert!(is_uninitialized_lazy_object(&wither2));
    assert!(object_is(&lazy_wither_foo(&wither2).unwrap(), COMPILER_FOO));

    assert!(!wither1.identical(&wither2));
}

#[test]
fn testWitherAttribute() {
    let container = wither_attribute::container(registry()).unwrap();

    let wither = get(&container, "wither").unwrap();
    let foo = property(&wither, "foo");
    assert_eq!(Some(COMPILER_FOO), foo.as_object().map(|o| o.class()));
}

#[test]
fn testTaggedClassMapArgument() {
    let container = tagged_class_map::container(registry()).unwrap();

    let class_map = property(&get(&container, "tagged_class_map").unwrap(), "classMap");

    let expected = Value::Array(php_array![
        "bar" => classes::BAR_TAG_CLASS,
        "foo" => classes::FOO_TAG_CLASS,
    ]);
    assert!(expected.identical(&class_map), "{class_map:?}");
}

/// `$dumper->setProxyDumper(new NullDumper()); $dumper->dump()`.
fn dump_without_proxies(container: &ContainerBuilder) -> std::result::Result<Output, String> {
    let config = RuntimeConfig {
        lazy_proxies: false,
        ..RuntimeConfig::default()
    };
    Graph::from_container_builder(container, &DumperParameters::from_seed(b"test"))
        .and_then(|graph| compile_container(&graph, &config))
        .map_err(|e| e.message)
}

#[test]
fn testCircularReferenceAllowanceForLazyServices() {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .add_argument(Reference::new("bar"))
        .set_public(true);
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_lazy(true)
        .add_argument(Reference::new("foo"))
        .set_public(true);
    container.compile(false).unwrap();

    dump(&container).unwrap();

    assert_eq!(
        "Circular reference detected for service \"foo\", path: \"foo -> bar -> foo\".",
        dump_without_proxies(&container).unwrap_err()
    );
}

#[test]
fn testCloningLazyGhostWithDependency() {
    let container = cloning_lazy_ghost_with_dependency::container(registry()).unwrap();

    let bar = get(&container, DEPENDENCY_CONTAINER).unwrap();
    assert!(object_is(&bar, DEPENDENCY_CONTAINER));

    let first_clone = clone_object(&bar).unwrap().unwrap();
    let second_clone = clone_object(&bar).unwrap().unwrap();

    assert!(property(&first_clone, "dependency").identical(&property(&second_clone, "dependency")));
}

#[test]
fn testCloningProxyWithDependency() {
    let container = cloning_proxy_with_dependency::container(registry()).unwrap();

    let bar = get(&container, DEPENDENCY_CONTAINER).unwrap();
    assert!(object_is(&bar, DEPENDENCY_CONTAINER_INTERFACE));

    let first_clone = clone_object(&bar).unwrap().unwrap();
    let second_clone = clone_object(&bar).unwrap().unwrap();

    assert!(
        call_method(&first_clone, "getDependency", &[])
            .unwrap()
            .identical(&call_method(&second_clone, "getDependency", &[]).unwrap())
    );
}

/// The class and case name of an enum case (`assertSame()` on enum
/// cases, which are singletons).
fn enum_case(value: &Value) -> Option<(String, String)> {
    let case = downcast::<php2rs_compatibility_tools::value::object::EnumCase>(value)?;
    Some((
        value.as_object()?.class().to_owned(),
        case.name().to_owned(),
    ))
}

/// `FooUnitEnum::$name`.
fn foo_unit_case(name: &str) -> (String, String) {
    (FOO_UNIT_ENUM.to_owned(), name.to_owned())
}

/// The `PhpDumper` text assertion (`getBarService()`) is left out (owner,
/// December 16).
#[test]
fn testDumpHandlesEnumeration() {
    let container = enumeration::container(registry()).unwrap();

    let foo = get(&container, "foo").unwrap();
    assert_eq!(
        Some(foo_unit_case("BAR")),
        enum_case(&call_method(&foo, "getBar", &[]).unwrap())
    );
    assert_eq!(
        Some(foo_unit_case("BAR")),
        enum_case(&container.get_parameter("unit_enum").unwrap())
    );
    let Value::Array(enum_array) = container.get_parameter("enum_array").unwrap() else {
        panic!("enum_array is not an array");
    };
    let cases: Vec<Value> = enum_array.values().cloned().collect();
    assert_eq!(2, cases.len());
    assert_eq!(Some(foo_unit_case("BAR")), enum_case(&cases[0]));
    assert_eq!(Some(foo_unit_case("FOO")), enum_case(&cases[1]));
}

#[test]
fn testUninitializedSyntheticReference() {
    let container = uninitialized_synthetic_reference::container(registry()).unwrap();

    let bar = get(&container, "bar").unwrap();
    assert_eq!(Some("stdClass"), bar.as_object().map(|o| o.class()));
    assert_eq!(
        php_array!["foo" => Value::Null],
        bar.as_object().unwrap().properties()
    );

    let foo = StdClass::object(PhpArray::list([Value::Int(123)]));
    container.set("foo", Some(foo.clone())).unwrap();
    let bar = get(&container, "bar").unwrap();
    assert!(foo.identical(&property(&bar, "foo")));
}

/// `iterator_to_array($iterator)`.
fn iterator_to_array(iterator: &Value) -> Result<PhpArray> {
    let mut array = PhpArray::new();
    if let Some(generator) = downcast::<RewindableGenerator>(iterator) {
        for item in generator.get_iterator() {
            let (key, value) = item?;
            if let Some(key) = Key::from_value(&key) {
                array.insert(key, value);
            }
        }
    }
    Ok(array)
}

/// `$bar->closures[$i]()`.
fn call_closure(closures: &Value, i: i64) -> Result<Value> {
    let closure = closures
        .as_array()
        .and_then(|a| a.get(&Key::Int(i)).cloned())
        .unwrap_or_default();
    Closure::from_value(&closure).map_or(Ok(Value::Null), |c| c.invoke(&[]))
}

#[test]
fn testUninitializedReference() {
    let container = uninitialized_reference::container(registry()).unwrap();

    let bar = get(&container, "bar").unwrap();

    assert_eq!(Value::Null, property(&bar, "foo1"));
    assert_eq!(Value::Null, property(&bar, "foo2"));
    assert_eq!(Value::Null, property(&bar, "foo3"));
    let closures = property(&bar, "closures");
    assert_eq!(Value::Null, call_closure(&closures, 0).unwrap());
    assert_eq!(Value::Null, call_closure(&closures, 1).unwrap());
    assert_eq!(Value::Null, call_closure(&closures, 2).unwrap());
    assert_eq!(
        PhpArray::new(),
        iterator_to_array(&property(&bar, "iter")).unwrap()
    );

    let container = uninitialized_reference::container(registry()).unwrap();

    get(&container, "foo1").unwrap();
    get(&container, "baz").unwrap();

    let bar = get(&container, "bar").unwrap();

    let std_class = || StdClass::object(PhpArray::new());
    assert!(loose_equals(&std_class(), &property(&bar, "foo1")));
    assert_eq!(Value::Null, property(&bar, "foo2"));
    assert!(loose_equals(&std_class(), &property(&bar, "foo3")));
    let closures = property(&bar, "closures");
    assert!(loose_equals(
        &std_class(),
        &call_closure(&closures, 0).unwrap()
    ));
    assert_eq!(Value::Null, call_closure(&closures, 1).unwrap());
    assert!(loose_equals(
        &std_class(),
        &call_closure(&closures, 2).unwrap()
    ));
    assert!(loose_equals(
        &Value::Array(php_array!["foo1" => std_class(), "foo3" => std_class()]),
        &Value::Array(iterator_to_array(&property(&bar, "iter")).unwrap())
    ));
}

#[test]
fn testServiceLocatorArgument() {
    let container = service_locator_argument::container(registry()).unwrap();
    let locator = property(&get(&container, "bar").unwrap(), "locator");
    let locator_get = |id: &str| call_method(&locator, "get", &[Value::from(id)]);

    assert!(
        locator
            .as_object()
            .is_some_and(|o| o.instance_of(ARGUMENT_SERVICE_LOCATOR)),
        "{}",
        locator.debug_type()
    );
    assert!(
        get(&container, "foo1")
            .unwrap()
            .identical(&locator_get("foo1").unwrap())
    );
    let std_class = StdClass::object(PhpArray::new());
    assert!(loose_equals(&std_class, &locator_get("foo2").unwrap()));
    assert!(
        locator_get("foo2")
            .unwrap()
            .identical(&locator_get("foo2").unwrap())
    );
    assert!(loose_equals(&std_class, &locator_get("foo3").unwrap()));
    assert!(
        !locator_get("foo3")
            .unwrap()
            .identical(&locator_get("foo3").unwrap())
    );

    let e = locator_get("foo4").unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e}");
    assert_eq!("BOOM", e.message());

    assert_eq!(Value::Null, locator_get("foo5").unwrap());

    let foo5 = StdClass::object(PhpArray::new());
    container.set("foo5", Some(foo5.clone())).unwrap();
    assert!(foo5.identical(&locator_get("foo5").unwrap()));
}

/// `Symfony\Component\DependencyInjection\Argument\ServiceLocator`.
const ARGUMENT_SERVICE_LOCATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Argument\\ServiceLocator";

#[test]
fn testDecoratedFactoryServiceKeepsReentrantInstance() {
    reset_reentrant_factory();

    let compiled = reentrant_service::container(registry()).unwrap();

    let service = get(&compiled, "decorated_service").unwrap();

    let reentrant = reentrant_instance();
    assert_eq!(Some("stdClass"), reentrant.as_object().map(|o| o.class()));
    assert!(reentrant.identical(&service));
}

#[test]
fn testEnvParameter() {
    // $rand = mt_rand(); putenv('Baz='.$rand);
    let rand = i64::from(std::process::id());
    let mut globals = Globals::new();
    globals.putenv(format!("Baz={rand}").as_bytes());
    let globals = Arc::new(Mutex::new(globals));
    let container = env_parameters::container(registry()).unwrap();
    container.set_default_env_var_processor(Arc::new(move |c: &Container| {
        let this = c.downgrade().upgrade().expect("the container is alive");
        Arc::new(EnvVarProcessor::new(this, None).with_globals(globals.clone()))
    }));

    assert!(Value::Int(rand).identical(&container.get_parameter("baz").unwrap()));
    assert!(
        Value::Array(php_array![123, "abc"]).identical(&container.get_parameter("json").unwrap())
    );
    assert!(
        Value::from("sqlite:///foo/bar/var/data.db")
            .identical(&container.get_parameter("db_dsn").unwrap())
    );
}

#[test]
fn testCircularReferencesWithIntegerLikeIds() {
    let container = circular_integer_like_ids::container(registry()).unwrap();
    let one = get(&container, "1").unwrap();
    let two = property(&one, "two");

    assert!(one.identical(&property(&two, "one")));
    assert!(two.identical(&property(&property(&one, "three"), "two")));
}

#[rstest]
#[case::leading_newline_and_env("leading_newline", Ok("\nbar".into()), &["FOO=bar"])]
#[case::surrounding_newlines_and_env("surrounding_newlines", Ok("\nbar\n".into()), &["FOO=bar"])]
#[case::leading_newline_text_and_env("text", Ok("\nhello world foo bar baz qux\nbar".into()), &["FOO=bar"])]
#[case::env_and_trailing_newline("trailing_newline", Ok("bar\n".into()), &["FOO=bar"])]
#[case::leading_nul_byte_and_env("nul_byte", Ok("\0bar".into()), &["FOO=bar"])]
#[case::adjacent_envs("adjacent", Ok("foobar".into()), &["FOO=foo", "BAR=bar"])]
#[case::pure_non_scalar_env("non_scalar", Ok(Value::Array(php_array!["a"])), &["JSON_ENV=[\"a\"]"])]
#[case::non_scalar_env_with_trailing_newline("non_scalar_newline", Err(NON_SCALAR_ENV), &["JSON_ENV=[\"a\"]"])]
#[case::non_scalar_env_concatenated_with_another_env("non_scalar_concatenated", Err(NON_SCALAR_ENV), &["JSON_ENV=[\"a\"]", "FOO=bar"])]
fn testExportMultilineAndConcatenatedEnvParameters(
    #[case] parameter: &str,
    #[case] expected: std::result::Result<Value, &str>,
    #[case] env: &[&str],
) {
    let mut globals = Globals::new();
    for variable in env {
        globals.putenv(variable.as_bytes());
    }
    let globals = Arc::new(Mutex::new(globals));
    let container = env_export::container(registry()).unwrap();
    container.set_default_env_var_processor(Arc::new(move |c: &Container| {
        let this = c.downgrade().upgrade().expect("the container is alive");
        Arc::new(EnvVarProcessor::new(this, None).with_globals(globals.clone()))
    }));

    match (expected, container.get_parameter(parameter)) {
        (Ok(expected), actual) => assert!(expected.identical(&actual.unwrap())),
        (Err(message), actual) => {
            let e = actual.unwrap_err();
            assert!(e.is(&ErrorKind::Runtime));
            assert_eq!(message, e.message());
        }
    }
}

const NON_SCALAR_ENV: &str = "Non-scalar env var \"json:JSON_ENV\" cannot be cast to \"string\".";

#[test]
fn testLazyArgumentProvideGenerator() {
    let container = lazy_argument_provide_generator::container(registry()).unwrap();
    let lazy_context = get(&container, "lazy_context").unwrap();

    let lazy_values = property(&lazy_context, "lazyValues");
    let lazy_empty_values = property(&lazy_context, "lazyEmptyValues");
    let generator = downcast::<RewindableGenerator>(&lazy_values).expect("a RewindableGenerator");
    let empty = downcast::<RewindableGenerator>(&lazy_empty_values).expect("a RewindableGenerator");
    assert_eq!(2, generator.count().unwrap());
    assert_eq!(0, empty.count().unwrap());

    let items: Vec<(Value, Value)> = generator.get_iterator().collect::<Result<_>>().unwrap();
    assert_eq!(2, items.len());
    assert_eq!(Value::from("k1"), items[0].0);
    assert_eq!(Some("stdClass"), items[0].1.as_object().map(|o| o.class()));
    assert_eq!(Value::from("k2"), items[1].0);
    assert_eq!(
        Some("Symfony_DI_PhpDumper_Test_Lazy_Argument_Provide_Generator"),
        items[1].1.as_object().map(|o| o.class())
    );

    assert_eq!(
        PhpArray::new(),
        iterator_to_array(&lazy_empty_values).unwrap()
    );
}

#[test]
fn testLazyClosure() {
    // The first half compares the PHP text of lazy_closure.php.
    let container = lazy_closure::container(registry()).unwrap();

    let cloned = classes::foo_counter();
    let closure1 = get(&container, "closure1").unwrap();
    assert!(Closure::from_value(&closure1).is_some());
    assert_eq!(cloned, classes::foo_counter());
    let result = Closure::from_value(&get(&container, "closure1").unwrap())
        .unwrap()
        .invoke(&[])
        .unwrap();
    assert!(object_is(&result, classes::COMPILER_FOO));
    assert_eq!(1 + cloned, classes::foo_counter());
    assert_eq!(
        Some(1),
        Closure::from_value(&get(&container, "closure1").unwrap())
            .unwrap()
            .parameters()
            .map(<[_]>::len)
    );

    let counter = classes::foo_void_counter();
    let closure2 = get(&container, "closure2").unwrap();
    assert!(Closure::from_value(&closure2).is_some());
    assert_eq!(counter, classes::foo_void_counter());
    Closure::from_value(&get(&container, "closure2").unwrap())
        .unwrap()
        .invoke(&[Value::from("Hello")])
        .unwrap();
    assert_eq!(1 + counter, classes::foo_void_counter());
    assert_eq!(
        Some(1),
        Closure::from_value(&get(&container, "closure2").unwrap())
            .unwrap()
            .parameters()
            .map(<[_]>::len)
    );
}

#[test]
fn testClosureProxy() {
    // The first half compares the PHP text of closure_proxy.php.
    let container = closure_proxy::container(registry()).unwrap();

    assert!(object_is(
        &get(&container, "closure_proxy").unwrap(),
        classes::SINGLE_METHOD_INTERFACE
    ));
    let proxy = get(&container, "closure_proxy").unwrap();
    assert!(object_is(
        &call_method(&proxy, "theMethod", &[]).unwrap(),
        classes::COMPILER_FOO
    ));
}

/// A compiled scenario builder, shared (a lazy closure resolves its
/// target through it).
fn shared(builder: ContainerBuilder) -> Arc<std::sync::Mutex<ContainerBuilder>> {
    let shared = Arc::new(std::sync::Mutex::new(builder));
    lock(&shared).set_shared(Arc::downgrade(&shared));
    shared
}

fn lock(
    builder: &Arc<std::sync::Mutex<ContainerBuilder>>,
) -> std::sync::MutexGuard<'_, ContainerBuilder> {
    builder
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn builder_get(builder: &Arc<std::sync::Mutex<ContainerBuilder>>, id: &str) -> Result<Value> {
    Ok(lock(builder)
        .get(id, InvalidBehavior::Exception)?
        .unwrap_or_default())
}

/// `$arrayObject[$key]()`.
fn call_entry(array_object: &Value, key: i64) -> Result<Value> {
    let entry = call_method(array_object, "offsetGet", &[Value::Int(key)])?;
    match Closure::from_value(&entry) {
        Some(closure) => closure.invoke(&[]),
        None => Err(symfony_dependency_injection::Error::runtime(
            "not a closure",
        )),
    }
}

#[test]
fn testLazyClosureInCircularReference() {
    let builder = shared(scenarios::lazy_closure_in_circular_reference().unwrap());
    builder_get(&builder, "bar").unwrap();
    assert!(!lock(&builder).initialized("foo"));

    let container = lazy_closure_in_circular_reference::container(registry()).unwrap();

    let bar = get(&container, "bar").unwrap();
    assert!(!container.initialized("foo"));
    assert!(Value::Int(1).identical(&call_entry(&bar, 0).unwrap()));
    assert!(container.initialized("foo"));
}

#[test]
fn testLazyClosureInConstructorCircularReference() {
    let builder = shared(scenarios::lazy_closure_in_constructor_circular_reference().unwrap());
    let foo = builder_get(&builder, "foo").unwrap();
    assert!(!lock(&builder).initialized("bar"));
    assert!(Value::Int(1).identical(&call_entry(&foo, 0).unwrap()));
    let bar = builder_get(&builder, "bar").unwrap();
    assert!(foo.identical(&call_method(&bar, "offsetGet", &[Value::Int(0)]).unwrap()));

    let container = lazy_closure_in_constructor_circular_reference::container(registry()).unwrap();

    let foo = get(&container, "foo").unwrap();
    assert!(!container.initialized("bar"));
    assert!(Value::Int(1).identical(&call_entry(&foo, 0).unwrap()));
    let bar = get(&container, "bar").unwrap();
    assert!(foo.identical(&call_method(&bar, "offsetGet", &[Value::Int(0)]).unwrap()));
}

#[test]
fn testCallableAdapterConsumer() {
    // The first half compares the PHP text of callable_adapter_consumer.php.
    let container = callable_adapter_consumer::container(registry()).unwrap();

    let foo = property(&get(&container, "bar").unwrap(), "foo");
    assert!(object_is(&foo, classes::SINGLE_METHOD_INTERFACE));
    let foo = property(&get(&container, "bar").unwrap(), "foo");
    assert!(object_is(
        &call_method(&foo, "theMethod", &[]).unwrap(),
        classes::COMPILER_FOO
    ));
}

#[test]
fn testLazyAutowireAttribute() {
    use symfony_dependency_injection::service_object::{
        initialize_lazy_object, is_uninitialized_lazy_object,
    };
    // The first half compares the PHP text of lazy_autowire_attribute.php.
    let container = lazy_autowire_attribute::container(registry()).unwrap();

    let foo = property(&get(&container, "bar").unwrap(), "foo");
    assert!(object_is(&foo, classes::COMPILER_FOO));
    assert!(is_uninitialized_lazy_object(&foo));
    assert!(
        get(&container, "foo")
            .unwrap()
            .identical(&initialize_lazy_object(&foo).unwrap())
    );
}

/// `$bar->foo` is an uninitialized lazy object, whose service is "foo".
#[expect(clippy::unwrap_used, reason = "a failure is a failed test")]
#[track_caller]
fn assert_lazy_foo(container: &Container, lazy: &Value) {
    use symfony_dependency_injection::service_object::{
        initialize_lazy_object, is_uninitialized_lazy_object,
    };
    assert!(is_uninitialized_lazy_object(lazy));
    assert!(
        get(container, "foo")
            .unwrap()
            .identical(&initialize_lazy_object(lazy).unwrap())
    );
}

#[test]
fn testLazyProxyArgument() {
    let container = lazy_proxy_argument::container(registry()).unwrap();

    let foo = property(&get(&container, "bar").unwrap(), "foo");

    assert!(object_is(&foo, classes::COMPILER_FOO));
    assert_lazy_foo(&container, &foo);
}

#[test]
fn testLazyProxyArgumentWithInterface() {
    let container = lazy_proxy_argument_with_interface::container(registry()).unwrap();

    let foo = property(&get(&container, "bar").unwrap(), "foo");

    assert!(object_is(&foo, classes::LAZY_PROXY_TEST_INTERFACE));
    assert!(!object_is(&foo, classes::FINAL_LAZY_PROXY_IMPLEMENTATION));
    assert!(symfony_dependency_injection::service_object::is_lazy_object(&foo));
    assert_lazy_foo(&container, &foo);
}

#[test]
fn testLazyProxyArgumentInServiceLocator() {
    // The locator's entry in the PHP text of the dump is not compared.
    let container = lazy_proxy_argument_in_service_locator::container(registry()).unwrap();
    let locator = property(&get(&container, "bar").unwrap(), "locator");

    let foo = call_method(&locator, "get", &[Value::from("foo")]).unwrap();

    assert_lazy_foo(&container, &foo);
}

#[test]
fn testUnresolvedLazyProxyArgumentCannotBeDumped() {
    let mut container = scenarios::lazy_proxy_argument_builder().unwrap();
    let passes = container.get_compiler_pass_config();
    passes.set_optimization_passes(Vec::new());
    passes.set_removing_passes(Vec::new());
    passes.set_after_removing_passes(Vec::new());
    container.compile(false).unwrap();

    assert_eq!(
        "Cannot dump an unresolved lazy proxy argument for service \"foo\"; run the \"ResolveLazyProxyPass\" compiler pass first.",
        dump(&container).unwrap_err()
    );
}

/// The compiled container of `testAutowireCallablesAreLazyByDefault`
/// (`Tests/Compiler/IntegrationTest.php`); the test itself is in
/// symfony/dependency-injection's tests.
#[test]
fn autowire_callables_are_lazy_in_the_compiled_container() {
    let container = autowire_callables::container(registry()).unwrap();

    let consumer = get(&container, classes::AUTOWIRE_CALLABLE_CONSUMER).unwrap();

    assert!(!container.initialized("callable"));
    assert!(!container.initialized("method"));
    assert!(container.initialized("eager_callable"));
    for (name, expected) in [
        ("callable", "callable"),
        ("format", "formatted"),
        ("eagerCallable", "callable"),
    ] {
        let closure = property(&consumer, name);
        let result = Closure::from_value(&closure).unwrap().invoke(&[]).unwrap();
        assert_eq!(Value::from(expected), result);
    }
    assert!(container.initialized("callable"));
    assert!(container.initialized("method"));
}

#[test]
fn testLazyAutowireAttributeOnAlreadyLazyService() {
    use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
    let container = lazy_autowire_attribute_already_lazy::container(registry()).unwrap();

    let bar = get(&container, "bar").unwrap();
    let foo = property(&bar, "foo");
    assert!(object_is(&foo, classes::COMPILER_FOO));
    assert!(is_uninitialized_lazy_object(&foo));
    // `$bar->foo->foo` initializes the lazy object.
    assert_eq!(Value::Int(0), lazy_property(&foo, "foo").unwrap());
    assert!(!is_uninitialized_lazy_object(&foo));
}

#[test]
fn testLazyAutowireAttributeWithIntersection() {
    // The second half compares the PHP text of
    // lazy_autowire_attribute_with_intersection.php.
    let mut container = builder();
    container
        .register("foo", Some(classes::A_AND_I_INTERFACE_CONSUMER))
        .unwrap()
        .set_public(true)
        .set_autowired(true);

    container.compile(false).unwrap();

    let lazy_id = container
        .get_definitions()
        .keys()
        .last()
        .unwrap()
        .to_owned();
    assert!(lazy_id.starts_with(".lazy.foo."), "{lazy_id}");
    let definition = container.get_definition(&lazy_id).unwrap();
    assert_eq!(Some("object"), definition.class().as_deref());
    assert_eq!(
        php_array![
            php_array!["interface" => classes::A_INTERFACE],
            php_array!["interface" => classes::I_INTERFACE],
        ],
        definition.tag("proxy")
    );
}

#[test]
fn testLazyAutowireAttributeWithNullableIntersection() {
    let assert_proxy = |foo: &Value, bar_foo: &Value| {
        assert!(object_is(bar_foo, classes::A_INTERFACE));
        assert!(object_is(bar_foo, classes::I_INTERFACE));
        assert!(!foo.identical(bar_foo));
    };
    let builder = shared(scenarios::lazy_autowire_attribute_with_nullable_intersection().unwrap());
    let foo = builder_get(&builder, "foo").unwrap();
    let bar_foo = property(&builder_get(&builder, "bar").unwrap(), "foo");
    assert_proxy(&foo, &bar_foo);

    let container =
        lazy_autowire_attribute_with_nullable_intersection::container(registry()).unwrap();

    let foo = get(&container, "foo").unwrap();
    let bar_foo = property(&get(&container, "bar").unwrap(), "foo");
    assert_proxy(&foo, &bar_foo);
}

#[test]
fn testDedupLazyProxyWithDifferentInterfaces() {
    let container = dedup_lazy_proxy_interfaces::container(registry()).unwrap();

    assert!(object_is(
        &get(&container, "foo").unwrap(),
        classes::E_INTERFACE
    ));
    assert!(object_is(
        &get(&container, "bar").unwrap(),
        classes::I_INTERFACE
    ));
}

#[test]
fn testLazyAutowireAttributeWithMissingNullableService() {
    let mut builder = scenarios::lazy_autowire_attribute_with_missing_nullable_service().unwrap();
    let bar = builder
        .get("bar", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(property(&bar, "foo").is_null());
    assert!(property(&bar, "bar").is_null());
    assert!(property(&bar, "baz").is_null());

    let container =
        lazy_autowire_attribute_with_missing_nullable_service::container(registry()).unwrap();

    let bar = get(&container, "bar").unwrap();
    assert!(property(&bar, "foo").is_null());
    assert!(property(&bar, "bar").is_null());
    assert!(property(&bar, "baz").is_null());
}

/// `containers/container9.php`'s compiled container (with `foo_bar` set).
fn container9_compiled() -> Result<Arc<Container>> {
    container9::container(registry())
}

#[test]
fn testAliases() {
    let container = container9_compiled().unwrap();
    let foo = get(&container, "foo").unwrap();
    assert!(foo.identical(&get(&container, "alias_for_foo").unwrap()));
    assert!(foo.identical(&get(&container, "alias_for_alias").unwrap()));
}

#[test]
fn testErroredDefinition() {
    let container = container9_compiled().unwrap();
    let e = get(&container, "runtime_error").unwrap_err();
    assert!(e.is(&ErrorKind::Runtime), "{e}");
    assert_eq!("Service \"errored_definition\" is broken.", e.message());
}

#[test]
fn testOverrideServiceWhenUsingADumpedContainer() {
    let container = container9_compiled().unwrap();
    get(&container, "decorator_service").unwrap();
    let decorator = StdClass::object(PhpArray::new());
    let e = container
        .set("decorator_service", Some(decorator))
        .unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument), "{e}");
    assert_eq!(
        "The \"decorator_service\" service is already initialized, you cannot replace it.",
        e.message()
    );
}

#[test]
fn testNonSharedLazy() {
    use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
    let container = non_shared_lazy::container(registry()).unwrap();

    let foo1 = get(&container, "foo").unwrap();
    assert!(is_uninitialized_lazy_object(&foo1));

    let foo2 = get(&container, "foo").unwrap();
    assert!(is_uninitialized_lazy_object(&foo2));

    assert!(!foo1.identical(&foo2));
}

#[test]
fn testNonSharedLazyAsFiles() {
    use symfony_dependency_injection::service_object::is_uninitialized_lazy_object;
    let container = non_shared_lazy_as_files::container(registry()).unwrap();

    let foo1 = get(&container, "non_shared_foo").unwrap();
    assert!(is_uninitialized_lazy_object(&foo1));

    let foo2 = get(&container, "non_shared_foo").unwrap();
    assert!(is_uninitialized_lazy_object(&foo2));

    assert!(!foo1.identical(&foo2));
}
