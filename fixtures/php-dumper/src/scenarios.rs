//! The containers of `PhpDumperTest`'s behaviour tests, as each test
//! builds and compiles them before `new PhpDumper($container)`.
//! `build.rs` compiles each one to Rust; the tests create the compiled
//! containers (`new \Symfony_DI_PhpDumper_Test_...()`).
//!
//! Upstream: none

use php_value::{PhpArray, Value, php_array};
use symfony_dependency_injection::argument::{
    BoundArgument, IteratorArgument, SERVICE_BINDING, ServiceClosureArgument,
    ServiceLocatorArgument,
};
use symfony_dependency_injection::definition::DefinitionError;
use symfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, ParameterBag, Reference, Result,
};
use symfony_expression_language::Expression;

use crate::classes::{
    A_AND_I_INTERFACE_IMPLEMENTATION, A_INTERFACE, BAR_TAG_CLASS, CALLABLE_ADAPTER_CONSUMER,
    CIRCULAR_SETTER_A, CIRCULAR_SETTER_B, CIRCULAR_WITHER, COMPILER_F, COMPILER_FOO,
    COMPILER_FOO_VOID, DEPENDENCY_CONTAINER, DEPENDENCY_CONTAINER_INTERFACE, E_INTERFACE,
    EXPRESSION_SELF_REFERENCE, EXPRESSION_SELF_REFERENCE_LOCATOR,
    EXPRESSION_SELF_REFERENCE_STRATEGY, FAILING_SETUP, FAILS_ONCE_CONFIGURATOR, FIXTURES_BAR, FOO,
    FOO_CLASS_WITH_ENUM_ATTRIBUTE, FOO_FOR_DEEP_GRAPH, FUNCTIONAL_INTERFACE, I_INTERFACE,
    INHERITED_STATIC_CALLABLE, INLINE_ADAPTER_CONSUMER, LAZY_CLOSURE_CONSUMER,
    LAZY_SERVICE_CONSUMER, LISTENER_RESOLVER, LISTENER1, LISTENER2, MY_CALLABLE, MY_FACTORY,
    MY_INLINE_SERVICE, NEVER_RETURNING_CALLABLE, NEVER_RETURNING_INTERFACE,
    NULLABLE_INTERSECTION_LAZY_CONSUMER, NULLABLE_LAZY_SERVICE_CONSUMER, REENTRANT_FACTORY,
    ROT13_ENV_VAR_PROCESSOR, SCALAR_FACTORY, SINGLE_METHOD_INTERFACE, TAGGED_ITERATOR_SERVICE,
    TAGGED_ITERATOR_WRAPPER, TAGGED_ITERATOR_WRAPPER_FACTORY, WITHER, WITHER_FAILING_SETUP,
    WITHER_STATIC_RETURN_TYPE, foo_unit_enum, registry,
};

/// A scenario: its module name, the container's class name, and its
/// compiled builder.
pub struct Scenario {
    pub name: &'static str,
    pub class: &'static str,
    pub build: fn() -> Result<ContainerBuilder>,
}

/// A builder with the fixture classes.
pub fn builder() -> ContainerBuilder {
    with_registry(ContainerBuilder::new())
}

/// `container` with the fixture classes.
pub fn with_registry(mut container: ContainerBuilder) -> ContainerBuilder {
    container.set_class_registry(registry());
    container
}

fn compiled(mut container: ContainerBuilder) -> Result<ContainerBuilder> {
    container.compile(false)?;
    Ok(container)
}

/// A builder with the given parameters, compiled.
fn with_parameters(parameters: &[(&str, &str)]) -> Result<ContainerBuilder> {
    let mut container = builder();
    for (name, value) in parameters {
        container.set_parameter(name, *value)?;
    }
    compiled(container)
}

/// testFrozenContainerWithoutAliases
fn frozen_no_aliases() -> Result<ContainerBuilder> {
    compiled(builder())
}

/// testParameterWithMixedCase
fn parameter_with_mixed_case() -> Result<ContainerBuilder> {
    compiled(with_registry(ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php_array!["Foo" => "bar", "BAR" => "foo"])?,
    )))
}

/// testDotPrefixedParametersAreNotAccessibleInDumpedContainer
fn dot_prefixed() -> Result<ContainerBuilder> {
    with_parameters(&[
        (".build_param", "internal_value"),
        ("regular_param", "public_value"),
    ])
}

/// testDumpedBase64EnvParameters (`base64_encode('world')`)
fn base64_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[("env(foo)", "d29ybGQ="), ("hello", "%env(base64:foo)%")])
}

/// testDumpedCsvEnvParameters
fn csv_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[("env(foo)", "foo,bar"), ("hello", "%env(csv:foo)%")])
}

/// testDumpedDefaultEnvParameters
fn default_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[
        ("fallback_param", "baz"),
        ("fallback_env", "%env(foobar)%"),
        ("env(foobar)", "foobaz"),
        ("env(foo)", "{\"foo\": \"bar\"}"),
        ("hello", "%env(default:fallback_param:bar)%"),
        ("hello-bar", "%env(default:fallback_env:key:baz:json:foo)%"),
    ])
}

/// testDumpedJsonEnvParameters
fn json_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[
        ("env(foo)", "[\"foo\",\"bar\"]"),
        ("env(bar)", "null"),
        ("hello", "%env(json:foo)%"),
        ("hello-bar", "%env(json:bar)%"),
    ])
}

/// testDumpedQueryEnvParameters
fn query_string_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[
        ("env(foo)", "foo=bar&baz[]=qux"),
        ("hello", "%env(query_string:foo)%"),
    ])
}

/// testDumpedUrlEnvParameters
fn url_parameters() -> Result<ContainerBuilder> {
    with_parameters(&[
        (
            "env(foo)",
            "postgres://user@localhost:5432/database?sslmode=disable",
        ),
        ("hello", "%env(url:foo)%"),
    ])
}

/// testCustomEnvParameters (`str_rot13('world')`)
fn rot13_parameters() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.set_parameter("env(foo)", "jbeyq")?;
    container.set_parameter("hello", "%env(rot13:foo)%")?;
    container
        .register(ROT13_ENV_VAR_PROCESSOR, None)?
        .add_tag("container.env_var_processor", PhpArray::new())
        .set_public(true);
    compiled(container)
}

/// testCircularDynamicEnv
fn circular_dynamic_env() -> Result<ContainerBuilder> {
    with_parameters(&[("foo", "%bar%"), ("bar", "%env(resolve:DUMMY_ENV_VAR)%")])
}

/// testScalarService
fn scalar_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("string"))?
        .set_factory(Value::Array(PhpArray::list([
            Value::from(SCALAR_FACTORY),
            Value::from("getSomeValue"),
        ])));
    container
        .register("bar", Some("stdClass"))?
        .set_property("foo", Reference::new("foo"))
        .set_public(true);
    compiled(container)
}

/// testPrivateWithIgnoreOnInvalidReference
fn private_with_ignore_on_invalid_reference() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register("not_invalid", Some("BazClass"))?;
    container
        .register("bar", Some("BarClass"))?
        .set_public(true)
        .add_method_call(
            "setBaz",
            PhpArray::list([Value::from(Reference::with_behavior(
                "not_invalid",
                InvalidBehavior::Ignore,
            ))]),
            false,
        )?;
    compiled(container)
}

/// testSyntheticServiceWithNullOnInvalidReference
fn synthetic_null_on_invalid() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("synthetic_service", Some("stdClass"))?
        .set_public(true)
        .set_synthetic(true);
    let reference = || Reference::with_behavior("synthetic_service", InvalidBehavior::Null);
    container
        .register("bar", Some("stdClass"))?
        .set_public(true)
        .set_shared(false)
        .set_property("synth", reference())
        .set_property("synth2", reference());
    compiled(container)
}

/// testAliasCanBeFoundInTheDumpedContainerWhenBothTheAliasAndTheServiceArePublic
pub fn public_alias() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))?
        .set_public(true);
    container.set_alias("bar", "foo")?.set_public(true);
    compiled(container)
}

/// testDumpHandlesLiteralClassWithRootNamespace
fn literal_class_with_root_namespace() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("\\stdClass"))?
        .set_public(true);
    compiled(container)
}

/// testDumpHandlesObjectClassNames
fn object_class_name() -> Result<ContainerBuilder> {
    let mut container = with_registry(ContainerBuilder::with_parameter_bag(ParameterBag::new(
        &php_array!["class" => "stdClass"],
    )?));
    container.set_definition("foo", Definition::new(Some("%class%"), PhpArray::new()))?;
    container
        .set_definition(
            "bar",
            Definition::new(
                Some("stdClass"),
                PhpArray::list([Value::from(Reference::new("foo"))]),
            ),
        )?
        .set_public(true);
    compiled(container)
}

/// The `bar` service of the deprecated public service tests.
fn deprecated_public_bar(container: &mut ContainerBuilder) -> Result<()> {
    container
        .register("bar", Some("BarClass"))?
        .set_public(true)
        .add_tag(
            "container.private",
            php_array!["package" => "foo/bar", "version" => "3.8"],
        );
    Ok(())
}

/// testDirectlyAccessingDeprecatedPublicService
fn directly_accessing_deprecated_public_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    deprecated_public_bar(&mut container)?;
    compiled(container)
}

/// testReferencingDeprecatedPublicService
fn referencing_deprecated_public_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    deprecated_public_bar(&mut container)?;
    container
        .register("bar_user", Some("BarUserClass"))?
        .set_public(true)
        .add_argument(Reference::new("bar"));
    compiled(container)
}

/// testDeprecatedAliasWithUnsupportedCharacters
fn deprecated_alias_with_unsupported_characters() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo*/target", Some("stdClass"))?
        .set_public(true);
    container
        .set_alias("foo*/alias", "foo*/target")?
        .set_public(true)
        .set_deprecated("foo/bar", "1.0", "")?;
    compiled(container)
}

/// testInitializePropertiesBeforeMethodCalls
fn properties_before_method_calls() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))?
        .set_public(true);
    container
        .register("bar", Some("MethodCallClass"))?
        .set_public(true)
        .set_property("simple", "bar")
        .set_property("complex", Reference::new("foo"))
        .add_method_call("callMe", PhpArray::new(), false)?;
    compiled(container)
}

/// An inline `stdClass` definition with these properties.
fn inline_std_class(properties: &[(&str, Value)]) -> Value {
    let definition = Definition::new(Some("stdClass"), PhpArray::new());
    for (name, value) in properties {
        definition.set_property(name, value.clone());
    }
    Value::from(definition)
}

/// testDeepServiceGraph: `yaml/services_deep_graph.yml`, built here.
fn deep_graph() -> Result<ContainerBuilder> {
    let mut container = builder();
    let b = inline_std_class(&[("p2", inline_std_class(&[("p3", inline_std_class(&[]))]))]);
    container
        .register("foo", Some(FOO_FOR_DEEP_GRAPH))?
        .set_public(true)
        .add_argument(Reference::new("bar"))
        .add_argument(b);
    let p5 = Definition::new(
        Some("stdClass"),
        PhpArray::list([Value::from(Reference::new("foo"))]),
    );
    container
        .register("bar", Some("stdClass"))?
        .set_public(true)
        .set_property("p5", Value::from(p5));
    compiled(container)
}

/// `[$class, $method]`.
fn callable(class: &str, method: &str) -> Value {
    Value::Array(PhpArray::list([Value::from(class), Value::from(method)]))
}

/// testDumpedContainerEvictsCircularServicesOnFailure
fn evict_circular() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("a", Some(CIRCULAR_SETTER_A))?
        .set_public(true)
        .add_method_call(
            "setB",
            PhpArray::list([Value::from(Reference::new("b"))]),
            false,
        )?;
    container
        .register("b", Some(CIRCULAR_SETTER_B))?
        .set_public(true)
        .add_method_call(
            "setA",
            PhpArray::list([Value::from(Reference::new("a"))]),
            false,
        )?
        .set_configurator(callable(FAILS_ONCE_CONFIGURATOR, "configure"));
    compiled(container)
}

/// testDumpedContainerEvictsPrivateSharedServiceOnFailure
fn evict_private() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("failer", Some(FAILING_SETUP))?
        .add_method_call("fail", PhpArray::new(), false)?;
    for consumer in ["consumer1", "consumer2"] {
        container
            .register(consumer, Some("stdClass"))?
            .set_public(true)
            .set_property("failer", Reference::new("failer"));
    }
    compiled(container)
}

/// testDumpedContainerEvictsSharedServiceOnConfiguratorFailure
fn evict_configurator() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))?
        .set_public(true)
        .set_configurator(callable(FAILING_SETUP, "failToConfigure"));
    compiled(container)
}

/// testDumpedContainerEvictsSharedServiceOnPropertyTypeError
fn evict_property_type_error() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(FAILING_SETUP))?
        .set_public(true)
        .set_property("count", "not-a-number");
    compiled(container)
}

/// testDumpedContainerEvictsSharedServiceOnMethodCallFailure
fn evict_method_call() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(FAILING_SETUP))?
        .set_public(true)
        .add_method_call("fail", PhpArray::new(), false)?;
    compiled(container)
}

/// testDumpedContainerEvictsWitherServiceOnSetupFailure
fn evict_wither() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("wither", Some(WITHER_FAILING_SETUP))?
        .set_public(true)
        .add_method_call("withNothing", PhpArray::new(), true)?
        .add_method_call("fail", PhpArray::new(), false)?;
    compiled(container)
}

/// testPercentSpansWithWhitespaceAreNotParameters
pub fn percent_spans_with_whitespace() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.set_parameter("foo", "bar")?;
    container
        .register("foo", Some("ArrayObject"))?
        .set_public(true)
        .add_argument(Value::Array(PhpArray::list(
            [
                "50% of 100%",
                "%a b%",
                "%a\tb%",
                "%a\nb%",
                "x%a\x0cb%y",
                "50%\n%%x",
                "%foo% is 50% of 100%% and %%foo%%",
            ]
            .map(Value::from),
        )));
    compiled(container)
}

/// testCircularWitherWithBackslashesInServiceIdIsShared
fn circular_wither_backslashes() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("a\\\\b", Some(CIRCULAR_WITHER))?
        .set_public(true)
        .add_method_call(
            "withB",
            PhpArray::list([Value::from(Reference::new("c"))]),
            true,
        )?;
    container
        .register("c", Some(CIRCULAR_SETTER_B))?
        .set_public(true)
        .add_method_call(
            "setA",
            PhpArray::list([Value::from(Reference::new("a\\\\b"))]),
            false,
        )?;
    compiled(container)
}

/// testClosureOfStaticMethodString
fn closure_of_static_method_string() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("closure", Some("Closure"))?
        .set_public(true)
        .set_factory(callable("Closure", "fromCallable"))
        .set_arguments(PhpArray::list([Value::from(format!(
            "{BAR_TAG_CLASS}::getDefaultFooName"
        ))]));
    compiled(container)
}

/// `[new Reference($target), $method]`.
fn reference_callable(target: &str, method: &str) -> Value {
    Value::Array(PhpArray::list([
        Value::from(Reference::new(target)),
        Value::from(method),
    ]))
}

/// testLazyClosure
fn lazy_closure() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("closure1", Some("Closure"))?
        .set_public(true)
        .set_factory(callable("Closure", "fromCallable"))
        .set_lazy(true)
        .set_arguments(PhpArray::list([reference_callable("foo", "cloneFoo")]));
    container
        .register("closure2", Some("Closure"))?
        .set_public(true)
        .set_factory(callable("Closure", "fromCallable"))
        .set_lazy(true)
        .set_arguments(PhpArray::list([reference_callable("foo_void", "__invoke")]));
    container.register("foo", Some(COMPILER_FOO))?;
    container.register("foo_void", Some(COMPILER_FOO_VOID))?;
    compiled(container)
}

/// testClosureProxy
fn closure_proxy() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("closure_proxy", Some(SINGLE_METHOD_INTERFACE))?
        .set_public(true)
        .set_factory(callable("Closure", "fromCallable"))
        .set_arguments(PhpArray::list([reference_callable("foo", "cloneFoo")]))
        .set_lazy(true);
    container.register("foo", Some(COMPILER_FOO))?;
    compiled(container)
}

/// `LazyClosureTest`'s lazy `Closure::fromCallable()` services of
/// `target`: `(id, class, method)` each.
fn lazy_closures(target: &str, services: &[(&str, &str, &str)]) -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register("target", Some(target))?.set_public(true);
    for (id, class, method) in services {
        container
            .register(id, Some(class))?
            .set_public(true)
            .set_factory(callable("Closure", "fromCallable"))
            .set_arguments(PhpArray::list([reference_callable("target", method)]))
            .set_lazy(true);
    }
    compiled(container)
}

/// `LazyClosureTest::testLazyClosureWithStaticMethod`
pub fn lazy_closure_static_method() -> Result<ContainerBuilder> {
    lazy_closures(
        INHERITED_STATIC_CALLABLE,
        &[
            ("closure", "Closure", "create"),
            ("adapter", FUNCTIONAL_INTERFACE, "create"),
        ],
    )
}

/// `LazyClosureTest::testLazyClosureWithStaticInNullableOrUnionReturnType`
pub fn lazy_closure_static_in_nullable_or_union() -> Result<ContainerBuilder> {
    lazy_closures(
        INHERITED_STATIC_CALLABLE,
        &[
            ("nullable", "Closure", "createOrNull"),
            ("union", "Closure", "createOrFalse"),
        ],
    )
}

/// `LazyClosureTest::testLazyClosureWithNeverReturnType`
pub fn lazy_closure_never_return_type() -> Result<ContainerBuilder> {
    lazy_closures(
        NEVER_RETURNING_CALLABLE,
        &[
            ("closure", "Closure", "__invoke"),
            ("adapter", NEVER_RETURNING_INTERFACE, "__invoke"),
        ],
    )
}

/// An inline lazy `Closure::fromCallable([new Reference($target),
/// 'count'])` definition.
fn inline_lazy_count(target: &str) -> Value {
    let definition = Definition::new(Some("Closure"), PhpArray::new());
    definition
        .set_factory(callable("Closure", "fromCallable"))
        .set_lazy(true)
        .set_arguments(PhpArray::list([reference_callable(target, "count")]));
    definition.to_value()
}

/// testLazyClosureInCircularReference
pub fn lazy_closure_in_circular_reference() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("ArrayObject"))?
        .set_public(true)
        .add_argument(Value::Array(PhpArray::list([ServiceClosureArgument::new(
            Value::from(Reference::new("bar")),
        )
        .to_value()])));
    container
        .register("bar", Some("ArrayObject"))?
        .set_public(true)
        .add_argument(Value::Array(PhpArray::list([inline_lazy_count("foo")])));
    compiled(container)
}

/// testLazyClosureInConstructorCircularReference
pub fn lazy_closure_in_constructor_circular_reference() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("ArrayObject"))?
        .set_public(true)
        .add_argument(Value::Array(PhpArray::list([inline_lazy_count("bar")])));
    container
        .register("bar", Some("ArrayObject"))?
        .set_public(true)
        .add_argument(Value::Array(PhpArray::list([Value::from(Reference::new(
            "foo",
        ))])));
    compiled(container)
}

/// testCallableAdapterConsumer
fn callable_adapter_consumer() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register("foo", Some(COMPILER_FOO))?;
    container
        .register("bar", Some(CALLABLE_ADAPTER_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testLazyAutowireAttribute
fn lazy_autowire_attribute() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(COMPILER_FOO))?
        .set_public(true);
    container.set_alias(COMPILER_FOO, "foo")?;
    container
        .register("bar", Some(LAZY_SERVICE_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testLazyAutowireAttributeOnAlreadyLazyService
fn lazy_autowire_attribute_already_lazy() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(COMPILER_FOO))?
        .set_public(true)
        .set_lazy(true);
    container.set_alias(COMPILER_FOO, "foo")?;
    container
        .register("bar", Some(LAZY_SERVICE_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testLazyAutowireAttributeWithNullableIntersection
pub fn lazy_autowire_attribute_with_nullable_intersection() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(A_AND_I_INTERFACE_IMPLEMENTATION))?
        .set_public(true);
    container.set_alias(A_INTERFACE, "foo")?;
    container.set_alias(I_INTERFACE, "foo")?;
    container
        .register("bar", Some(NULLABLE_INTERSECTION_LAZY_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testDedupLazyProxyWithDifferentInterfaces
fn dedup_lazy_proxy_interfaces() -> Result<ContainerBuilder> {
    let mut container = builder();
    for (id, interface) in [("foo", E_INTERFACE), ("bar", I_INTERFACE)] {
        container
            .register(id, Some(COMPILER_F))?
            .set_lazy(true)
            .set_public(true)
            .add_tag("proxy", php_array!["interface" => interface]);
    }
    compiled(container)
}

/// testLazyAutowireAttributeWithMissingNullableService
pub fn lazy_autowire_attribute_with_missing_nullable_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("bar", Some(NULLABLE_LAZY_SERVICE_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testCurrentFactoryInlining
fn current_factory_inlining() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register(FOO, None)?;
    container
        .register("inlined_current", Some(FOO))?
        .set_factory("current")
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            Value::from(Reference::new(FOO)),
        ]))]));
    container
        .register("not_inlined_current", Some(FOO))?
        .set_factory("current")
        .set_public(true)
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            Value::from(Reference::new(FOO)),
            Value::Int(123),
        ]))]));
    compiled(container)
}

/// testTaggedIteratorServicesRemainSharedWhenUsedByFactory
fn tagged_iterator_factory() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("tagged_service", Some(TAGGED_ITERATOR_SERVICE))?
        .add_tag("tag1", PhpArray::new());
    container
        .register("wrapper", Some(TAGGED_ITERATOR_WRAPPER))?
        .set_factory(Value::Array(PhpArray::list([
            Value::from(Reference::new("wrapper_factory")),
            Value::from("create"),
        ])))
        .set_public(true);
    container
        .register("wrapper_factory", Some(TAGGED_ITERATOR_WRAPPER_FACTORY))?
        .set_arguments(PhpArray::list([IteratorArgument::tagged(
            "tag1",
            None,
            false,
            Vec::new(),
            true,
        )
        .to_value()]));
    compiled(container)
}

/// testEnvExpressionFunction
fn env_expression_function() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("bar", Some("BarClass"))?
        .set_public(true)
        .set_property("foo", Expression::object("env(\"BAR_FOO\")"));
    compiled(container)
}

/// testExpressionInFactory
fn expression_in_factory() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))?
        .set_public(true)
        .set_property("bar", Value::from(Reference::new("bar")));
    container
        .register("bar", Some("string"))?
        .set_factory(Value::from("@=arg(0) + args.get(0) + args.count()"))
        .add_argument(Value::Int(123));
    compiled(container)
}

/// testDumpedContainerSharesBeforeSetupOnExpressionSelfReference
fn expression_self_reference() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("configuration", Some(EXPRESSION_SELF_REFERENCE))?
        .set_public(true)
        .add_method_call(
            "setStrategy",
            PhpArray::list([Value::from(Reference::new("strategy"))]),
            false,
        )?;
    container
        .register("strategy", Some(EXPRESSION_SELF_REFERENCE_STRATEGY))?
        .add_argument(Value::from(Reference::new("locator")));
    container
        .register("locator", Some(EXPRESSION_SELF_REFERENCE_LOCATOR))?
        .add_argument(Expression::object(
            "service(\"configuration\").getDirectory()",
        ));
    compiled(container)
}

/// testWitherWithStaticReturnType
fn wither_static_return_type() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register(COMPILER_FOO, None)?;
    container
        .register("wither", Some(WITHER_STATIC_RETURN_TYPE))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testAutowireCallableWithServiceLocator
fn autowire_callable_with_service_locator() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register(MY_INLINE_SERVICE, Some(MY_INLINE_SERVICE))?;
    container.register("stdClass", Some("stdClass"))?;
    container
        .register(LISTENER1, Some(LISTENER1))?
        .set_autowired(true);
    container
        .register(LISTENER2, Some(LISTENER2))?
        .set_autowired(true);
    let typed = |class: &str| {
        Value::from(Reference::typed(
            class,
            class,
            InvalidBehavior::Exception,
            None,
            PhpArray::new(),
        ))
    };
    container
        .register(LISTENER_RESOLVER, Some(LISTENER_RESOLVER))?
        .add_argument(
            ServiceLocatorArgument::new(
                php_array![LISTENER1 => typed(LISTENER1), LISTENER2 => typed(LISTENER2)],
            )
            .to_value(),
        )
        .set_public(true);
    compiled(container)
}

/// testAutowireClosure
fn autowire_closure() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.set_parameter("env(FOO)", "foo")?;
    container.set_parameter("env(BAR)", "foo")?;
    container.set_parameter("env(HOST)", "example.com")?;
    container.set_parameter("env(PORT)", "6379")?;
    container.set_parameter("dsn_template", "redis://%env(HOST)%:%env(PORT)%")?;
    container
        .register("foo", Some(COMPILER_FOO))?
        .set_public(true);
    container
        .register("my_callable", Some(MY_CALLABLE))?
        .set_public(true);
    container
        .register("baz", Some("Closure"))?
        .set_factory(callable("Closure", "fromCallable"))
        .set_arguments(php_array!["var_dump"])
        .set_public(true);
    container
        .register("bar", Some(LAZY_CLOSURE_CONSUMER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testInlineAdapterConsumer
fn inline_adapter_consumer() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.set_parameter("someParam", 123)?;
    container
        .register("factory", Some(MY_FACTORY))?
        .set_autowired(true);
    container
        .register("inlineService", Some(MY_INLINE_SERVICE))?
        .set_autowired(true);
    container
        .register(INLINE_ADAPTER_CONSUMER, None)?
        .set_public(true)
        .set_autowired(true);
    for id in ["foo", "bar"] {
        container
            .register(id, Some(INLINE_ADAPTER_CONSUMER))?
            .set_public(true)
            .set_autowired(true);
    }
    compiled(container)
}

/// testLazyWither (`shared`) and testLazyWitherNonShared
fn lazy_wither_of(shared: bool) -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register(COMPILER_FOO, None)?;
    container
        .register("wither", Some(WITHER))?
        .set_shared(shared)
        .set_lazy(true)
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testLazyWither
fn lazy_wither() -> Result<ContainerBuilder> {
    lazy_wither_of(true)
}

/// testLazyWitherNonShared
fn lazy_wither_non_shared() -> Result<ContainerBuilder> {
    lazy_wither_of(false)
}

/// testWitherAttribute
fn wither_attribute() -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register(COMPILER_FOO, None)?.set_autowired(true);
    container
        .register("wither", Some(WITHER))?
        .set_public(true)
        .set_autowired(true);
    compiled(container)
}

/// testCloningLazyGhostWithDependency and testCloningProxyWithDependency
fn cloning_with_dependency(proxy: bool) -> Result<ContainerBuilder> {
    let mut container = builder();
    container.register("dependency", Some("stdClass"))?;
    let definition = container.register(DEPENDENCY_CONTAINER, Some(DEPENDENCY_CONTAINER))?;
    definition
        .add_argument(Reference::new("dependency"))
        .set_lazy(true);
    if proxy {
        definition.add_tag(
            "proxy",
            php_array!["interface" => DEPENDENCY_CONTAINER_INTERFACE],
        );
    }
    definition.set_public(true);
    compiled(container)
}

/// testCloningLazyGhostWithDependency
fn cloning_lazy_ghost_with_dependency() -> Result<ContainerBuilder> {
    cloning_with_dependency(false)
}

/// testCloningProxyWithDependency
fn cloning_proxy_with_dependency() -> Result<ContainerBuilder> {
    cloning_with_dependency(true)
}

/// testDumpHandlesEnumeration
fn enumeration() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some(FOO_CLASS_WITH_ENUM_ATTRIBUTE))?
        .set_public(true)
        .add_argument(foo_unit_enum("BAR"));
    container
        .register("bar", Some("stdClass"))?
        .set_public(true)
        .add_argument("%unit_enum%")
        .add_argument("%enum_array%");
    container.set_parameter("unit_enum", foo_unit_enum("BAR"))?;
    container.set_parameter(
        "enum_array",
        php_array![foo_unit_enum("BAR"), foo_unit_enum("FOO")],
    )?;
    compiled(container)
}

/// testUninitializedSyntheticReference
fn uninitialized_synthetic_reference() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo", Some("stdClass"))?
        .set_public(true)
        .set_synthetic(true);
    container
        .register("bar", Some("stdClass"))?
        .set_public(true)
        .set_shared(false)
        .set_property(
            "foo",
            Value::from(Reference::with_behavior(
                "foo",
                InvalidBehavior::IgnoreUninitialized,
            )),
        );
    compiled(container)
}

/// testUninitializedReference (`containers/container_uninitialized_ref.php`)
fn uninitialized_reference() -> Result<ContainerBuilder> {
    let uninitialized = |id: &str| {
        Value::from(Reference::with_behavior(
            id,
            InvalidBehavior::IgnoreUninitialized,
        ))
    };
    let mut container = builder();
    container
        .register("foo1", Some("stdClass"))?
        .set_public(true);
    container.register("foo2", Some("stdClass"))?;
    container.register("foo3", Some("stdClass"))?;
    container
        .register("baz", Some("stdClass"))?
        .set_property("foo3", Value::from(Reference::new("foo3")))
        .set_public(true);
    let mut iter = PhpArray::new();
    for id in ["foo1", "foo2", "foo3"] {
        iter.insert(id, uninitialized(id));
    }
    container
        .register("bar", Some("stdClass"))?
        .set_property("foo1", uninitialized("foo1"))
        .set_property("foo2", uninitialized("foo2"))
        .set_property("foo3", uninitialized("foo3"))
        .set_property(
            "closures",
            Value::Array(PhpArray::list(
                ["foo1", "foo2", "foo3"]
                    .map(|id| ServiceClosureArgument::new(uninitialized(id)).to_value()),
            )),
        )
        .set_property("iter", IteratorArgument::new(iter).to_value())
        .set_public(true);
    compiled(container)
}

/// testServiceLocatorArgument
/// (`containers/container_service_locator_argument.php`)
fn service_locator_argument() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("foo1", Some("stdClass"))?
        .set_public(true);
    container.register("foo2", Some("stdClass"))?;
    container
        .register("foo3", Some("stdClass"))?
        .set_shared(false);
    container
        .register("foo4", Some("stdClass"))?
        .add_error(DefinitionError::Text("BOOM".to_owned()));
    container
        .register("foo5", Some("stdClass"))?
        .set_public(true)
        .set_synthetic(true);
    let mut services = PhpArray::new();
    services.insert("foo1", Value::from(Reference::new("foo1")));
    services.insert("foo2", Value::from(Reference::new("foo2")));
    services.insert("foo3", Value::from(Reference::new("foo3")));
    services.insert(
        "foo4",
        Value::from(Reference::with_behavior(
            "foo4",
            InvalidBehavior::RuntimeException,
        )),
    );
    services.insert(
        "foo5",
        Value::from(Reference::with_behavior(
            "foo5",
            InvalidBehavior::IgnoreUninitialized,
        )),
    );
    container
        .register("bar", Some("stdClass"))?
        .set_property("locator", ServiceLocatorArgument::new(services).to_value())
        .set_public(true);
    compiled(container)
}

/// testDecoratedFactoryServiceKeepsReentrantInstance
fn reentrant_service() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("decorated_service", Some("stdClass"))?
        .set_public(true);
    let mut locator = PhpArray::new();
    locator.insert(
        "decorated_service",
        Value::from(Reference::new("decorated_service")),
    );
    container
        .register("decorated_service.reentrant", Some("stdClass"))?
        .set_public(true)
        .set_decorated_service(
            Some("decorated_service"),
            None,
            0,
            InvalidBehavior::Exception,
        )?
        .set_factory(Value::Array(PhpArray::list([
            Value::from(REENTRANT_FACTORY),
            Value::from("create"),
        ])))
        .set_arguments(PhpArray::list([
            ServiceLocatorArgument::new(locator).to_value(),
            Value::from(Reference::new("decorated_service.reentrant.inner")),
        ]));
    compiled(container)
}

/// testEnvParameter (`yaml/services26.yml`, with `env(json_file)` set to
/// a copy of `array.json`)
fn env_parameters() -> Result<ContainerBuilder> {
    let mut container = builder();
    for (name, value) in [
        ("project_dir", "/foo/bar"),
        ("env(FOO)", "foo"),
        ("env(DB)", "sqlite://%%project_dir%%/var/data.db"),
        ("bar", "%env(FOO)%"),
        ("baz", "%env(int:Baz)%"),
        ("json", "%env(json:file:json_file)%"),
        ("db_dsn", "%env(resolve:DB)%"),
        (
            "env(json_file)",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/array.json"),
        ),
    ] {
        container.set_parameter(name, value)?;
    }
    container
        .register("test", Some("%env(FOO)%"))?
        .set_public(true)
        .set_arguments(PhpArray::list([
            Value::from("%env(Bar)%"),
            Value::from("foo%bar%baz"),
            Value::from("%baz%"),
        ]));
    let mut bindings = PhpArray::new();
    bindings.insert(
        "$quz",
        BoundArgument::new(Value::from("%env(QUZ)%"), true, SERVICE_BINDING, None).to_value(),
    );
    container
        .register("bar", Some(FIXTURES_BAR))?
        .set_public(true)
        .set_bindings(&bindings);
    compiled(container)
}

/// testLazyArgumentProvideGenerator
fn lazy_argument_provide_generator() -> Result<ContainerBuilder> {
    let mut container = builder();
    container
        .register("lazy_referenced", Some("stdClass"))?
        .set_public(true);
    let mut values = PhpArray::new();
    values.insert("k1", Value::from(Reference::new("lazy_referenced")));
    values.insert("k2", Value::from(Reference::new("service_container")));
    container
        .register("lazy_context", Some("LazyContext"))?
        .set_public(true)
        .set_arguments(PhpArray::list([
            IteratorArgument::new(values).to_value(),
            IteratorArgument::new(PhpArray::new()).to_value(),
        ]));
    compiled(container)
}

/// The scenarios `build.rs` compiles, one module each.
pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        name: "lazy_autowire_attribute_already_lazy",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Autowire_Attribute_Already_Lazy",
        build: lazy_autowire_attribute_already_lazy,
    },
    Scenario {
        name: "lazy_autowire_attribute_with_nullable_intersection",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Autowire_Attribute_With_Nullable_Intersection",
        build: lazy_autowire_attribute_with_nullable_intersection,
    },
    Scenario {
        name: "dedup_lazy_proxy_interfaces",
        class: "Symfony_DI_PhpDumper_Service_Dedup_Lazy_Proxy_Interfaces",
        build: dedup_lazy_proxy_interfaces,
    },
    Scenario {
        name: "lazy_autowire_attribute_with_missing_nullable_service",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Autowire_Attribute_With_Missing_Nullable_Service",
        build: lazy_autowire_attribute_with_missing_nullable_service,
    },
    Scenario {
        name: "lazy_autowire_attribute",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Autowire_Attribute",
        build: lazy_autowire_attribute,
    },
    Scenario {
        name: "callable_adapter_consumer",
        class: "Symfony_DI_PhpDumper_Test_Callable_Adapter_Consumer",
        build: callable_adapter_consumer,
    },
    Scenario {
        name: "lazy_closure_in_circular_reference",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Closure_In_Circular_Reference",
        build: lazy_closure_in_circular_reference,
    },
    Scenario {
        name: "lazy_closure_in_constructor_circular_reference",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Closure_In_Constructor_Circular_Reference",
        build: lazy_closure_in_constructor_circular_reference,
    },
    Scenario {
        name: "lazy_closure_static_method",
        class: "Symfony_DI_LazyClosure_StaticMethod",
        build: lazy_closure_static_method,
    },
    Scenario {
        name: "lazy_closure_static_in_nullable_or_union",
        class: "Symfony_DI_LazyClosure_StaticInNullableOrUnion",
        build: lazy_closure_static_in_nullable_or_union,
    },
    Scenario {
        name: "lazy_closure_never_return_type",
        class: "Symfony_DI_LazyClosure_NeverReturnType",
        build: lazy_closure_never_return_type,
    },
    Scenario {
        name: "lazy_closure",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Closure",
        build: lazy_closure,
    },
    Scenario {
        name: "closure_proxy",
        class: "Symfony_DI_PhpDumper_Test_Closure_Proxy",
        build: closure_proxy,
    },
    Scenario {
        name: "frozen_no_aliases",
        class: "Symfony_DI_PhpDumper_Test_Frozen_No_Aliases",
        build: frozen_no_aliases,
    },
    Scenario {
        name: "parameter_with_mixed_case",
        class: "Symfony_DI_PhpDumper_Test_Parameter_With_Mixed_Case",
        build: parameter_with_mixed_case,
    },
    Scenario {
        name: "dot_prefixed",
        class: "Symfony_DI_PhpDumper_Test_Dot_Prefixed",
        build: dot_prefixed,
    },
    Scenario {
        name: "base64_parameters",
        class: "Symfony_DI_PhpDumper_Test_Base64Parameters",
        build: base64_parameters,
    },
    Scenario {
        name: "csv_parameters",
        class: "Symfony_DI_PhpDumper_Test_CsvParameters",
        build: csv_parameters,
    },
    Scenario {
        name: "default_parameters",
        class: "Symfony_DI_PhpDumper_Test_DefaultParameters",
        build: default_parameters,
    },
    Scenario {
        name: "json_parameters",
        class: "Symfony_DI_PhpDumper_Test_JsonParameters",
        build: json_parameters,
    },
    Scenario {
        name: "query_string_parameters",
        class: "Symfony_DI_PhpDumper_Test_QueryStringParameters",
        build: query_string_parameters,
    },
    Scenario {
        name: "url_parameters",
        class: "Symfony_DI_PhpDumper_Test_UrlParameters",
        build: url_parameters,
    },
    Scenario {
        name: "rot13_parameters",
        class: "Symfony_DI_PhpDumper_Test_Rot13Parameters",
        build: rot13_parameters,
    },
    Scenario {
        name: "circular_dynamic_env",
        class: "testCircularDynamicEnv",
        build: circular_dynamic_env,
    },
    Scenario {
        name: "scalar_service",
        class: "Symfony_DI_PhpDumper_Test_Scalar_Service",
        build: scalar_service,
    },
    Scenario {
        name: "private_with_ignore_on_invalid_reference",
        class: "Symfony_DI_PhpDumper_Test_Private_With_Ignore_On_Invalid_Reference",
        build: private_with_ignore_on_invalid_reference,
    },
    Scenario {
        name: "synthetic_null_on_invalid",
        class: "Symfony_DI_PhpDumper_Test_SyntheticNullOnInvalid",
        build: synthetic_null_on_invalid,
    },
    Scenario {
        name: "public_alias",
        class: "Symfony_DI_PhpDumper_AliasesCanBeFoundInTheDumpedContainer",
        build: public_alias,
    },
    Scenario {
        name: "literal_class_with_root_namespace",
        class: "Symfony_DI_PhpDumper_Test_Literal_Class_With_Root_Namespace",
        build: literal_class_with_root_namespace,
    },
    Scenario {
        name: "object_class_name",
        class: "Symfony_DI_PhpDumper_Test_Object_Class_Name",
        build: object_class_name,
    },
    Scenario {
        name: "directly_accessing_deprecated_public_service",
        class: "Symfony_DI_PhpDumper_Test_Directly_Accessing_Deprecated_Public_Service",
        build: directly_accessing_deprecated_public_service,
    },
    Scenario {
        name: "referencing_deprecated_public_service",
        class: "Symfony_DI_PhpDumper_Test_Referencing_Deprecated_Public_Service",
        build: referencing_deprecated_public_service,
    },
    Scenario {
        name: "deprecated_alias_with_unsupported_characters",
        class: "Symfony_DI_PhpDumper_Test_Deprecated_Alias_With_Unsupported_Characters",
        build: deprecated_alias_with_unsupported_characters,
    },
    Scenario {
        name: "properties_before_method_calls",
        class: "Symfony_DI_PhpDumper_Test_Properties_Before_Method_Calls",
        build: properties_before_method_calls,
    },
    Scenario {
        name: "deep_graph",
        class: "Symfony_DI_PhpDumper_Test_Deep_Graph",
        build: deep_graph,
    },
    Scenario {
        name: "evict_circular",
        class: "Symfony_DI_PhpDumper_Test_Evict_Circular",
        build: evict_circular,
    },
    Scenario {
        name: "evict_private",
        class: "Symfony_DI_PhpDumper_Test_Evict_Private",
        build: evict_private,
    },
    Scenario {
        name: "evict_configurator",
        class: "Symfony_DI_PhpDumper_Test_Evict_Configurator",
        build: evict_configurator,
    },
    Scenario {
        name: "evict_property_type_error",
        class: "Symfony_DI_PhpDumper_Test_Evict_Property_Type_Error",
        build: evict_property_type_error,
    },
    Scenario {
        name: "evict_method_call",
        class: "Symfony_DI_PhpDumper_Test_Evict_Method_Call",
        build: evict_method_call,
    },
    Scenario {
        name: "evict_wither",
        class: "Symfony_DI_PhpDumper_Test_Evict_Wither",
        build: evict_wither,
    },
    Scenario {
        name: "percent_spans_with_whitespace",
        class: "Symfony_DI_PhpDumper_Test_Percent_Spans_With_Whitespace",
        build: percent_spans_with_whitespace,
    },
    Scenario {
        name: "circular_wither_backslashes",
        class: "Symfony_DI_PhpDumper_Test_Circular_Wither_Backslashes",
        build: circular_wither_backslashes,
    },
    Scenario {
        name: "closure_of_static_method_string",
        class: "Symfony_DI_PhpDumper_Test_Closure_Of_Static_Method_String",
        build: closure_of_static_method_string,
    },
    Scenario {
        name: "current_factory_inlining",
        class: "Symfony_DI_PhpDumper_Service_CurrentFactoryInlining",
        build: current_factory_inlining,
    },
    Scenario {
        name: "tagged_iterator_factory",
        class: "Symfony_DI_PhpDumper_Test_Tagged_Iterator_Factory",
        build: tagged_iterator_factory,
    },
    Scenario {
        name: "env_expression_function",
        class: "Symfony_DI_PhpDumper_Test_Env_Expression_Function",
        build: env_expression_function,
    },
    Scenario {
        name: "expression_in_factory",
        class: "Symfony_DI_PhpDumper_Test_Expression_In_Factory",
        build: expression_in_factory,
    },
    Scenario {
        name: "expression_self_reference",
        class: "Symfony_DI_PhpDumper_Test_Expression_Self_Reference",
        build: expression_self_reference,
    },
    Scenario {
        name: "autowire_callable_with_service_locator",
        class: "Symfony_DI_PhpDumper_Test_AutowireCallable_With_ServiceLocator",
        build: autowire_callable_with_service_locator,
    },
    Scenario {
        name: "autowire_closure",
        class: "Symfony_DI_PhpDumper_Test_Autowire_Closure",
        build: autowire_closure,
    },
    Scenario {
        name: "inline_adapter_consumer",
        class: "Symfony_DI_PhpDumper_Test_Inline_Adapter_Consumer",
        build: inline_adapter_consumer,
    },
    Scenario {
        name: "lazy_wither",
        class: "Symfony_DI_PhpDumper_Service_Wither_Lazy",
        build: lazy_wither,
    },
    Scenario {
        name: "lazy_wither_non_shared",
        class: "Symfony_DI_PhpDumper_Service_Wither_Lazy_Non_Shared",
        build: lazy_wither_non_shared,
    },
    Scenario {
        name: "wither_attribute",
        class: "Symfony_DI_PhpDumper_Service_Wither",
        build: wither_attribute,
    },
    Scenario {
        name: "cloning_lazy_ghost_with_dependency",
        class: "Symfony_DI_PhpDumper_Service_CloningLazyGhostWithDependency",
        build: cloning_lazy_ghost_with_dependency,
    },
    Scenario {
        name: "cloning_proxy_with_dependency",
        class: "Symfony_DI_PhpDumper_Service_CloningProxyWithDependency",
        build: cloning_proxy_with_dependency,
    },
    Scenario {
        name: "enumeration",
        class: "Symfony_DI_PhpDumper_Test_Enumeration",
        build: enumeration,
    },
    Scenario {
        name: "wither_static_return_type",
        class: "Symfony_DI_PhpDumper_Service_WitherStaticReturnType",
        build: wither_static_return_type,
    },
    Scenario {
        name: "uninitialized_synthetic_reference",
        class: "Symfony_DI_PhpDumper_Test_UninitializedSyntheticReference",
        build: uninitialized_synthetic_reference,
    },
    Scenario {
        name: "uninitialized_reference",
        class: "Symfony_DI_PhpDumper_Test_Uninitialized_Reference",
        build: uninitialized_reference,
    },
    Scenario {
        name: "service_locator_argument",
        class: "Symfony_DI_PhpDumper_Service_Locator_Argument",
        build: service_locator_argument,
    },
    Scenario {
        name: "reentrant_service",
        class: "Symfony_DI_PhpDumper_Test_Reentrant_Service",
        build: reentrant_service,
    },
    Scenario {
        name: "env_parameters",
        class: "Symfony_DI_PhpDumper_Test_EnvParameters",
        build: env_parameters,
    },
    Scenario {
        name: "lazy_argument_provide_generator",
        class: "Symfony_DI_PhpDumper_Test_Lazy_Argument_Provide_Generator",
        build: lazy_argument_provide_generator,
    },
];
