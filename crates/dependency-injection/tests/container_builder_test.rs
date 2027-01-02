//! Tests/ContainerBuilderTest.php at symfony/dependency-injection
//! v8.2.3. Names and assertions are PHPUnit's. Fixture classes are
//! class metadata; `ProjectExtension` is a Rust extension; stubbed passes
//! do nothing. `$_ENV`/`$_SERVER` are a map read by `EnvFixture`, which
//! stands for `EnvVarProcessor`'s plain-name lookup (`$_ENV`, then
//! `$_SERVER` except `HTTP_*`, then the `env(NAME)` default). Tests that
//! read the upstream fixture files skip, with a note, when `upstream/`
//! is not fetched.
//!
//! `$container->compile()` is `support::compile()`: the default passes.
//! The env
//! tests that compile read env vars through `support::EnvProcessor`
//! (`EnvVarProcessor`, with `putenv()` on its own `getenv()` table);
//! testEnvInId builds `Fixtures/containers/container_env_in_id.php`'s
//! container in Rust.
//!
//! Object creation (`get()` of a definition) uses Rust constructors in
//! the class registry (`create_fixtures()`), for the fixture classes the
//! tests create. testAlmostCircular is in
//! fixtures/php-dumper/tests/almost_circular_test.rs, with the fixture
//! container it shares with `PhpDumperTest`.
//!
//! Pending, by reason:
//!
//! - needs typed properties (a `TypeError` on assignment):
//!   testGetEvictsSharedServiceWhenPropertyInjectionFails;
//! - needs lazy proxies or `Closure::fromCallable()` of a static method
//!   or adapting a callable to an interface:
//!   testCreateLazyProxy,
//!   testCreateLazyProxyForInlineDefinition, testClosureProxy,
//!   testClosureProxyWithStaticMethod, testLazyClosure;
//!
//! Upstream: symfony/dependency-injection Tests/ContainerBuilderTest.php
#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::too_many_lines,
    clippy::disallowed_names
)]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_dependency_injection::argument::rewindable_generator::RewindableGenerator;
use php2rs_rustfony_dependency_injection::argument::{
    AbstractArgument, IteratorArgument, LazyProxyArgument, ServiceClosureArgument,
    ServiceLocatorArgument, TaggedClassMapArgument,
};
use php2rs_rustfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassKind, ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
    MethodMetadata, ParameterMetadata, PropertyMetadata, Reflector,
};
use php2rs_rustfony_dependency_injection::closure::Closure;
use php2rs_rustfony_dependency_injection::compiler::{CompilerPassInterface, Pass, PassType};
use php2rs_rustfony_dependency_injection::container_builder::{
    AttributeConfigurator, EnvFormat, EnvVarResolver, TrackContents,
};
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::service_locator::ServiceLocator;
use php2rs_rustfony_dependency_injection::service_object::{ServiceObject, call_method};
use php2rs_rustfony_dependency_injection::{
    Alias, ContainerBuilder, Definition, DefinitionError, Error, ErrorKind, InvalidBehavior,
    ParameterBag, Reference, Result,
};
use symfony_config::resource::{DirectoryResource, FileResource, ResourceInterface};
use symfony_deprecation_contracts::collect;
use symfony_expression_language::Expression;

use crate::support;

const CONTAINER_INTERFACE: &str = "Symfony\\Component\\DependencyInjection\\ContainerInterface";

fn s(text: &str) -> Value {
    Value::from(text)
}

fn std_class() -> Value {
    StdClass::object(PhpArray::new())
}

fn upstream_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/dependency-injection/Tests");
    if dir.is_dir() {
        Some(dir)
    } else {
        eprintln!("skipped: upstream/ is not fetched (scripts/fetch-upstream.sh)");
        None
    }
}

fn keys(map: &php2rs_rustfony_dependency_injection::IdMap<impl Sized>) -> Vec<String> {
    map.keys().map(String::from).collect()
}

/// `$_ENV` and `$_SERVER`, read as `EnvVarProcessor` reads a plain name.
struct EnvFixture {
    env: HashMap<String, String>,
    server: HashMap<String, String>,
}

impl EnvVarResolver for EnvFixture {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        _get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        assert_eq!("", prefix, "the fixture reads plain names only");
        let found = self.env.get(name).cloned().or_else(|| {
            if name.starts_with("HTTP_") {
                None
            } else {
                self.server.get(name).cloned()
            }
        });
        if let Some(value) = found {
            return Ok(Value::from(value));
        }
        let default = format!("env({name})");
        if !parameters.has(&default) {
            return Err(Error::env_not_found(format!(
                "Environment variable not found: \"{name}\"."
            )));
        }
        parameters.get(&default)
    }
}

/// `Tests/Fixtures/includes/ProjectExtension.php`.
struct ProjectExtension;

impl ExtensionInterface for ProjectExtension {
    fn class(&self) -> &'static str {
        "ProjectExtension"
    }

    fn load(&self, configs: &[Value], configuration: &mut ContainerBuilder) -> Result<()> {
        let list = PhpArray::list(configs.iter().cloned());
        configuration.set_parameter("project.configs", Value::Array(list))?;
        let mut config = PhpArray::new();
        for c in configs.iter().filter_map(Value::as_array) {
            for (k, v) in c.iter() {
                config.insert(k.clone(), v.clone());
            }
        }
        let foo = config
            .get(&Key::from("foo"))
            .cloned()
            .unwrap_or_else(|| s("foobar"));
        configuration
            .register("project.service.bar", Some("FooClass"))?
            .set_public(true);
        configuration.set_parameter("project.parameter.bar", foo.clone())?;
        configuration
            .register("project.service.foo", Some("FooClass"))?
            .set_public(true);
        configuration.set_parameter("project.parameter.foo", foo)?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        "project".to_string()
    }
}

/// `$this->createStub(CompilerPassInterface::class)`.
struct StubPass;

impl CompilerPassInterface for StubPass {
    fn class(&self) -> &'static str {
        "CompilerPassInterfaceStub"
    }

    fn process(&mut self, _container: &mut ContainerBuilder) -> Result<()> {
        Ok(())
    }
}

#[test]
fn testConditionalReferences() {
    type Conditionals = fn(&Value) -> Vec<String>;
    let list = |values: Vec<Value>| Value::Array(PhpArray::list(values));
    for (method, behavior) in [
        (
            ContainerBuilder::get_service_conditionals as Conditionals,
            InvalidBehavior::Ignore,
        ),
        (
            ContainerBuilder::get_initialized_conditionals,
            InvalidBehavior::IgnoreUninitialized,
        ),
    ] {
        let reference = |id: &str| Value::from(Reference::with_behavior(id, behavior));
        let mut input_keys = PhpArray::new();
        input_keys.insert("first", reference("a"));
        input_keys.insert(42, list(vec![reference("a"), reference("b")]));
        let numeric = ["1", "01", "+1", "1.0", "0", "-0", "", "1"];
        let rows: Vec<(&str, Value, Vec<&str>)> = vec![
            ("empty", list(Vec::new()), vec![]),
            ("scalar", s("ignored"), vec![]),
            ("reference", reference("a"), vec!["a"]),
            ("other behavior", Reference::new("a").into(), vec![]),
            (
                "flat duplicates",
                list(vec![reference("a"), reference("a"), reference("b")]),
                vec!["a", "b"],
            ),
            (
                "last child overlap",
                list(vec![
                    reference("a"),
                    list(vec![reference("a"), reference("b")]),
                ]),
                vec!["a", "b"],
            ),
            (
                "nested overlap",
                list(vec![
                    list(vec![reference("a"), reference("a"), reference("b")]),
                    list(vec![reference("b"), reference("c")]),
                ]),
                vec!["a", "b", "c"],
            ),
            ("input keys", Value::Array(input_keys), vec!["a", "b"]),
            (
                "numeric strings",
                list(numeric.map(reference).to_vec()),
                numeric[..7].to_vec(),
            ),
            (
                "arguments",
                list(vec![
                    ServiceClosureArgument::new(reference("a")).into(),
                    IteratorArgument::new(PhpArray::list([reference("b")])).into(),
                ]),
                vec![],
            ),
        ];
        for (name, value, expected) in rows {
            assert_eq!(expected, method(&value), "{behavior:?} {name}");
        }
    }
}

#[test]
fn testDefaultRegisteredDefinitions() {
    let builder = ContainerBuilder::new();

    assert_eq!(1, builder.get_definitions().len());
    assert!(builder.has_definition("service_container"));

    let definition = builder.get_definition("service_container").unwrap();
    assert!(
        !definition.is_child(),
        "assertInstanceOf(Definition::class)"
    );
    assert!(definition.is_synthetic());
    assert_eq!(Some(CONTAINER_INTERFACE.to_string()), definition.class());
}

#[test]
fn testDefinitions() {
    let mut builder = ContainerBuilder::new();
    let definitions = vec![
        ("foo".to_string(), Definition::with_class("Bar\\FooClass")),
        ("bar".to_string(), Definition::with_class("BarClass")),
    ];
    builder.set_definitions(definitions.clone()).unwrap();
    let got = builder.get_definitions();
    assert_eq!(
        vec!["foo", "bar"],
        keys(got),
        "->setDefinitions() sets the service definitions"
    );
    for (id, definition) in &definitions {
        assert!(definition.ptr_eq(got.get(id).unwrap()));
    }
    assert!(
        builder.has_definition("foo"),
        "->hasDefinition() returns true if a service definition exists"
    );
    assert!(
        !builder.has_definition("foobar"),
        "->hasDefinition() returns false if a service definition does not exist"
    );

    let foo = Definition::with_class("FooBarClass");
    builder.set_definition("foobar", foo.clone()).unwrap();
    assert!(
        foo.ptr_eq(&builder.get_definition("foobar").unwrap()),
        "->getDefinition() returns a service definition if defined"
    );
    let foo = Definition::with_class("FooBarClass");
    assert!(
        builder
            .set_definition("foobar", foo.clone())
            .unwrap()
            .ptr_eq(&foo),
        "->setDefinition() implements a fluid interface by returning the service reference"
    );

    let defs = vec![("foobar".to_string(), Definition::with_class("FooBarClass"))];
    builder.add_definitions(defs.clone()).unwrap();
    assert_eq!(
        vec!["foo", "bar", "foobar"],
        keys(builder.get_definitions()),
        "->addDefinitions() adds the service definitions"
    );
    assert!(
        defs[0]
            .1
            .ptr_eq(builder.get_definitions().get("foobar").unwrap())
    );

    let e = builder.get_definition("baz").unwrap_err();
    assert!(
        e.is(&ErrorKind::ServiceNotFound),
        "->getDefinition() throws a ServiceNotFoundException if the service definition does not exist"
    );
    assert_eq!(
        "You have requested a non-existent service \"baz\".",
        e.message(),
        "->getDefinition() throws a ServiceNotFoundException if the service definition does not exist"
    );
}

#[test]
fn testDeprecateParameter() {
    let mut builder = ContainerBuilder::new();
    builder.set_parameter("foo", "bar").unwrap();

    builder
        .deprecate_parameter("foo", "symfony/test", "6.3", None)
        .unwrap();

    let (result, deprecations) = collect(|| builder.get_parameter("foo"));
    result.unwrap();
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert_eq!(
        vec!["Since symfony/test 6.3: The parameter \"foo\" is deprecated."],
        messages
    );
}

#[test]
fn testDeprecateParameterThrowsWhenParameterIsUndefined() {
    let mut builder = ContainerBuilder::new();

    let e = builder
        .deprecate_parameter("foo", "symfony/test", "6.3", None)
        .unwrap_err();
    assert!(e.is(&ErrorKind::ParameterNotFound));
    assert_eq!(
        "You have requested a non-existent parameter \"foo\".",
        e.message()
    );
}

#[test]
fn testRegister() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo", Some("Bar\\FooClass")).unwrap();
    assert!(
        builder.has_definition("foo"),
        "->hasDefinition() returns true if a service definition exists"
    );
    assert!(
        !builder.get_definition("foo").unwrap().is_child(),
        "->getDefinition() returns an instance of Definition"
    );
}

#[test]
fn testRegisterChild() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo", Some("Bar\\FooClass")).unwrap();
    builder.register_child("bar", "foo").unwrap();
    assert!(
        builder.has_definition("bar"),
        "->hasDefinition() returns true if a service definition exists"
    );
    let definition = builder.get_definition("bar").unwrap();
    assert!(
        definition.is_child(),
        "->getDefinition() returns an instance of Definition"
    );
    assert_eq!(
        Some("foo".to_string()),
        definition.parent(),
        "->getParent() returns the id of the parent service"
    );
}

#[test]
fn testAutowire() {
    let mut builder = ContainerBuilder::new();
    builder.autowire("foo", Some("Bar\\FooClass")).unwrap();

    assert!(
        builder.has_definition("foo"),
        "->autowire() registers a new service definition"
    );
    assert!(
        builder.get_definition("foo").unwrap().is_autowired(),
        "->autowire() creates autowired definitions"
    );
}

#[test]
fn testHas() {
    let mut builder = ContainerBuilder::new();
    assert!(
        !builder.has("foo"),
        "->has() returns false if the service does not exist"
    );
    builder.register("foo", Some("Bar\\FooClass")).unwrap();
    assert!(
        builder.has("foo"),
        "->has() returns true if a service definition exists"
    );
    builder.set("bar", Some(std_class())).unwrap();
    assert!(
        builder.has("bar"),
        "->has() returns true if a service exists"
    );
}

#[test]
fn testGetThrowsExceptionIfServiceDoesNotExist() {
    let e = ContainerBuilder::new()
        .get("foo", InvalidBehavior::Exception)
        .unwrap_err();
    assert!(e.is(&ErrorKind::ServiceNotFound));
    assert_eq!(
        "You have requested a non-existent service \"foo\".",
        e.message()
    );
}

#[test]
fn testGetReturnsNullIfServiceDoesNotExistAndInvalidReferenceIsUsed() {
    let mut builder = ContainerBuilder::new();

    assert!(
        builder.get("foo", InvalidBehavior::Null).unwrap().is_none(),
        "->get() returns null if the service does not exist and NULL_ON_INVALID_REFERENCE is passed as a second argument"
    );
}

#[test]
fn testGetReturnsRegisteredService() {
    let mut builder = ContainerBuilder::new();
    let bar = std_class();
    builder.set("bar", Some(bar.clone())).unwrap();

    assert!(
        bar.identical(
            &builder
                .get("bar", InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        ),
        "->get() returns the service associated with the id"
    );
}

#[test]
fn testRegisterDoesNotOverrideExistingService() {
    let mut builder = ContainerBuilder::new();
    let bar = std_class();
    builder.set("bar", Some(bar.clone())).unwrap();
    builder.register("bar", Some("stdClass")).unwrap();

    assert!(
        bar.identical(
            &builder
                .get("bar", InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        ),
        "->get() returns the service associated with the id even if a definition has been defined"
    );
}

fn provide_bad_id() -> [&'static str; 6] {
    ["", "\0", "\r", "\n", "'", "ab\\"]
}

#[test]
fn testBadAliasId() {
    for id in provide_bad_id() {
        let e = ContainerBuilder::new().set_alias(id, "foo").unwrap_err();
        assert!(e.is(&ErrorKind::InvalidArgument), "{id:?}");
    }
}

#[test]
fn testBadDefinitionId() {
    for id in provide_bad_id() {
        let e = ContainerBuilder::new()
            .set_definition(id, Definition::with_class("Foo"))
            .unwrap_err();
        assert!(e.is(&ErrorKind::InvalidArgument), "{id:?}");
    }
}

#[test]
fn testGetUnsetLoadingServiceWhenCreateServiceThrowsAnException() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_synthetic(true);

    // we expect a RuntimeException here as foo is synthetic
    let e = builder.get("foo", InvalidBehavior::Exception).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));

    // we must also have the same RuntimeException here
    let e = builder.get("foo", InvalidBehavior::Exception).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!(
        "You have requested a synthetic service (\"foo\"). The DIC does not know how to construct this service.",
        e.message()
    );
}

#[test]
fn testGetServiceIds() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo", Some("stdClass")).unwrap();
    builder.register("bar", Some("stdClass")).unwrap();
    assert_eq!(
        vec!["service_container", "foo", "bar"],
        builder.get_service_ids(),
        "->getServiceIds() returns all defined service ids"
    );
}

#[test]
fn testGetAliases() {
    let mut builder = ContainerBuilder::new();
    builder.set_alias("bar", "foo").unwrap().set_public(true);
    builder.set_alias("foobar", "foo").unwrap();
    builder.set_alias("moo", Alias::new("foo", false)).unwrap();

    let aliases = builder.get_aliases();
    assert_eq!("foo", aliases.get("bar").unwrap().to_string());
    assert!(aliases.get("bar").unwrap().is_public());
    assert_eq!("foo", aliases.get("foobar").unwrap().to_string());
    assert_eq!("foo", aliases.get("moo").unwrap().to_string());
    assert!(!aliases.get("moo").unwrap().is_public());

    builder.register("bar", Some("stdClass")).unwrap();
    assert!(!builder.has_alias("bar"));

    builder.set("foobar", Some(std_class())).unwrap();
    builder.set("moo", Some(std_class())).unwrap();
    assert_eq!(
        0,
        builder.get_aliases().len(),
        "->getAliases() does not return aliased services that have been overridden"
    );
}

#[test]
fn testSetAliases() {
    let mut builder = ContainerBuilder::new();
    builder
        .set_aliases([("bar".to_string(), "foo"), ("foobar".to_string(), "foo")])
        .unwrap();

    let aliases = builder.get_aliases();
    assert!(aliases.contains_key("bar"));
    assert!(aliases.contains_key("foobar"));
}

#[test]
fn testAddAliases() {
    let mut builder = ContainerBuilder::new();
    builder.set_aliases([("bar".to_string(), "foo")]).unwrap();
    builder
        .add_aliases([("foobar".to_string(), "foo")])
        .unwrap();

    let aliases = builder.get_aliases();
    assert!(aliases.contains_key("bar"));
    assert!(aliases.contains_key("foobar"));
}

#[test]
fn testSetReplacesAlias() {
    let mut builder = ContainerBuilder::new();
    builder.set_alias("alias", "aliased").unwrap();
    builder.set("aliased", Some(std_class())).unwrap();

    let foo = std_class();
    builder.set("alias", Some(foo.clone())).unwrap();
    assert!(
        foo.identical(
            &builder
                .get("alias", InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        ),
        "->set() replaces an existing alias"
    );
}

#[test]
fn testAddGetCompilerPass() {
    let mut builder = ContainerBuilder::new();
    builder.set_resource_tracking(false);
    let default_passes = builder.get_compiler().get_pass_config().get_passes();
    let pass1 = Pass::new(StubPass);
    builder
        .add_compiler_pass(pass1.clone(), PassType::BeforeOptimization, -5)
        .unwrap();
    let pass2 = Pass::new(StubPass);
    builder
        .add_compiler_pass(pass2.clone(), PassType::BeforeOptimization, 10)
        .unwrap();

    let passes = builder.get_compiler().get_pass_config().get_passes();
    assert_eq!(passes.len() - 2, default_passes.len());
    // Pass 1 is executed later
    let at = |pass: &Pass| passes.iter().position(|p| p.ptr_eq(pass)).unwrap();
    assert!(at(&pass1) > at(&pass2));
}

#[test]
fn testCreateSyntheticService() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_synthetic(true);

    let e = builder.get("foo", InvalidBehavior::Exception).unwrap_err();
    assert!(e.instance_of("RuntimeException"));
}

#[test]
fn testGetEnvCountersWithEnum() {
    let bag = ParameterBag::env_placeholder(&PhpArray::new()).unwrap();
    let first = bag
        .get("env(enum:Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\StringBackedEnum:foo)")
        .unwrap();
    let second = bag.get("env(Bar)").unwrap();
    let mut config = ContainerBuilder::with_parameter_bag(bag);
    config
        .resolve_env_placeholders(
            Value::Array(PhpArray::list([first, second])),
            &EnvFormat::Placeholder,
            None,
        )
        .unwrap();

    let expected: Vec<(String, i64)> = vec![
        (
            "enum:Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\StringBackedEnum:foo"
                .to_string(),
            1,
        ),
        ("Bar".to_string(), 1),
    ];
    let counters: Vec<(String, i64)> = config
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(expected, counters);
}

#[test]
fn testResolveServicesWithTaggedClassMapArgument() {
    let mut builder = ContainerBuilder::new();
    let argument = TaggedClassMapArgument::new("foo", None, Vec::new());

    assert_eq!(
        Value::Array(PhpArray::new()),
        builder.resolve_services(&argument.clone().into()).unwrap(),
        "->resolveServices() resolves tagged class maps to their values"
    );

    let mut values = PhpArray::new();
    values.insert("key", s("Foo"));
    argument.set_values(values.clone());

    assert_eq!(
        Value::Array(values),
        builder.resolve_services(&argument.into()).unwrap()
    );
}

#[test]
fn testResolveServicesWithDecoratedDefinition() {
    let mut builder = ContainerBuilder::new();
    builder
        .set_definition("grandpa", Definition::with_class("stdClass"))
        .unwrap();
    builder
        .set_definition("parent", Definition::child("grandpa"))
        .unwrap();
    builder
        .set_definition("foo", Definition::child("parent"))
        .unwrap();

    let e = builder.get("foo", InvalidBehavior::Exception).unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!(
        "Constructing service \"foo\" from a parent definition is not supported at build time.",
        e.message()
    );
}

#[test]
fn testMergeWithExcludedServices() {
    let mut container = ContainerBuilder::new();
    container.set_alias("bar", "foo").unwrap();
    container.register("foo", Some("Bar\\FooClass")).unwrap();
    let mut config = ContainerBuilder::new();
    config
        .register("bar", Some("Bar"))
        .unwrap()
        .add_tag("container.excluded", PhpArray::new());
    config
        .register("foo", Some("Bar"))
        .unwrap()
        .add_tag("container.excluded", PhpArray::new());
    config
        .register("baz", Some("Bar"))
        .unwrap()
        .add_tag("container.excluded", PhpArray::new());
    container.merge(&config).unwrap();
    assert_eq!(
        vec!["service_container", "foo", "baz"],
        keys(container.get_definitions())
    );
    assert!(
        !container
            .get_definition("foo")
            .unwrap()
            .has_tag("container.excluded")
    );
    assert!(
        container
            .get_definition("baz")
            .unwrap()
            .has_tag("container.excluded")
    );
}

#[test]
fn testMergeThrowsExceptionForDuplicateAutomaticInstanceofDefinitions() {
    let mut container = ContainerBuilder::new();
    let mut config = ContainerBuilder::new();
    container.register_for_autoconfiguration("AInterface");
    config.register_for_autoconfiguration("AInterface");

    let e = container.merge(&config).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "\"AInterface\" has already been autoconfigured and merge() does not support merging autoconfiguration for the same class/interface.",
        e.message()
    );
}

#[test]
fn testMergeAttributeAutoconfiguration() {
    const AS_TAGGED_ITEM: &str = "Symfony\\Component\\DependencyInjection\\Attribute\\AsTaggedItem";
    let mut container = ContainerBuilder::new();
    let c1: AttributeConfigurator =
        Arc::new(|_: &Definition, _: &AttributeMetadata, _: &Reflector| Ok(()));
    container.register_attribute_for_autoconfiguration(AS_TAGGED_ITEM, c1.clone());
    let mut config = ContainerBuilder::new();
    let c2: AttributeConfigurator =
        Arc::new(|_: &Definition, _: &AttributeMetadata, _: &Reflector| Ok(()));
    config.register_attribute_for_autoconfiguration(AS_TAGGED_ITEM, c2.clone());

    container.merge(&config).unwrap();
    let configurators = container.get_attribute_autoconfigurators();
    assert_eq!(vec![AS_TAGGED_ITEM], keys(configurators));
    let list = configurators.get(AS_TAGGED_ITEM).unwrap();
    assert_eq!(2, list.len());
    assert!(Arc::ptr_eq(&c1, &list[0]));
    assert!(Arc::ptr_eq(&c2, &list[1]));
}

#[test]
fn testResolveEnvValues() {
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(EnvFixture {
        env: HashMap::from([("DUMMY_ENV_VAR".to_string(), "du%%y".to_string())]),
        server: HashMap::from([
            ("DUMMY_SERVER_VAR".to_string(), "ABC".to_string()),
            ("HTTP_DUMMY_VAR".to_string(), "DEF".to_string()),
        ]),
    }));
    container
        .set_parameter(
            "bar",
            "%% %env(DUMMY_ENV_VAR)% %env(DUMMY_SERVER_VAR)% %env(HTTP_DUMMY_VAR)%",
        )
        .unwrap();
    container
        .set_parameter("env(HTTP_DUMMY_VAR)", "123")
        .unwrap();

    assert!(
        s("%% du%%%%y ABC 123").identical(
            &container
                .resolve_env_placeholders(s("%bar%"), &EnvFormat::Resolve, None)
                .unwrap()
        )
    );
}

/// `$bag->get("env($name)")`.
fn placeholder(bag: &ParameterBag, name: &str) -> String {
    let value = bag.get(&format!("env({name})")).unwrap();
    value
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

fn placeholders_resolved(container: &mut ContainerBuilder, value: &str) -> Value {
    container
        .resolve_env_placeholders(s(value), &EnvFormat::Placeholder, None)
        .unwrap()
}

#[test]
fn testResolveEnvPlaceholdersWithManyEnvVars() {
    let mut container = ContainerBuilder::new();
    let (placeholders, expected): (Vec<String>, Vec<String>) = (0..1000)
        .map(|i| {
            (
                placeholder(container.get_parameter_bag(), &format!("VAR_{i}")),
                format!("%env(VAR_{i})%"),
            )
        })
        .unzip();

    assert_eq!(
        s(&expected.join(" - ")),
        placeholders_resolved(&mut container, &placeholders.join(" - "))
    );
}

#[test]
fn testResolveEnvPlaceholdersLeavesUnknownPlaceholdersUntouched() {
    let mut container = ContainerBuilder::new();
    let placeholder = placeholder(container.get_parameter_bag(), "FOO");
    let unknown = "env_0123456789abcdef_BAR_0123456789abcdef0123456789abcdef";

    assert_eq!(
        s(&format!("%env(FOO)% {unknown}")),
        placeholders_resolved(&mut container, &format!("{placeholder} {unknown}"))
    );
}

#[test]
fn testResolveEnvValuesWithArray() {
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(EnvFixture {
        env: HashMap::from([("ANOTHER_DUMMY_ENV_VAR".to_string(), "dummy".to_string())]),
        server: HashMap::new(),
    }));

    let mut dummy_array = PhpArray::new();
    dummy_array.insert("1", s("one"));
    dummy_array.insert("2", s("two"));

    container
        .set_parameter("dummy", "%env(ANOTHER_DUMMY_ENV_VAR)%")
        .unwrap();
    container
        .set_parameter("dummy2", Value::Array(dummy_array.clone()))
        .unwrap();

    container
        .resolve_env_placeholders(s("%dummy%"), &EnvFormat::Resolve, None)
        .unwrap();
    container
        .resolve_env_placeholders(s("%dummy2%"), &EnvFormat::Resolve, None)
        .unwrap();

    let resolved = container
        .resolve_env_placeholders(s("%dummy2%"), &EnvFormat::Resolve, None)
        .unwrap();
    assert!(matches!(resolved, Value::Array(_)));

    for key in dummy_array.keys() {
        let resolved = container
            .resolve_env_placeholders(s("%dummy2%"), &EnvFormat::Resolve, None)
            .unwrap();
        assert!(resolved.as_array().unwrap().contains_key(key));
    }
}

#[test]
fn testResolveEnvValuesWithEmptyValueBeforeAnotherPlaceholder() {
    let env = support::EnvProcessor::new();
    env.set_env("EMPTY_DUMMY_ENV_VAR", "");
    env.set_env("INT_DUMMY_ENV_VAR", "123");

    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(env));
    container
        .set_parameter(
            "foo",
            "%env(EMPTY_DUMMY_ENV_VAR)%%env(int:INT_DUMMY_ENV_VAR)%",
        )
        .unwrap();

    let resolved = container
        .resolve_env_placeholders(s("%foo%"), &EnvFormat::Resolve, None)
        .unwrap();
    assert!(Value::Int(123).identical(&resolved), "{resolved:?}");
}

#[test]
fn testResolveEnvPlaceholdersInStringWithManyPlaceholders() {
    let bag = ParameterBag::env_placeholder(&PhpArray::new()).unwrap();
    let foo = placeholder(&bag, "FOO");
    let bar = placeholder(&bag, "json:BAR");
    let baz = placeholder(&bag, "BAZ").to_uppercase();
    let mut container = ContainerBuilder::with_parameter_bag(bag);

    // the lowercased placeholder of FOO is replaced because FOO is used as is, the uppercased one of BAZ is not
    let value = format!(
        "<a>{foo}</a><b>{bar} {foo}</b><c>{}</c><d>{baz}</d>",
        foo.to_lowercase()
    );

    let mut used_envs = Vec::new();
    let resolved = container
        .resolve_env_placeholders(s(&value), &EnvFormat::Placeholder, Some(&mut used_envs))
        .unwrap();
    assert_eq!(
        s(&format!(
            "<a>%env(FOO)%</a><b>%env(json:BAR)% %env(FOO)%</b><c>%env(FOO)%</c><d>{baz}</d>"
        )),
        resolved
    );
    assert_eq!(vec!["FOO", "json:BAR"], used_envs);
    let resolved = container
        .resolve_env_placeholders(s(&value), &EnvFormat::Sprintf("{%s}".to_owned()), None)
        .unwrap();
    assert_eq!(
        s(&format!(
            "<a>{{FOO}}</a><b>{{json:BAR}} {{FOO}}</b><c>{{FOO}}</c><d>{baz}</d>"
        )),
        resolved
    );
    let counters = container.get_env_counters();
    let counters: Vec<(&str, i64)> = counters.iter().map(|(env, n)| (env, *n)).collect();
    assert_eq!(vec![("FOO", 2), ("json:BAR", 2), ("BAZ", 0)], counters);
}

#[test]
fn testInlinedEnvVarsAreTheOnesResolvedToTheirValue() {
    let bag = ParameterBag::env_placeholder(&PhpArray::new()).unwrap();
    let foo = placeholder(&bag, "INLINED_FOO");
    let bar = placeholder(&bag, "INLINED_BAR");

    let mut extension_container = ContainerBuilder::with_parameter_bag(bag);
    let env = support::EnvProcessor::new();
    env.set_env("INLINED_FOO", "foo");
    extension_container.set_env_var_resolver(Arc::new(env));

    assert_eq!(
        s("foo"),
        extension_container
            .resolve_env_placeholders(s(&foo), &EnvFormat::Resolve, None)
            .unwrap()
    );
    assert_eq!(
        s("%env(INLINED_BAR)%"),
        placeholders_resolved(&mut extension_container, &bar)
    );

    let mut container = ContainerBuilder::new();
    container.merge(&extension_container).unwrap();

    assert_eq!(["INLINED_FOO"].as_slice(), container.get_inlined_env_vars());
}

#[test]
fn testFindTaggedServiceIds() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_abstract(true)
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        )
        .add_tag(
            "bar",
            php2rs_compatibility_tools::value::php_array!["bar" => "bar"],
        )
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foofoo" => "foofoo"],
        );
    builder
        .register("bar", Some("Bar\\FooClass"))
        .unwrap()
        .add_tag("foo", PhpArray::new())
        .add_tag("container.excluded", PhpArray::new());

    let found = builder.find_tagged_service_ids("foo", false).unwrap();
    assert_eq!(
        vec!["foo"],
        keys(&found),
        "->findTaggedServiceIds() returns an array of service ids and its tag attributes"
    );
    assert_eq!(
        &PhpArray::list([
            Value::Array(php2rs_compatibility_tools::value::php_array!["foo" => "foo"]),
            Value::Array(php2rs_compatibility_tools::value::php_array!["foofoo" => "foofoo"]),
        ]),
        found.get("foo").unwrap()
    );
    assert!(
        builder
            .find_tagged_service_ids("foobar", false)
            .unwrap()
            .is_empty(),
        "->findTaggedServiceIds() returns an empty array if there is annotated services"
    );
}

#[test]
fn testFindTaggedServiceIdsThrowsWhenAbstract() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_abstract(true)
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        );

    let e = builder.find_tagged_service_ids("foo", true).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "The service \"foo\" tagged \"foo\" must not be abstract.",
        e.message()
    );
}

/// `Bar\FooClass` (Fixtures/includes/foo.php) and the prototype fixtures.
fn tagged_resource_classes() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("Bar\\FooClass"));
    registry.add_class(ClassMetadata::interface(
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype\\FooInterface",
    ));
    registry.add_class(
        ClassMetadata::class(
            "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype\\AbstractClass",
        )
        .with_abstract(true),
    );
    Arc::new(registry)
}

#[test]
fn testFindTaggedResourceIds() {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(tagged_resource_classes());
    builder
        .register("myservice", Some("Bar\\FooClass"))
        .unwrap()
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        )
        .add_tag(
            "bar",
            php2rs_compatibility_tools::value::php_array!["bar" => "bar"],
        )
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foofoo" => "foofoo"],
        )
        .add_resource_tag("container.excluded", PhpArray::new());

    let found = builder.find_tagged_resource_ids("foo", true).unwrap();
    assert_eq!(vec!["myservice"], keys(&found));
    assert_eq!(
        &PhpArray::list([
            Value::Array(php2rs_compatibility_tools::value::php_array!["foo" => "foo"]),
            Value::Array(php2rs_compatibility_tools::value::php_array!["foofoo" => "foofoo"]),
        ]),
        found.get("myservice").unwrap()
    );
    assert!(
        builder
            .find_tagged_resource_ids("foofoo", true)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testFindTaggedResourceIdsThrowsWhenNotExcluded() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("myservice", Some("Bar\\FooClass"))
        .unwrap()
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        )
        .add_tag(
            "bar",
            php2rs_compatibility_tools::value::php_array!["bar" => "bar"],
        )
        .add_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foofoo" => "foofoo"],
        );

    let e = builder.find_tagged_resource_ids("foo", true).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "The resource \"myservice\" tagged \"foo\" is missing the \"container.excluded\" tag; did you mean to use \"resource_tags\" instead of \"tags\"?",
        e.message()
    );
}

#[test]
fn testFindTaggedResourceIdsSkipsBaseTypes() {
    const FOO_INTERFACE: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype\\FooInterface";
    const ABSTRACT_CLASS: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype\\AbstractClass";
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(tagged_resource_classes());
    builder
        .register("concrete", Some("Bar\\FooClass"))
        .unwrap()
        .add_resource_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "concrete"],
        );
    builder
        .register(&format!(".abstract.{FOO_INTERFACE}"), Some(FOO_INTERFACE))
        .unwrap()
        .set_abstract(true)
        .add_resource_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "interface"],
        );
    builder
        .register(&format!(".abstract.{ABSTRACT_CLASS}"), Some(ABSTRACT_CLASS))
        .unwrap()
        .set_abstract(true)
        .add_resource_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "abstract"],
        );

    let found = builder.find_tagged_resource_ids("foo", true).unwrap();
    assert_eq!(vec!["concrete"], keys(&found));
    assert_eq!(
        &PhpArray::list([Value::Array(
            php2rs_compatibility_tools::value::php_array!["foo" => "concrete"]
        )]),
        found.get("concrete").unwrap()
    );

    let found = builder.find_tagged_resource_ids("foo", false).unwrap();
    let expected = [
        ("concrete".to_string(), "concrete"),
        (format!(".abstract.{FOO_INTERFACE}"), "interface"),
        (format!(".abstract.{ABSTRACT_CLASS}"), "abstract"),
    ];
    assert_eq!(
        expected.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        keys(&found)
    );
    for (id, value) in expected {
        assert_eq!(
            &PhpArray::list([Value::Array(
                php2rs_compatibility_tools::value::php_array!["foo" => value]
            )]),
            found.get(&id).unwrap()
        );
    }
}

#[test]
fn testFindTaggedResourceIdsThrowsOnAbstractDefinitionWithConcreteClass() {
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(tagged_resource_classes());
    builder
        .register("myservice", Some("Bar\\FooClass"))
        .unwrap()
        .set_abstract(true)
        .add_resource_tag(
            "foo",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        );

    let e = builder.find_tagged_resource_ids("foo", true).unwrap_err();
    assert!(e.is(&ErrorKind::InvalidArgument));
    assert_eq!(
        "The resource \"myservice\" tagged \"foo\" must have a class and not be abstract.",
        e.message()
    );
}

#[test]
fn testFindUnusedTags() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .add_tag(
            "kernel.event_listener",
            php2rs_compatibility_tools::value::php_array!["foo" => "foo"],
        )
        .add_tag(
            "kenrel.event_listener",
            php2rs_compatibility_tools::value::php_array!["bar" => "bar"],
        );
    builder
        .find_tagged_service_ids("kernel.event_listener", false)
        .unwrap();
    assert_eq!(
        vec!["kenrel.event_listener"],
        builder.find_unused_tags(),
        "->findUnusedTags() returns an array with unused tags"
    );
}

#[test]
fn testFindDefinition() {
    let mut container = ContainerBuilder::new();
    let definition = Definition::with_class("Bar\\FooClass");
    container.set_definition("foo", definition.clone()).unwrap();
    container.set_alias("bar", "foo").unwrap();
    container.set_alias("foobar", "bar").unwrap();
    assert!(
        definition.ptr_eq(&container.find_definition("foobar").unwrap()),
        "->findDefinition() returns a Definition"
    );
}

#[test]
fn testFindDefinitionWithCircularAliasesAndNumericLookingIds() {
    let mut container = ContainerBuilder::new();
    container.set_alias("entry", "01").unwrap();
    container.set_alias("01", "001").unwrap();
    container.set_alias("001", "loop").unwrap();
    container.set_alias("loop", "001").unwrap();

    let e = container.find_definition("entry").unwrap_err();
    assert_eq!(
        "Circular reference detected for service \"001\", path: \"001 -> loop -> 001\".",
        e.message()
    );
}

#[test]
fn testAddObjectResource() {
    let Some(tests) = upstream_dir() else {
        return;
    };
    let classes = tests.join("Fixtures/includes/classes.php");
    let classes = classes.to_str().unwrap();
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("BazClass").with_file(classes));
    registry.add_class(
        ClassMetadata::class("BarClass")
            .with_parent("BazClass")
            .with_file(classes),
    );

    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    container.set_resource_tracking(false);
    container.add_object_resource("BarClass").unwrap();

    assert!(
        container.get_resources().is_empty(),
        "No resources get registered without resource tracking"
    );

    container.set_resource_tracking(true);
    container.add_object_resource("BarClass").unwrap();

    let resources = container.get_resources();

    assert_eq!(1, resources.len());

    let resource = resources.last().unwrap();

    assert_eq!(
        "Symfony\\Component\\Config\\Resource\\FileResource",
        resource.class()
    );
    assert_eq!(
        std::fs::canonicalize(classes).unwrap(),
        std::fs::canonicalize(String::from_utf8(resource.to_string()).unwrap()).unwrap()
    );
}

#[test]
fn testGetReflectionClassOnInternalTypes() {
    let mut container = ContainerBuilder::new();

    for type_ in [
        "int", "float", "string", "bool", "resource", "object", "array", "null", "callable",
        "iterable", "mixed",
    ] {
        assert!(
            container
                .get_reflection_class(Some(type_), true)
                .unwrap()
                .is_none()
        );
    }
}

/// `BazClass` and `BarClass` of `Fixtures/includes/classes.php`, and the
/// test run's Composer autoloader: the package's PSR-4 prefix mapped to
/// its directory (not a vendor directory). `None` when `upstream/` is not
/// fetched.
fn class_resource_registry() -> Option<ClassRegistry> {
    let tests = upstream_dir()?;
    let classes = tests.join("Fixtures/includes/classes.php");
    let classes = classes.to_str()?.to_owned();
    let package = tests.parent()?.to_str()?.to_owned();
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class("BazClass").with_file(&classes));
    registry.add_class(
        ClassMetadata::class("BarClass")
            .with_parent("BazClass")
            .with_file(&classes),
    );
    registry.set_psr4(vec![(
        "Symfony\\Component\\DependencyInjection\\".to_owned(),
        vec![package],
    )]);
    Some(registry)
}

#[test]
fn testGetReflectionClass() {
    let Some(registry) = class_resource_registry() else {
        return;
    };
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    container.set_resource_tracking(false);
    let r1 = container
        .get_reflection_class(Some("BarClass"), true)
        .unwrap();

    assert!(
        container.get_resources().is_empty(),
        "No resources get registered without resource tracking"
    );

    container.set_resource_tracking(true);
    let r2 = container
        .get_reflection_class(Some("BarClass"), true)
        .unwrap();
    let r3 = container
        .get_reflection_class(Some("BarClass"), true)
        .unwrap();

    assert!(
        container
            .get_reflection_class(Some(&tests_class("BarMissingClass")), true)
            .unwrap()
            .is_none()
    );

    // No resource should be added for this class because no autoloader would be able to load it
    assert!(
        container
            .get_reflection_class(Some("BarMissingClass"), true)
            .unwrap()
            .is_none()
    );

    assert_eq!(r1, r2);
    assert!(Arc::ptr_eq(r2.as_ref().unwrap(), r3.as_ref().unwrap()));

    let resources = container.get_resources();

    assert_eq!(2, resources.len());

    assert_eq!(b"reflection.BarClass".to_vec(), resources[0].to_string());
    assert_eq!(
        tests_class("BarMissingClass").into_bytes(),
        resources.last().unwrap().to_string()
    );
}

#[test]
fn testCompilesClassDefinitionsOfLazyServices() {
    let Some(registry) = class_resource_registry() else {
        return;
    };
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    assert!(
        container.get_resources().is_empty(),
        "No resources get registered without resource tracking"
    );

    container
        .register("foo", Some("BarClass"))
        .unwrap()
        .set_public(true);
    container.get_definition("foo").unwrap().set_lazy(true);

    support::compile(&mut container, false).unwrap();

    assert!(
        container
            .get_resources()
            .into_iter()
            .any(|resource| resource.to_string() == b"reflection.BarClass")
    );
}

#[test]
fn testLazyLoadedService() {
    use php2rs_rustfony_dependency_injection::loader::closure_loader::LoaderClosure;
    use php2rs_rustfony_dependency_injection::loader::{ClosureLoader, shared};
    use symfony_config::loader::LoaderInterface;

    let Some(registry) = class_resource_registry() else {
        return;
    };
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    let container = shared(container);
    let loader = ClosureLoader::new(container.clone(), None);
    let closure = LoaderClosure::new(|container, _env| {
        container.set("a", Some(ServiceObject::new("BazClass").into_value()))?;
        let definition = Definition::with_class("BazClass");
        definition.set_lazy(true);
        definition.set_public(true);
        container.set_definition("a", definition)?;
        Ok(Value::Null)
    });
    loader.load(&closure.to_value(), None).unwrap();

    let mut container = container.lock().unwrap();
    container.set_resource_tracking(true);

    support::compile(&mut container, false).unwrap();

    let resources = container.get_resources();

    let class_in_list = resources
        .iter()
        .any(|resource| resource.to_string() == b"reflection.BazClass");

    assert!(class_in_list);
}

fn without_php(resources: &[Arc<dyn ResourceInterface>]) -> Vec<(String, Vec<u8>)> {
    resources
        .iter()
        .filter(|r| !String::from_utf8_lossy(&r.to_string()).contains(".php"))
        .map(|r| (r.class().to_string(), r.to_string()))
        .collect()
}

#[test]
fn testResources() {
    let Some(tests) = upstream_dir() else {
        return;
    };
    let mut container = ContainerBuilder::new();
    let a = FileResource::new(
        tests
            .join("Fixtures/xml/services1.xml")
            .to_str()
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let b = FileResource::new(
        tests
            .join("Fixtures/xml/services2.xml")
            .to_str()
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let expected = vec![
        (a.class().to_string(), a.to_string()),
        (b.class().to_string(), b.to_string()),
    ];
    container.add_resource(Arc::new(a));
    container.add_resource(Arc::new(b));
    assert_eq!(
        expected,
        without_php(&container.get_resources()),
        "->getResources() returns an array of resources read for the current configuration"
    );
    let returned: *const ContainerBuilder =
        container.set_resources(php2rs_rustfony_dependency_injection::IdMap::new());
    assert!(std::ptr::eq(returned, &raw const container));
    assert!(container.get_resources().is_empty());
}

#[test]
fn testFileExists() {
    let Some(tests) = upstream_dir() else {
        return;
    };
    let mut container = ContainerBuilder::new();
    let a = FileResource::new(
        tests
            .join("Fixtures/xml/services1.xml")
            .to_str()
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let b = FileResource::new(
        tests
            .join("Fixtures/xml/services2.xml")
            .to_str()
            .unwrap()
            .as_bytes(),
    )
    .unwrap();
    let dir = php2rs_compatibility_tools::value::path::dirname(&b.to_string());
    let c = DirectoryResource::new(&dir, None).unwrap();

    let dir = String::from_utf8(dir).unwrap();
    assert!(
        container
            .file_exists(
                &String::from_utf8(a.to_string()).unwrap(),
                &TrackContents::Yes
            )
            .unwrap()
            && container
                .file_exists(
                    &String::from_utf8(b.to_string()).unwrap(),
                    &TrackContents::Yes
                )
                .unwrap()
            && container.file_exists(&dir, &TrackContents::Yes).unwrap()
    );

    let expected = vec![
        (a.class().to_string(), a.to_string()),
        (b.class().to_string(), b.to_string()),
        (c.class().to_string(), c.to_string()),
    ];
    assert_eq!(
        expected,
        without_php(&container.get_resources()),
        "->getResources() returns an array of resources read for the current configuration"
    );
}

/// The vendor directory is one of the test's own: PHP's is that of
/// Composer's autoloader, with `psr/container`.
#[test]
fn testVendorPathsAreTrackedByTheInstalledJsonFile() {
    const PSR_CONTAINER: &str = "Psr\\Container\\ContainerInterface";
    let root = std::env::temp_dir().join(format!("sf_vendor_paths_{}", std::process::id()));
    let source = root.join("psr/container/src");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::create_dir_all(root.join("composer")).unwrap();
    std::fs::write(source.join("ContainerInterface.php"), "").unwrap();
    std::fs::write(root.join("composer/installed.json"), "{}").unwrap();
    std::fs::write(root.join("autoload.php"), "").unwrap();
    let vendor_dir = symfony_finder::fs::realpath(root.to_string_lossy().as_bytes()).unwrap();
    let vendor_dir = String::from_utf8(vendor_dir).unwrap();
    let source = format!("{vendor_dir}/psr/container/src");
    let vendor_file = format!("{source}/ContainerInterface.php");
    let installed_json = format!("{vendor_dir}/composer/installed.json");
    let vendor_root_file = format!("{vendor_dir}/autoload.php");

    let mut registry = ClassRegistry::new();
    registry.set_vendors(vec![vendor_dir]);
    registry.add_class(ClassMetadata::interface(PSR_CONTAINER).with_file(&vendor_file));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));

    for round in [1, 2] {
        container.set_resources(php2rs_rustfony_dependency_injection::IdMap::default());

        let class = container
            .get_reflection_class(Some(PSR_CONTAINER), true)
            .unwrap();
        assert_eq!(PSR_CONTAINER, class.unwrap().name);
        for (path, exists) in [
            (vendor_file.clone(), true),
            (installed_json.clone(), true),
            (source.clone(), true),
            (format!("{source}/Missing{round}.php"), false),
            (vendor_root_file.clone(), true),
        ] {
            assert_eq!(
                exists,
                container.file_exists(&path, &TrackContents::Yes).unwrap(),
                "{path}"
            );
        }
        container.add_resource(Arc::new(FileResource::new(vendor_file.as_bytes()).unwrap()));

        let resources: Vec<Vec<u8>> = container
            .get_resources()
            .iter()
            .map(|resource| resource.to_string())
            .collect();
        assert_eq!(
            vec![installed_json.as_bytes(), vendor_root_file.as_bytes()],
            resources
        );
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn testExtension() {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);

    let extension: Arc<dyn ExtensionInterface> = Arc::new(ProjectExtension);
    container.register_extension(extension.clone());
    assert!(
        Arc::ptr_eq(&container.get_extension("project").unwrap(), &extension),
        "->registerExtension() registers an extension"
    );

    let e = container.get_extension("no_registered").err().unwrap();
    assert!(e.instance_of("LogicException"));
}

#[test]
fn testExtensionConfig() {
    let mut container = ContainerBuilder::new();

    let configs = container.get_extension_config("foo");
    assert_eq!(configs, [] as [Value; 0]);

    let first = php2rs_compatibility_tools::value::php_array!["foo" => "bar"];
    container.prepend_extension_config("foo", first.clone());
    let configs = container.get_extension_config("foo");
    assert_eq!(vec![Value::from(first.clone())], configs);

    let second = php2rs_compatibility_tools::value::php_array!["ding" => "dong"];
    container.prepend_extension_config("foo", second.clone());
    let configs = container.get_extension_config("foo");
    assert_eq!(vec![Value::from(second), Value::from(first)], configs);
}

#[test]
fn testThrowsCircularExceptionForCircularAliases() {
    let mut builder = ContainerBuilder::new();

    builder
        .set_aliases([
            ("foo".to_string(), Alias::new("app.test_class", false)),
            (
                "app.test_class".to_string(),
                Alias::new("App\\TestClass", false),
            ),
            (
                "App\\TestClass".to_string(),
                Alias::new("app.test_class", false),
            ),
        ])
        .unwrap();

    let e = builder.find_definition("foo").unwrap_err();
    assert!(e.is(&ErrorKind::ServiceCircularReference));
    assert_eq!(
        "Circular reference detected for service \"app.test_class\", path: \"app.test_class -> App\\TestClass -> app.test_class\".",
        e.message()
    );
}

#[test]
fn testRegisterForAutoconfiguration() {
    let mut container = ContainerBuilder::new();
    let child_def_a = container.register_for_autoconfiguration("AInterface");
    let child_def_b = container.register_for_autoconfiguration("BInterface");
    let instanceof = container.get_autoconfigured_instanceof();
    assert_eq!(vec!["AInterface", "BInterface"], keys(instanceof));
    assert!(child_def_a.ptr_eq(instanceof.get("AInterface").unwrap()));
    assert!(child_def_b.ptr_eq(instanceof.get("BInterface").unwrap()));

    // when called multiple times, the same instance is returned
    assert!(child_def_a.ptr_eq(&container.register_for_autoconfiguration("AInterface")));
}

fn assert_alias(expected_id: &str, alias: &Alias) {
    // assertEquals(new Alias($id), $alias)
    assert_eq!(expected_id, alias.id());
    assert!(!alias.is_public());
    assert!(!alias.is_deprecated());
}

#[test]
fn testRegisterAliasForArgument() {
    let mut container = ContainerBuilder::new();

    container
        .register_alias_for_argument("Foo.bar_baz", "Some\\FooInterface", None, None)
        .unwrap();
    assert_alias(
        "Foo.bar_baz",
        &container
            .get_alias("Some\\FooInterface $fooBarBaz")
            .unwrap(),
    );
    assert_alias(
        "Foo.bar_baz",
        &container
            .get_alias(".Some\\FooInterface $Foo.bar_baz")
            .unwrap(),
    );

    container
        .register_alias_for_argument(
            "Foo.bar_baz",
            "Some\\FooInterface",
            Some("Bar_baz.foo"),
            None,
        )
        .unwrap();
    assert_alias(
        "Foo.bar_baz",
        &container
            .get_alias("Some\\FooInterface $barBazFoo")
            .unwrap(),
    );
    assert_alias(
        "Foo.bar_baz",
        &container
            .get_alias(".Some\\FooInterface $Bar_baz.foo")
            .unwrap(),
    );

    container
        .register_alias_for_argument(
            "Foo.bar_baz",
            "Some\\FooInterface",
            Some("Bar_baz.foo"),
            Some("foo"),
        )
        .unwrap();
    assert_alias(
        "Foo.bar_baz",
        &container
            .get_alias("Some\\FooInterface $barBazFoo")
            .unwrap(),
    );
    assert_alias(
        "Foo.bar_baz",
        &container.get_alias(".Some\\FooInterface $foo").unwrap(),
    );
}

#[test]
fn testIdCanBeAnObjectAsLongAsItCanBeCastToString() {
    let id = Reference::new("another_service");
    let alias_id = Reference::new("alias_id");

    let mut container = ContainerBuilder::new();
    container.set(&id.to_string(), Some(std_class())).unwrap();
    container
        .set_alias(&alias_id.to_string(), "another_service")
        .unwrap();

    assert!(container.has("another_service"));
    assert!(container.has(&id.to_string()));
    assert!(container.has_alias("alias_id"));
    assert!(container.has_alias(&alias_id.to_string()));

    container.remove_alias(&alias_id.to_string());
    container.remove_definition(&id.to_string());
}

#[test]
fn testErroredDefinition() {
    let mut container = ContainerBuilder::new();

    container
        .register("errored_definition", Some("stdClass"))
        .unwrap()
        .add_error(DefinitionError::Text(
            "Service \"errored_definition\" is broken.".to_string(),
        ))
        .set_public(true);

    let e = container
        .get("errored_definition", InvalidBehavior::Exception)
        .unwrap_err();
    assert!(e.is(&ErrorKind::Runtime));
    assert_eq!("Service \"errored_definition\" is broken.", e.message());
}

#[test]
fn testFindTags() {
    let mut container = ContainerBuilder::new();
    container
        .register("Symfony\\Component\\DependencyInjection\\Tests\\A", None)
        .unwrap()
        .add_tag("tag1", PhpArray::new())
        .add_tag("tag2", PhpArray::new())
        .add_tag("tag3", PhpArray::new());

    assert_eq!(vec!["tag1", "tag2", "tag3"], container.find_tags());
}

// ----- port checks beyond upstream's tests -----

/// The parts of `testMerge` that need no compiled container.
#[test]
fn merge_without_compiling() {
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["bar" => "foo"]).unwrap(),
    );
    container.set_resource_tracking(false);
    let config = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["foo" => "bar"]).unwrap(),
    );
    container.merge(&config).unwrap();
    assert_eq!(
        &php2rs_compatibility_tools::value::php_array!["bar" => "foo", "foo" => "bar"],
        container.get_parameter_bag().all()
    );

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register("foo", Some("Bar\\FooClass")).unwrap();
    container.register("bar", Some("BarClass")).unwrap();
    let mut config = ContainerBuilder::new();
    config
        .set_definition("baz", Definition::with_class("BazClass"))
        .unwrap();
    config.set_alias("alias_for_foo", "foo").unwrap();
    container.merge(&config).unwrap();
    assert_eq!(
        vec!["service_container", "foo", "bar", "baz"],
        keys(container.get_definitions())
    );
    assert_eq!(
        "foo",
        container.get_aliases().get("alias_for_foo").unwrap().id()
    );

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register("foo", Some("Bar\\FooClass")).unwrap();
    config
        .set_definition("foo", Definition::with_class("BazClass"))
        .unwrap();
    container.merge(&config).unwrap();
    assert_eq!(
        Some("BazClass".to_string()),
        container.get_definition("foo").unwrap().class()
    );

    let mut container = ContainerBuilder::new();
    let bag = ParameterBag::env_placeholder(&PhpArray::new()).unwrap();
    bag.get("env(Foo)").unwrap();
    let bar = bag.get("env(Bar)").unwrap();
    let mut config = ContainerBuilder::with_parameter_bag(bag);
    let resolved = config
        .resolve_env_placeholders(
            Value::Array(PhpArray::list([bar])),
            &EnvFormat::Placeholder,
            None,
        )
        .unwrap();
    assert_eq!(
        &PhpArray::list([s("%env(Bar)%")]),
        resolved.as_array().unwrap()
    );
    container.merge(&config).unwrap();
    let counters: Vec<(String, i64)> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(
        vec![("Bar".to_string(), 1), ("Foo".to_string(), 0)],
        counters
    );

    let mut container = ContainerBuilder::new();
    let mut config = ContainerBuilder::new();
    let a = container.register_for_autoconfiguration("AInterface");
    let b = config.register_for_autoconfiguration("BInterface");
    container.merge(&config).unwrap();
    let instanceof = container.get_autoconfigured_instanceof();
    assert_eq!(vec!["AInterface", "BInterface"], keys(instanceof));
    assert!(a.ptr_eq(instanceof.get("AInterface").unwrap()));
    assert!(b.ptr_eq(instanceof.get("BInterface").unwrap()));
}

/// A missing reference resolves to null with `NULL_ON_INVALID_REFERENCE`.
#[test]
fn resolving_a_missing_reference_to_null() {
    let mut builder = ContainerBuilder::new();
    let value = builder
        .resolve_services(&Value::Array(PhpArray::list([
            Value::from(Reference::with_behavior("missing", InvalidBehavior::Null)),
            s("plain"),
        ])))
        .unwrap();
    assert_eq!(
        &PhpArray::list([Value::Null, s("plain")]),
        value.as_array().unwrap()
    );
}

/// Removed ids skip dotted ones; `get()` of an alias reaches the aliased
/// service.
#[test]
fn removed_ids_and_aliases() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo", Some("stdClass")).unwrap();
    builder.remove_definition("foo");
    builder.register(".hidden", Some("stdClass")).unwrap();
    builder.remove_definition(".hidden");
    assert_eq!(vec!["foo"], keys(builder.get_removed_ids()));
    builder.set_alias("alias", "bar").unwrap();
    builder.set("bar", Some(std_class())).unwrap();
    assert!(
        builder
            .get("alias", InvalidBehavior::Exception)
            .unwrap()
            .is_some()
    );
}

/// `ContainerBuilder::hash()` and the class kinds of the metadata.
#[test]
fn hash_is_seven_characters() {
    let hash = ContainerBuilder::hash(&s("foo"));
    assert_eq!(7, hash.len());
    assert!(!hash.contains(['/', '+']));
    assert_eq!(ClassKind::Interface, ClassMetadata::interface("I").kind);
}

/// `Compiler::compile()` turns env placeholders in a pass's message back
/// into `%env()%` and wraps the error in an `EnvParameterException`.
#[test]
fn compile_failure_with_env_placeholder() {
    struct Failing(String);
    impl CompilerPassInterface for Failing {
        fn class(&self) -> &'static str {
            "Failing"
        }
        fn process(&mut self, _container: &mut ContainerBuilder) -> Result<()> {
            Err(Error::runtime(format!("bad value {}", self.0)))
        }
    }
    let mut container = ContainerBuilder::new();
    let placeholder = container.get_parameter("env(FOO)").unwrap();
    let placeholder = placeholder
        .as_string()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    let config = container.get_compiler().get_pass_config_mut();
    config.set_merge_pass(Pass::new(Failing(placeholder)));
    let e = container.compile(false).unwrap_err();
    assert!(e.is(&ErrorKind::EnvParameter));
    assert_eq!(
        "Incompatible use of dynamic environment variables \"FOO\" found in parameters.",
        e.message()
    );
    assert_eq!("bad value %env(FOO)%", e.previous().unwrap().message());
}

/// `compile()` reading env vars through `EnvVarProcessor`, with these
/// `putenv()` settings.
fn env_container(settings: &[&str]) -> ContainerBuilder {
    let env = support::EnvProcessor::new();
    for setting in settings {
        env.putenv(setting);
    }
    let mut container = ContainerBuilder::new();
    container.set_env_var_resolver(Arc::new(env));
    container
}

#[track_caller]
fn assert_message(e: &Error, class: &str, message: &str) {
    assert!(e.instance_of(class), "{} is not a {class}", e.class());
    assert_eq!(message, e.message());
}

#[test]
fn testParameterDeprecationIsTrgiggeredWhenCompiled() {
    let mut builder = ContainerBuilder::new();
    builder.set_parameter("foo", "%bar%").unwrap();
    builder.set_parameter("bar", "baz").unwrap();

    builder
        .deprecate_parameter("bar", "symfony/test", "6.3", None)
        .unwrap();

    let (result, deprecations) = collect(|| support::compile(&mut builder, false));
    result.unwrap();
    let messages: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    assert!(
        messages
            .contains(&"Since symfony/test 6.3: The parameter \"bar\" is deprecated.".to_string()),
        "{messages:?}"
    );
}

#[test]
fn testCompileWithArrayResolveEnv() {
    let mut container = env_container(&["ARRAY={\"foo\":\"bar\"}"]);
    container.set_parameter("foo", "%env(json:ARRAY)%").unwrap();
    support::compile(&mut container, true).unwrap();

    let mut expected = PhpArray::new();
    expected.insert("foo", s("bar"));
    assert!(Value::Array(expected).identical(&container.get_parameter("foo").unwrap()));
}

#[test]
fn testCompileWithArrayAndAnotherResolveEnv() {
    let mut container = env_container(&["DUMMY_ENV_VAR=abc", "ARRAY={\"foo\":\"bar\"}"]);
    container.set_parameter("foo", "%env(json:ARRAY)%").unwrap();
    container
        .set_parameter("bar", "%env(DUMMY_ENV_VAR)%")
        .unwrap();
    support::compile(&mut container, true).unwrap();

    let mut expected = PhpArray::new();
    expected.insert("foo", s("bar"));
    assert!(Value::Array(expected).identical(&container.get_parameter("foo").unwrap()));
    assert!(s("abc").identical(&container.get_parameter("bar").unwrap()));
}

#[test]
fn testCompileWithArrayInStringResolveEnv() {
    let mut container = env_container(&["ARRAY={\"foo\":\"bar\"}"]);
    container
        .set_parameter("foo", "ABC %env(json:ARRAY)%")
        .unwrap();

    let e = support::compile(&mut container, true).unwrap_err();
    assert_message(
        &e,
        "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException",
        "A string value must be composed of strings and/or numbers, but found parameter \"env(json:ARRAY)\" of type \"array\" inside string value \"ABC %env(json:ARRAY)%\".",
    );
}

#[test]
fn testCompileWithResolveMissingEnv() {
    let mut container = env_container(&[]);
    container.set_parameter("foo", "%env(FOO)%").unwrap();

    let e = support::compile(&mut container, true).unwrap_err();
    assert_message(
        &e,
        "Symfony\\Component\\DependencyInjection\\Exception\\EnvNotFoundException",
        "Environment variable not found: \"FOO\".",
    );
}

/// `Rot13EnvVarProcessor` (declared in `ContainerBuilderTest.php`):
/// `str_rot13($getEnv($name))`.
struct Rot13;

impl php2rs_rustfony_dependency_injection::EnvProcessor for Rot13 {
    fn get_env(
        &self,
        _prefix: &str,
        name: &str,
        get_env: &dyn Fn(&str) -> Result<Value>,
    ) -> Result<Value> {
        let value = get_env(name)?.to_php_string().unwrap_or_default();
        let rotated: Vec<u8> = value
            .as_bytes()
            .iter()
            .map(|&b| match b {
                b'a'..=b'z' => (b - b'a' + 13) % 26 + b'a',
                b'A'..=b'Z' => (b - b'A' + 13) % 26 + b'A',
                _ => b,
            })
            .collect();
        Ok(Value::String(
            php2rs_compatibility_tools::value::PhpString::from(rotated),
        ))
    }

    fn get_provided_types() -> Vec<(String, String)> {
        vec![("rot13".to_owned(), "string".to_owned())]
    }
}

/// The builder is shared, as the processors locator's closures resolve
/// the processors through it (PHP's `$this`).
#[test]
fn testEnvVarProcessorsRegisteredAfterResolvingEnvPlaceholders() {
    use php2rs_rustfony_dependency_injection::EnvProcessorObject;
    use php2rs_rustfony_dependency_injection::env_var_classes::ENV_VAR_PROCESSOR_INTERFACE;

    let rot13_class = tests_class("Rot13EnvVarProcessor");
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_dependency_injection::service_locator::register_classes(&mut registry);
    registry.add_class(ClassMetadata::interface(ENV_VAR_PROCESSOR_INTERFACE));
    let class = rot13_class.clone();
    registry.add_class(
        ClassMetadata::class(&rot13_class)
            .with_interfaces(&[ENV_VAR_PROCESSOR_INTERFACE])
            .with_method(
                MethodMetadata::public("getProvidedTypes")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(
                        php2rs_compatibility_tools::value::php_array!["rot13" => "string"],
                    )),
            )
            .with_constructor(move |_| {
                Ok(EnvProcessorObject::value(class.as_str(), Arc::new(Rot13)))
            }),
    );
    let mut container = env_container(&[]);
    container.set_class_registry(Arc::new(registry));
    container.set_parameter("env(FOO)", "foo").unwrap();
    container.set_parameter("bar", "%env(rot13:FOO)%").unwrap();
    container
        .register("rot13", Some(&rot13_class))
        .unwrap()
        .add_tag("container.env_var_processor", PhpArray::new());
    let shared = Arc::new(std::sync::Mutex::new(container));
    let mut container = shared.lock().unwrap();
    container.set_shared(Arc::downgrade(&shared));

    assert!(
        s("foo").identical(
            &container
                .resolve_env_placeholders(s("%env(FOO)%"), &EnvFormat::Resolve, None)
                .unwrap()
        )
    );

    let e = container
        .resolve_env_placeholders(s("%env(MISSING_ENV_VAR)%"), &EnvFormat::Resolve, None)
        .unwrap_err();
    assert!(
        e.instance_of("Symfony\\Component\\DependencyInjection\\Exception\\EnvNotFoundException")
    );

    support::compile(&mut container, true).unwrap();

    assert!(s("sbb").identical(&container.get_parameter("bar").unwrap()));
}

#[test]
fn testDynamicEnv() {
    let mut container = env_container(&["DUMMY_FOO=some%foo%", "DUMMY_BAR=%bar%"]);
    container
        .set_parameter("foo", "Foo%env(resolve:DUMMY_BAR)%")
        .unwrap();
    container.set_parameter("bar", "Bar").unwrap();
    container
        .set_parameter("baz", "%env(resolve:DUMMY_FOO)%")
        .unwrap();

    support::compile(&mut container, true).unwrap();

    assert!(s("someFooBar").identical(&container.get_parameter("baz").unwrap()));
}

#[test]
fn testFallbackEnv() {
    let mut container = env_container(&["DUMMY_FOO=foo"]);
    container.set_parameter("foo", "%env(DUMMY_FOO)%").unwrap();
    container
        .set_parameter("bar", "bar%env(default:foo:DUMMY_BAR)%")
        .unwrap();

    support::compile(&mut container, true).unwrap();

    assert!(s("barfoo").identical(&container.get_parameter("bar").unwrap()));
}

#[test]
fn testEnvInId() {
    // Fixtures/containers/container_env_in_id.php
    let mut container = env_container(&[]);
    container.set_parameter("env(BAR)", "bar").unwrap();
    let mut baz = PhpArray::new();
    baz.insert("baz_%env(BAR)%", Reference::new("baz_%env(BAR)%").into());
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("bar_%env(BAR)%"))
        .add_argument(Value::Array(baz));
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("bar_%env(BAR)%"));
    container
        .register("bar_%env(BAR)%", Some("stdClass"))
        .unwrap();
    container
        .register("baz_%env(BAR)%", Some("stdClass"))
        .unwrap();

    support::compile(&mut container, true).unwrap();

    let expected = vec!["service_container", "foo", "bar", "bar_%env(BAR)%"];
    assert_eq!(
        expected,
        container.get_definitions().keys().collect::<Vec<_>>()
    );

    let removed: Vec<(&str, bool)> = container
        .get_removed_ids()
        .iter()
        .map(|(id, removed)| (id, *removed))
        .collect();
    assert_eq!(
        vec![("baz_%env(BAR)%", true), ("bar_%env(BAR)%", true)],
        removed
    );

    let Value::Array(argument) = container
        .get_definition("foo")
        .unwrap()
        .argument(1)
        .unwrap()
    else {
        panic!("not an array");
    };
    assert_eq!(
        vec![Key::from("baz_bar")],
        argument.keys().cloned().collect::<Vec<_>>()
    );
}

#[test]
fn testCircularDynamicEnv() {
    let mut container = env_container(&["DUMMY_ENV_VAR=some%foo%"]);
    container.set_parameter("foo", "%bar%").unwrap();
    container
        .set_parameter("bar", "%env(resolve:DUMMY_ENV_VAR)%")
        .unwrap();

    let e = support::compile(&mut container, true).unwrap_err();
    assert_message(
        &e,
        "Symfony\\Component\\DependencyInjection\\Exception\\ParameterCircularReferenceException",
        "Circular reference detected for parameter \"env(resolve:DUMMY_ENV_VAR)\" (\"env(resolve:DUMMY_ENV_VAR)\" > \"env(resolve:DUMMY_ENV_VAR)\").",
    );
}

#[test]
fn testMergeLogicException() {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    support::compile(&mut container, false).unwrap();

    let e = container.merge(&ContainerBuilder::new()).unwrap_err();
    assert!(e.instance_of("LogicException"), "{}", e.class());
}

/// `$this->createMock(ExtensionInterface::class)` aliased `project`: it
/// counts `getAlias()` calls and records `load()` calls.
#[derive(Default)]
struct MockExtension {
    get_alias: std::sync::atomic::AtomicUsize,
    loads: std::sync::Mutex<Vec<Vec<Value>>>,
}

impl ExtensionInterface for MockExtension {
    fn class(&self) -> &'static str {
        "MockObject_ExtensionInterface"
    }

    fn load(&self, configs: &[Value], _container: &mut ContainerBuilder) -> Result<()> {
        self.loads.lock().unwrap().push(configs.to_vec());
        Ok(())
    }

    fn get_alias(&self) -> String {
        self.get_alias
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        "project".to_string()
    }
}

#[test]
fn testRegisteredButNotLoadedExtension() {
    let extension = Arc::new(MockExtension::default());

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register_extension(extension.clone());
    support::compile(&mut container, false).unwrap();

    assert_eq!(
        1,
        extension
            .get_alias
            .load(std::sync::atomic::Ordering::SeqCst)
    );
    assert!(extension.loads.lock().unwrap().is_empty());
}

#[test]
fn testRegisteredAndLoadedExtension() {
    let extension = Arc::new(MockExtension::default());

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register_extension(extension.clone());
    let mut config = PhpArray::new();
    config.insert("foo", s("bar"));
    container
        .load_from_extension("project", Some(config.clone()))
        .unwrap();
    support::compile(&mut container, false).unwrap();

    assert_eq!(
        2,
        extension
            .get_alias
            .load(std::sync::atomic::Ordering::SeqCst)
    );
    assert_eq!(
        vec![vec![Value::from(config)]],
        *extension.loads.lock().unwrap()
    );
}

#[test]
fn testThrowsExceptionWhenSetServiceOnACompiledContainer() {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container
        .register("a", Some("stdClass"))
        .unwrap()
        .set_public(true);
    support::compile(&mut container, false).unwrap();

    let e = container.set("a", Some(std_class())).unwrap_err();
    assert!(e.instance_of("BadMethodCallException"), "{}", e.class());
}

#[test]
fn testNoExceptionWhenAddServiceOnACompiledContainer() {
    let mut container = ContainerBuilder::new();
    support::compile(&mut container, false).unwrap();
    let foo = std_class();
    container.set("a", Some(foo.clone())).unwrap();
    assert!(
        foo.identical(
            &container
                .get("a", InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        )
    );
}

#[test]
fn testNoExceptionWhenSetSyntheticServiceOnACompiledContainer() {
    let mut container = ContainerBuilder::new();
    let def = Definition::with_class("stdClass");
    def.set_synthetic(true).set_public(true);
    container.set_definition("a", def).unwrap();
    support::compile(&mut container, false).unwrap();
    let a = std_class();
    container.set("a", Some(a.clone())).unwrap();
    assert!(
        a.identical(
            &container
                .get("a", InvalidBehavior::Exception)
                .unwrap()
                .unwrap()
        )
    );
}

#[test]
fn testThrowsExceptionWhenSetDefinitionOnACompiledContainer() {
    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    support::compile(&mut container, false).unwrap();

    let e = container
        .set_definition("a", Definition::new(None, PhpArray::new()))
        .unwrap_err();
    assert!(e.instance_of("BadMethodCallException"), "{}", e.class());
}

#[test]
fn testAbstractAlias() {
    let mut container = ContainerBuilder::new();

    let abstract_ = Definition::with_class("AbstractClass");
    abstract_.set_abstract(true).set_public(true);

    container
        .set_definition("abstract_service", abstract_)
        .unwrap();
    container
        .set_alias("abstract_alias", "abstract_service")
        .unwrap()
        .set_public(true);

    support::compile(&mut container, false).unwrap();

    assert_eq!(
        "abstract_service",
        container.get_alias("abstract_alias").unwrap().to_string()
    );
}

/// A container whose class registry has the classes the class-from-id
/// tests name.
fn class_from_id_container() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\CaseSensitiveClass",
    ));
    registry.add_class(ClassMetadata::class("DateTimeImmutable"));
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\DependencyInjection\\Tests\\FooClass",
    ));
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
}

#[test]
fn testClassFromId() {
    let class = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\CaseSensitiveClass";
    let mut container = class_from_id_container();

    let autoload_class = container.register(class, None).unwrap();
    support::compile(&mut container, false).unwrap();

    assert_eq!(Some(class.to_string()), autoload_class.class());
}

/// `expectException(RuntimeException::class)` and
/// `expectExceptionMessage($message)` (a substring).
#[track_caller]
fn assert_no_class(id: &str, message: &str) {
    let mut container = class_from_id_container();

    container.register(id, None).unwrap();

    let e = support::compile(&mut container, false).unwrap_err();
    assert!(e.instance_of("RuntimeException"), "{}", e.class());
    assert!(e.message().contains(message), "{}", e.message());
}

#[test]
fn testNoClassFromGlobalNamespaceClassId() {
    assert_no_class(
        "DateTimeImmutable",
        "The definition for \"DateTimeImmutable\" has no class attribute, and appears to reference a class or interface in the global namespace.",
    );
}

#[test]
fn testNoClassFromGlobalNamespaceClassIdWithLeadingSlash() {
    assert_no_class(
        "\\DateTimeImmutable",
        "The definition for \"\\DateTimeImmutable\" has no class attribute, and appears to reference a class or interface in the global namespace.",
    );
}

#[test]
fn testNoClassFromNamespaceClassIdWithLeadingSlash() {
    assert_no_class(
        "\\Symfony\\Component\\DependencyInjection\\Tests\\FooClass",
        "The definition for \"\\Symfony\\Component\\DependencyInjection\\Tests\\FooClass\" has no class attribute, and appears to reference a class or interface. Please specify the class attribute explicitly or remove the leading backslash by renaming the service to \"Symfony\\Component\\DependencyInjection\\Tests\\FooClass\" to get rid of this error.",
    );
}

#[test]
fn testNoClassFromNonClassId() {
    assert_no_class("123_abc", "The definition for \"123_abc\" has no class.");
}

#[test]
fn testNoClassFromNsSeparatorId() {
    assert_no_class("\\foo", "The definition for \"\\foo\" has no class.");
}

#[test]
fn testGetThrownServiceNotFoundExceptionWithCorrectServiceId() {
    let mut container = ContainerBuilder::new();
    let mut child_argument = PhpArray::new();
    child_argument.insert(
        "non_existent",
        Reference::new("non_existent_service").into(),
    );
    container
        .register("child_service", Some("stdClass"))
        .unwrap()
        .add_argument(Value::Array(child_argument));
    let mut parent_argument = PhpArray::new();
    parent_argument.insert("child_service", Reference::new("child_service").into());
    container
        .register("parent_service", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .add_argument(Value::Array(parent_argument));

    let e = support::compile(&mut container, false).unwrap_err();
    assert!(e.is(&ErrorKind::ServiceNotFound));
    assert!(
        e.message().contains(
            "The service \"child_service\" has a dependency on a non-existent service \"non_existent_service\"."
        ),
        "{}",
        e.message()
    );
}

#[test]
fn testUnusedServiceRemovedByPassAndServiceNotFoundExceptionWasNotThrown() {
    let mut container = ContainerBuilder::new();
    let mut argument = PhpArray::new();
    argument.insert(
        "non_existent_service",
        Reference::new("non_existent_service").into(),
    );
    container
        .register("service", Some("stdClass"))
        .unwrap()
        .add_argument(Value::Array(argument));

    if let Err(e) = support::compile(&mut container, false) {
        assert!(!e.is(&ErrorKind::ServiceNotFound), "Should not be thrown");
        panic!("{e:?}");
    }
}

#[test]
fn testDecoratedSelfReferenceInvolvingPrivateServices() {
    let mut container = ContainerBuilder::new();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_property("bar", Reference::new("foo"));
    container
        .register("baz", Some("stdClass"))
        .unwrap()
        .set_property("inner", Reference::new("baz.inner"))
        .set_decorated_service(Some("foo"), None, 0, InvalidBehavior::Exception)
        .unwrap();

    support::compile(&mut container, false).unwrap();

    assert_eq!(
        vec!["service_container"],
        container.get_definitions().keys().collect::<Vec<_>>()
    );
}

// Object creation: the fixture classes these tests create, as Rust
// constructors (`Tests/Fixtures/includes/foo.php`, `classes.php`,
// `Fixtures/ScalarFactory.php` and the classes at the end of
// `ContainerBuilderTest.php`).

const TESTS_NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\";

/// `FailingSetupService::$attempts` and `FailsOnceConfigurator::$calls`.
#[derive(Default)]
struct Statics {
    attempts: AtomicUsize,
    calls: AtomicUsize,
}

fn runtime_exception(message: &str) -> Error {
    Error::new(ErrorKind::Other("RuntimeException".to_owned()), message)
}

fn object_of(value: &Value) -> &ServiceObject {
    php2rs_rustfony_dependency_injection::object::downcast::<ServiceObject>(value).unwrap()
}

fn property(value: &Value, name: &str) -> Value {
    object_of(value).property(name).unwrap_or_default()
}

fn first_argument(args: &PhpArray) -> Value {
    args.values().next().cloned().unwrap_or_default()
}

/// `new Bar\FooClass($arguments)`.
fn bar_foo_class(args: &PhpArray) -> ServiceObject {
    let arguments = args
        .values()
        .next()
        .cloned()
        .unwrap_or_else(|| Value::Array(PhpArray::new()));
    let mut object = ServiceObject::new("Bar\\FooClass");
    for name in ["qux", "foo", "moo", "otherInstances", "bar"] {
        object = object.with_property(name, Value::Null);
    }
    for name in ["initialized", "configured", "called"] {
        object = object.with_property(name, Value::Bool(false));
    }
    object
        .with_property("arguments", arguments)
        .method("initialize", |this, _| {
            this.set_property("initialized", Value::Bool(true));
            Ok(Value::Null)
        })
        .method("configure", |this, _| {
            this.set_property("configured", Value::Bool(true));
            Ok(Value::Null)
        })
        .method("setBar", |this, args| {
            this.set_property("bar", args.first().cloned().unwrap_or_default());
            Ok(Value::Null)
        })
        .method("setOtherInstances", |this, args| {
            this.set_property("otherInstances", args.first().cloned().unwrap_or_default());
            Ok(Value::Null)
        })
}

/// `$instance->configure()`.
fn configure_instance(instance: &Value) -> Result<Value> {
    call_method(instance, "configure", &[])
}

/// `new BazClass()` (or `BarClass`, which extends it).
fn baz_class(class: &str) -> ServiceObject {
    let object = ServiceObject::new(class)
        .method("setFoo", |_, _| Ok(Value::Null))
        .method("configure", |_, args| {
            configure_instance(&args.first().cloned().unwrap_or_default())
        });
    if class == "BarClass" {
        object
            .implements("BazClass")
            .with_property("foo", Value::from("foo"))
            .method("setBaz", |this, args| {
                // protected $baz
                this.set_property("\0*\0baz", args.first().cloned().unwrap_or_default());
                Ok(Value::Null)
            })
            .method("getBaz", |this, _| {
                Ok(this.property("\0*\0baz").unwrap_or_default())
            })
    } else {
        object
    }
}

/// `new WitherFailingSetup()`.
fn wither_failing_setup() -> ServiceObject {
    ServiceObject::new(format!("{TESTS_NS}WitherFailingSetup"))
        .method(
            "withNothing",
            |_, _| Ok(wither_failing_setup().into_value()),
        )
        .method("fail", |_, _| Err(runtime_exception("Setup failed.")))
}

fn static_method(
    name: &str,
    f: impl Fn(&PhpArray) -> Result<Value> + Send + Sync + 'static,
) -> MethodMetadata {
    MethodMetadata::public(name)
        .with_static(true)
        .with_implementation(f)
}

fn create_fixtures(statics: &Arc<Statics>) -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    add_test_file_classes(&mut registry);
    // `Fixtures/FooWithAbstractArgument.php`: `__construct(string $baz,
    // string $bar)`, private properties.
    registry.add_class(
        ClassMetadata::class(
            "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooWithAbstractArgument",
        )
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![
            ParameterMetadata::new("baz", Some("string")),
            ParameterMetadata::new("bar", Some("string")),
        ]))
        .with_constructor(|_| {
            Ok(ServiceObject::new(
                "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooWithAbstractArgument",
            )
            .into_value())
        }),
    );
    registry.add_class(
        ClassMetadata::class("Bar\\FooClass")
            .with_constructor(|args| Ok(bar_foo_class(args).into_value()))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(static_method("getInstance", |args| {
                let object = bar_foo_class(args);
                object.set_property("called", Value::Bool(true));
                Ok(object.into_value())
            })),
    );
    registry.add_class(
        ClassMetadata::class("BazClass")
            .with_constructor(|_| Ok(baz_class("BazClass").into_value()))
            .with_method(static_method("getInstance", |_| {
                Ok(baz_class("BazClass").into_value())
            }))
            .with_method(static_method("configureStatic", |args| {
                configure_instance(&first_argument(args))
            }))
            .with_method(static_method("configureStatic1", |_| Ok(Value::Null))),
    );
    registry.add_class(
        ClassMetadata::class("BarClass")
            .with_parent("BazClass")
            .with_constructor(|_| Ok(baz_class("BarClass").into_value())),
    );
    registry.add_class(
        ClassMetadata::class("BarUserClass")
            .with_constructor(|args| {
                Ok(ServiceObject::new("BarUserClass")
                    .with_property("foo", Value::Null)
                    .with_property("bar", first_argument(args))
                    .into_value())
            })
            .with_method(MethodMetadata::public("__construct")),
    );
    registry.add_class(
        ClassMetadata::class("BazInvokableFactory").with_constructor(|_| {
            Ok(ServiceObject::new("BazInvokableFactory")
                .method("__invoke", |_, _| Ok(baz_class("BazClass").into_value()))
                .into_value())
        }),
    );
    registry.add_class(
        ClassMetadata::class("BazInvokableConfigurator").with_constructor(|_| {
            Ok(ServiceObject::new("BazInvokableConfigurator")
                .method("__invoke", |_, args| {
                    configure_instance(&args.first().cloned().unwrap_or_default())
                })
                .into_value())
        }),
    );
    registry.add_function(FunctionMetadata {
        name: "sc_configure".to_owned(),
        implementation: Some(Implementation::new(|args| {
            configure_instance(&first_argument(args))
        })),
        ..FunctionMetadata::default()
    });
    registry.add_class(
        ClassMetadata::class("MethodCallClass").with_constructor(|_| {
            Ok(ServiceObject::new("MethodCallClass")
                .with_property("simple", Value::Null)
                .with_property("complex", Value::Null)
                .with_property("\0MethodCallClass\0callPassed", Value::Bool(false))
                .method("callMe", |this, _| {
                    let simple = this.property("simple").unwrap_or_default();
                    let complex = this.property("complex").unwrap_or_default();
                    let passed = matches!(
                        simple,
                        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
                    ) && matches!(complex, Value::Object(_));
                    this.set_property("\0MethodCallClass\0callPassed", Value::Bool(passed));
                    Ok(Value::Null)
                })
                .method("callPassed", |this, _| {
                    Ok(this
                        .property("\0MethodCallClass\0callPassed")
                        .unwrap_or_default())
                })
                .into_value())
        }),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{TESTS_NS}Fixtures\\ScalarFactory")).with_method(
            static_method("getSomeValue", |_| Ok(Value::from("some value"))),
        ),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{TESTS_NS}E"))
            .with_constructor(|args| {
                let mut object = ServiceObject::new(format!("{TESTS_NS}E"));
                for (i, name) in [(0, "first"), (1, "second")] {
                    let value = args
                        .get(&Key::Int(i))
                        .or_else(|| args.get(&Key::from(name)))
                        .cloned()
                        .unwrap_or_else(|| Value::from(""));
                    object = object.with_property(name, value);
                }
                Ok(object.into_value())
            })
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("first", None).with_default(Value::from("")),
                ParameterMetadata::new("second", None).with_default(Value::from("")),
            ])),
    );
    let attempts = statics.clone();
    let attempts_static = statics.clone();
    registry.add_class(
        ClassMetadata::class(&format!("{TESTS_NS}FailingSetupService"))
            .with_constructor(move |_| {
                let attempts = attempts.clone();
                Ok(ServiceObject::new(format!("{TESTS_NS}FailingSetupService"))
                    .with_property("count", Value::from(0))
                    .method("fail", move |_, _| {
                        attempts.attempts.fetch_add(1, Ordering::SeqCst);
                        Err(runtime_exception("Setup failed."))
                    })
                    .into_value())
            })
            .with_method(static_method("failToConfigure", move |_| {
                attempts_static.attempts.fetch_add(1, Ordering::SeqCst);
                Err(runtime_exception("Configuration failed."))
            }))
            .with_property(PropertyMetadata {
                name: "count".to_owned(),
                type_: Some("int".to_owned()),
                default: Some(Value::from(0)),
                ..PropertyMetadata::default()
            }),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{TESTS_NS}WitherFailingSetup"))
            .with_constructor(|_| Ok(wither_failing_setup().into_value())),
    );
    for (class, property, setter) in [
        ("CircularSetterA", "b", "setB"),
        ("CircularSetterB", "a", "setA"),
    ] {
        registry.add_class(
            ClassMetadata::class(&format!("{TESTS_NS}{class}")).with_constructor(move |_| {
                Ok(ServiceObject::new(format!("{TESTS_NS}{class}"))
                    .with_property(property, Value::Null)
                    .method(setter, move |this, args| {
                        this.set_property(property, args.first().cloned().unwrap_or_default());
                        Ok(Value::Null)
                    })
                    .into_value())
            }),
        );
    }
    let calls = statics.clone();
    registry.add_class(
        ClassMetadata::class(&format!("{TESTS_NS}FailsOnceConfigurator")).with_method(
            static_method("configure", move |_| {
                if calls.calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    return Err(runtime_exception("First attempt fails."));
                }
                Ok(Value::Null)
            }),
        ),
    );
    Arc::new(registry)
}

/// A builder that creates the fixture classes.
fn creating_builder() -> (ContainerBuilder, Arc<Statics>) {
    let statics = Arc::new(Statics::default());
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(create_fixtures(&statics));
    (builder, statics)
}

fn get(builder: &mut ContainerBuilder, id: &str) -> Value {
    builder
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

fn get_err(builder: &mut ContainerBuilder, id: &str) -> Error {
    builder.get(id, InvalidBehavior::Exception).unwrap_err()
}

fn instance_of(value: &Value, class: &str) -> bool {
    value
        .as_object()
        .is_some_and(|o| o.class() == class || o.instance_of(class))
}

#[test]
fn testGetCreatesServiceBasedOnDefinition() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo", Some("stdClass")).unwrap();

    assert!(
        matches!(get(&mut builder, "foo"), Value::Object(_)),
        "->get() returns the service definition associated with the id"
    );
}

#[test]
fn testGetReturnsSameInstanceWhenServiceIsShared() {
    let mut builder = ContainerBuilder::new();
    builder.register("bar", Some("stdClass")).unwrap();

    assert!(
        get(&mut builder, "bar").identical(&get(&mut builder, "bar")),
        "->get() always returns the same instance if the service is shared"
    );
}

#[test]
fn testNonSharedServicesReturnsDifferentInstances() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_shared(false);

    assert!(!get(&mut builder, "bar").identical(&get(&mut builder, "bar")));
}

#[test]
fn testGetThrowsCircularReferenceExceptionIfServiceHasReferenceToItself() {
    let mut builder = ContainerBuilder::new();
    builder
        .register("baz", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([Reference::new("baz").into()]));

    assert!(get_err(&mut builder, "baz").is(&ErrorKind::ServiceCircularReference));
}

#[test]
fn testCreateService() {
    // `setFile()`'s file is not loaded: the class is in the registry.
    let (mut builder, _) = creating_builder();
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .set_file(Some("Fixtures/includes/foo.php"));
    builder
        .register("foo2", Some("Bar\\FooClass"))
        .unwrap()
        .set_file(Some("Fixtures/includes/%file%.php"));
    builder.set_parameter("file", "foo").unwrap();
    assert!(
        instance_of(&get(&mut builder, "foo1"), "Bar\\FooClass"),
        "->createService() requires the file defined by the service definition"
    );
    assert!(
        instance_of(&get(&mut builder, "foo2"), "Bar\\FooClass"),
        "->createService() replaces parameters in the file provided by the service definition"
    );
}

#[test]
fn testCreateProxyWithRealServiceInstantiator() {
    let (mut builder, _) = creating_builder();
    builder.set_proxy_instantiator(Arc::new(
        php2rs_rustfony_dependency_injection::lazy_proxy::RealServiceInstantiator,
    ));

    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .set_file(Some("Fixtures/includes/foo.php"));
    builder.get_definition("foo1").unwrap().set_lazy(true);

    let foo1 = get(&mut builder, "foo1");

    assert!(
        foo1.identical(&get(&mut builder, "foo1")),
        "The same proxy is retrieved on multiple subsequent calls"
    );
    assert_eq!("Bar\\FooClass", foo1.as_object().unwrap().class());
}

/// `$builder`, shared as a kernel holds it: lazy arguments resolve
/// through it (upstream's closures capture `$this`).
fn shared_builder(builder: ContainerBuilder) -> Arc<std::sync::Mutex<ContainerBuilder>> {
    let shared = Arc::new(std::sync::Mutex::new(builder));
    shared.lock().unwrap().set_shared(Arc::downgrade(&shared));
    shared
}

#[test]
fn testCreateServiceWithIteratorArgument() {
    use php2rs_rustfony_dependency_injection::object::downcast;

    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class("LazyContext").with_constructor(|args| {
            let object = ServiceObject::new("LazyContext");
            object.set_property(
                "lazyValues",
                args.get(&Key::Int(0)).cloned().unwrap_or_default(),
            );
            object.set_property(
                "lazyEmptyValues",
                args.get(&Key::Int(1)).cloned().unwrap_or_default(),
            );
            Ok(object.into_value())
        }),
    );
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    builder.register("bar", Some("stdClass")).unwrap();
    let mut values = PhpArray::new();
    values.insert(Key::from("k1"), Reference::new("bar").into());
    let _ = values.push(Reference::with_behavior("invalid", InvalidBehavior::Ignore).into());
    builder
        .register("lazy_context", Some("LazyContext"))
        .unwrap()
        .set_arguments(PhpArray::list([
            IteratorArgument::new(values).to_value(),
            IteratorArgument::new(PhpArray::new()).to_value(),
        ]));
    let builder = shared_builder(builder);

    let lazy_context = get(&mut builder.lock().unwrap(), "lazy_context");
    let lazy_values = property(&lazy_context, "lazyValues");
    let lazy_empty_values = property(&lazy_context, "lazyEmptyValues");
    let lazy_values = downcast::<RewindableGenerator>(&lazy_values).unwrap();
    let lazy_empty_values = downcast::<RewindableGenerator>(&lazy_empty_values).unwrap();
    assert_eq!(1, lazy_values.count().unwrap());
    assert_eq!(0, lazy_empty_values.count().unwrap());

    let mut i = 0;
    for pair in lazy_values.get_iterator() {
        let (k, v) = pair.unwrap();
        i += 1;
        assert_eq!(Value::from("k1"), k);
        assert!(instance_of(&v, "stdClass"));
    }

    // The second argument should have been ignored.
    assert_eq!(1, i);

    assert_eq!(0, lazy_empty_values.get_iterator().count());
}

#[test]
fn testServiceLocator() {
    use php2rs_rustfony_dependency_injection::service_locator::register_classes;

    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    let mut factories = PhpArray::new();
    factories.insert(
        Key::from("bar"),
        ServiceClosureArgument::new(Reference::new("bar_service").into()).to_value(),
    );
    factories.insert(
        Key::from("baz"),
        ServiceClosureArgument::new(
            Reference::typed(
                "baz_service",
                "stdClass",
                InvalidBehavior::Exception,
                None,
                PhpArray::new(),
            )
            .into(),
        )
        .to_value(),
    );
    container
        .register(
            "foo_service",
            Some("Symfony\\Component\\DependencyInjection\\ServiceLocator"),
        )
        .unwrap()
        .set_public(true)
        .add_argument(Value::Array(factories));
    container
        .register("bar_service", Some("stdClass"))
        .unwrap()
        .set_arguments(PhpArray::list([Reference::new("baz_service").into()]))
        .set_public(true);
    container.register("baz_service", Some("stdClass")).unwrap();
    container.compile(false).unwrap();
    let container = shared_builder(container);

    let foo = get(&mut container.lock().unwrap(), "foo_service");
    let locator =
        php2rs_rustfony_dependency_injection::object::downcast::<ServiceLocator>(&foo).unwrap();
    let bar = get(&mut container.lock().unwrap(), "bar_service");
    assert!(bar.identical(&locator.get("bar").unwrap()));
}

/// The compiled builder standing in for the container `PhpDumper` writes
/// gets the parameters that container is given.
#[test]
fn add_build_parameters_gives_dumped_container_parameters() {
    let mut container = ContainerBuilder::new();
    container.compile(false).unwrap();
    container.add_build_parameters(1_700_000_000);

    assert_eq!(
        Value::from(1_700_000_000),
        container.get_parameter("container.build_time").unwrap()
    );
    assert_eq!(
        Value::from("web=0"),
        container.get_parameter("container.runtime_mode").unwrap()
    );
    let id = container.get_parameter("container.build_id").unwrap();
    let id = id.to_php_string().unwrap().to_string_lossy().into_owned();
    assert_eq!(8, id.len());
    assert!(id.bytes().all(|b| b.is_ascii_hexdigit()));
    let hash = container.get_parameter("container.build_hash").unwrap();
    let hash = hash.to_php_string().unwrap().to_string_lossy().into_owned();
    assert!(hash.starts_with(|c: char| !c.is_ascii_lowercase()));
    assert!(!hash.contains(['.', '_']));
}

#[test]
fn testCreateServiceClass() {
    let mut builder = ContainerBuilder::new();
    builder.register("foo1", Some("%class%")).unwrap();
    builder.set_parameter("class", "stdClass").unwrap();
    assert!(
        instance_of(&get(&mut builder, "foo1"), "stdClass"),
        "->createService() replaces parameters in the class provided by the service definition"
    );
}

#[test]
fn testCreateServiceArguments() {
    let (mut builder, _) = creating_builder();
    builder.register("bar", Some("stdClass")).unwrap();
    let mut argument = PhpArray::new();
    argument.insert(Key::from("foo"), s("%value%"));
    argument.insert(Key::from("%value%"), s("foo"));
    let _ = argument.push(Reference::new("bar").into());
    let _ = argument.push(s("%%unescape_it%%"));
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .add_argument(Value::Array(argument));
    builder.set_parameter("value", "bar").unwrap();

    let mut expected = PhpArray::new();
    expected.insert(Key::from("foo"), s("bar"));
    expected.insert(Key::from("bar"), s("foo"));
    let _ = expected.push(get(&mut builder, "bar"));
    let _ = expected.push(s("%unescape_it%"));
    let foo1 = get(&mut builder, "foo1");
    assert_eq!(
        Value::Array(expected),
        property(&foo1, "arguments"),
        "->createService() replaces parameters and service references in the arguments provided by the service definition"
    );
}

#[test]
fn testCreateServiceFactory() {
    let (mut builder, _) = creating_builder();
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_factory("Bar\\FooClass::getInstance");
    builder
        .register("qux", Some("Bar\\FooClass"))
        .unwrap()
        .set_factory(PhpArray::list([s("Bar\\FooClass"), s("getInstance")]));
    builder
        .register("bar", Some("Bar\\FooClass"))
        .unwrap()
        .set_factory(PhpArray::list([
            Definition::with_class("Bar\\FooClass").into(),
            s("getInstance"),
        ]));
    builder
        .register("baz", Some("Bar\\FooClass"))
        .unwrap()
        .set_factory(PhpArray::list([
            Reference::new("bar").into(),
            s("getInstance"),
        ]));
    builder
        .register("inline", Some("BazClass"))
        .unwrap()
        .set_factory(Definition::with_class("BazInvokableFactory"));

    for (id, message) in [
        (
            "foo",
            "->createService() calls the factory method to create the service instance",
        ),
        (
            "qux",
            "->createService() calls the factory method to create the service instance",
        ),
        ("bar", "->createService() uses anonymous service as factory"),
        ("baz", "->createService() uses another service as factory"),
    ] {
        let service = get(&mut builder, id);
        assert_eq!(Value::Bool(true), property(&service, "called"), "{message}");
    }
    assert!(
        instance_of(&get(&mut builder, "inline"), "BazClass"),
        "->createService() calls __invoke on inline Definition factory"
    );
}

#[test]
fn testCreateServiceMethodCalls() {
    let (mut builder, _) = creating_builder();
    builder.register("bar", Some("stdClass")).unwrap();
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .add_method_call(
            "setBar",
            PhpArray::list([Value::Array(PhpArray::list([
                s("%value%"),
                Reference::new("bar").into(),
            ]))]),
            false,
        )
        .unwrap();
    builder.set_parameter("value", "bar").unwrap();
    let bar = get(&mut builder, "bar");
    let foo1 = get(&mut builder, "foo1");
    assert_eq!(
        Value::Array(PhpArray::list([s("bar"), bar])),
        property(&foo1, "bar"),
        "->createService() replaces the values in the method calls arguments"
    );
}

#[test]
fn testCreateServiceMethodCallsWithEscapedParam() {
    let (mut builder, _) = creating_builder();
    builder.register("bar", Some("stdClass")).unwrap();
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .add_method_call(
            "setBar",
            PhpArray::list([Value::Array(PhpArray::list([s("%%unescape_it%%")]))]),
            false,
        )
        .unwrap();
    builder.set_parameter("value", "bar").unwrap();
    let foo1 = get(&mut builder, "foo1");
    assert_eq!(
        Value::Array(PhpArray::list([s("%unescape_it%")])),
        property(&foo1, "bar"),
        "->createService() replaces the values in the method calls arguments"
    );
}

#[test]
fn testCreateServiceProperties() {
    let (mut builder, _) = creating_builder();
    builder.register("bar", Some("stdClass")).unwrap();
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .set_property(
            "bar",
            PhpArray::list([
                s("%value%"),
                Reference::new("bar").into(),
                s("%%unescape_it%%"),
            ]),
        );
    builder.set_parameter("value", "bar").unwrap();
    let bar = get(&mut builder, "bar");
    let foo1 = get(&mut builder, "foo1");
    assert_eq!(
        Value::Array(PhpArray::list([s("bar"), bar, s("%unescape_it%")])),
        property(&foo1, "bar"),
        "->createService() replaces the values in the properties"
    );
}

#[test]
fn testCreateServiceConfigurator() {
    let (mut builder, _) = creating_builder();
    builder
        .register("foo1", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator("sc_configure");
    builder
        .register("foo2", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator(PhpArray::list([s("%class%"), s("configureStatic")]));
    builder.set_parameter("class", "BazClass").unwrap();
    builder.register("baz", Some("BazClass")).unwrap();
    builder
        .register("foo3", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator(PhpArray::list([
            Reference::new("baz").into(),
            s("configure"),
        ]));
    let baz = builder.get_definition("baz").unwrap();
    builder
        .register("foo4", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator(PhpArray::list([baz.into(), s("configure")]));
    builder
        .register("foo5", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator("foo");
    builder
        .register("foo6", Some("Bar\\FooClass"))
        .unwrap()
        .set_configurator(Definition::with_class("BazInvokableConfigurator"));

    for (id, message) in [
        ("foo1", "->createService() calls the configurator"),
        ("foo2", "->createService() calls the configurator"),
        ("foo3", "->createService() calls the configurator"),
        ("foo4", "->createService() calls the configurator"),
        (
            "foo6",
            "->createService() calls __invoke on inline Definition configurator",
        ),
    ] {
        let service = get(&mut builder, id);
        assert_eq!(
            Value::Bool(true),
            property(&service, "configured"),
            "{message}"
        );
    }

    let e = get_err(&mut builder, "foo5");
    assert!(e.instance_of("InvalidArgumentException"));
    assert_eq!(
        "The configure callable for class \"Bar\\FooClass\" is not a callable.",
        e.message(),
        "->createService() throws an InvalidArgumentException if the configure callable is not a valid callable"
    );
}

#[test]
fn testInitializePropertiesBeforeMethodCalls() {
    let (mut container, _) = creating_builder();
    container.register("foo", Some("stdClass")).unwrap();
    let bar = container.register("bar", Some("MethodCallClass")).unwrap();
    bar.set_public(true)
        .set_property("simple", "bar")
        .set_property("complex", Reference::new("foo"));
    bar.add_method_call("callMe", PhpArray::new(), false)
        .unwrap();

    support::compile(&mut container, false).unwrap();

    let bar = get(&mut container, "bar");
    assert_eq!(
        Value::Bool(true),
        call_method(&bar, "callPassed", &[]).unwrap(),
        "->compile() initializes properties before method calls"
    );
}

#[test]
fn testScalarService() {
    let (mut container, _) = creating_builder();
    container
        .register("foo", Some("string"))
        .unwrap()
        .set_factory(PhpArray::list([
            s(&format!("{TESTS_NS}Fixtures\\ScalarFactory")),
            s("getSomeValue"),
        ]));
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_property("foo", Reference::new("foo"))
        .set_public(true);
    support::compile(&mut container, false).unwrap();

    let bar = get(&mut container, "bar");
    assert_eq!(s("some value"), property(&bar, "foo"));
}

#[test]
fn testInlinedDefinitions() {
    let (mut container, _) = creating_builder();
    let definition: Value = Definition::with_class("BarClass").into();

    container
        .register("bar_user", Some("BarUserClass"))
        .unwrap()
        .add_argument(definition.clone())
        .set_property("foo", definition.clone());

    let bar = container.register("bar", Some("BarClass")).unwrap();
    bar.set_property("foo", definition.clone());
    bar.add_method_call("setBaz", PhpArray::list([definition]), false)
        .unwrap();

    let bar_user = get(&mut container, "bar_user");
    let bar = get(&mut container, "bar");

    assert!(property(&bar_user, "foo").identical(&property(&bar_user, "bar")));
    assert!(property(&bar, "foo").identical(&call_method(&bar, "getBaz", &[]).unwrap()));
    assert!(!property(&bar, "foo").identical(&property(&bar_user, "foo")));
}

#[test]
fn testNamedArgumentBeforeCompile() {
    let (mut container, _) = creating_builder();
    let e = format!("{TESTS_NS}E");
    let mut arguments = PhpArray::new();
    arguments.insert(Key::from("$first"), Value::from(1));
    container
        .register(&e, Some(&e))
        .unwrap()
        .set_public(true)
        .set_arguments(arguments);

    let service = get(&mut container, &e);

    assert_eq!(Value::from(1), property(&service, "first"));
}

/// `try { $builder->get($id); } catch (\RuntimeException $e) {}`: the
/// message.
fn runtime_message(builder: &mut ContainerBuilder, id: &str) -> String {
    let e = get_err(builder, id);
    assert!(e.instance_of("RuntimeException"), "{}", e.class());
    e.message()
}

#[test]
fn testGetEvictsSharedServiceWhenMethodCallFails() {
    let (mut builder, statics) = creating_builder();
    builder
        .register("foo", Some(&format!("{TESTS_NS}FailingSetupService")))
        .unwrap()
        .add_method_call("fail", PhpArray::new(), false)
        .unwrap();

    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "foo"),
        "->get() should throw when a method call fails"
    );
    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "foo"),
        "->get() should throw again instead of returning a partially-configured service"
    );

    assert_eq!(2, statics.attempts.load(Ordering::SeqCst));
}

#[test]
fn testGetEvictsSharedServiceWhenPropertyInjectionFails() {
    let (mut builder, _) = creating_builder();
    builder
        .register("foo", Some(&format!("{TESTS_NS}FailingSetupService")))
        .unwrap()
        .set_property("count", "not-a-number");

    let first = get_err(&mut builder, "foo");
    assert_eq!(
        "TypeError",
        first.class(),
        "->get() should throw when injecting a property fails"
    );
    let second = get_err(&mut builder, "foo");
    assert_eq!(
        "TypeError",
        second.class(),
        "->get() should throw again instead of returning a partially-configured service"
    );
}

#[test]
fn testGetEvictsSharedServiceWhenConfiguratorIsNotACallable() {
    let (mut builder, _) = creating_builder();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_configurator("there_is_no_such_configurator_function");

    assert!(
        get_err(&mut builder, "foo").is(&ErrorKind::InvalidArgument),
        "->get() should throw when the configurator is not a callable"
    );
    assert!(
        get_err(&mut builder, "foo").is(&ErrorKind::InvalidArgument),
        "->get() should throw again instead of returning a partially-configured service"
    );
}

#[test]
fn testGetEvictsSharedServiceWhenConfiguratorFails() {
    let (mut builder, statics) = creating_builder();
    builder
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_configurator(PhpArray::list([
            s(&format!("{TESTS_NS}FailingSetupService")),
            s("failToConfigure"),
        ]));

    assert_eq!(
        "Configuration failed.",
        runtime_message(&mut builder, "foo"),
        "->get() should throw when the configurator fails"
    );
    assert_eq!(
        "Configuration failed.",
        runtime_message(&mut builder, "foo"),
        "->get() should throw again instead of returning a partially-configured service"
    );

    assert_eq!(2, statics.attempts.load(Ordering::SeqCst));
}

#[test]
fn testGetEvictsWitherServiceWhenSetupFails() {
    let (mut builder, _) = creating_builder();
    let wither = builder
        .register("wither", Some(&format!("{TESTS_NS}WitherFailingSetup")))
        .unwrap();
    wither
        .add_method_call("withNothing", PhpArray::new(), true)
        .unwrap();
    wither
        .add_method_call("fail", PhpArray::new(), false)
        .unwrap();

    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "wither"),
        "->get() should throw when a method call fails after the last wither"
    );
    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "wither"),
        "->get() should throw again instead of returning a partially-configured service"
    );
}

#[test]
fn testGetEvictsPrivateSharedServiceWhenSetupFails() {
    let (mut builder, statics) = creating_builder();
    builder
        .register("failer", Some(&format!("{TESTS_NS}FailingSetupService")))
        .unwrap()
        .add_method_call("fail", PhpArray::new(), false)
        .unwrap();
    for id in ["consumer1", "consumer2"] {
        builder
            .register(id, Some("stdClass"))
            .unwrap()
            .set_public(true)
            .set_property("failer", Reference::new("failer"));
    }
    support::compile(&mut builder, false).unwrap();

    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "consumer1"),
        "->get() should throw when building a private dependency fails"
    );
    assert_eq!(
        "Setup failed.",
        runtime_message(&mut builder, "consumer1"),
        "->get() should throw again instead of returning a partially-configured service"
    );

    assert_eq!(2, statics.attempts.load(Ordering::SeqCst));
}

#[test]
fn testCircularSetterInjectionRetriesAfterFailure() {
    let (mut builder, _) = creating_builder();
    builder
        .register("a", Some(&format!("{TESTS_NS}CircularSetterA")))
        .unwrap()
        .set_public(true)
        .add_method_call("setB", PhpArray::list([Reference::new("b").into()]), false)
        .unwrap();
    builder
        .register("b", Some(&format!("{TESTS_NS}CircularSetterB")))
        .unwrap()
        .add_method_call("setA", PhpArray::list([Reference::new("a").into()]), false)
        .unwrap()
        .set_configurator(PhpArray::list([
            s(&format!("{TESTS_NS}FailsOnceConfigurator")),
            s("configure"),
        ]));

    assert_eq!(
        "First attempt fails.",
        runtime_message(&mut builder, "a"),
        "->get() should throw when configuring a service of the circular graph fails"
    );

    let a = get(&mut builder, "a");

    let b = property(&a, "b");
    assert!(instance_of(&b, &format!("{TESTS_NS}CircularSetterB")));
    assert!(a.identical(&property(&b, "a")));
}

/// `Fixtures/includes/classes.php`'s `Foo` (`cloneFoo()` counts its
/// clones in `Foo::$counter`) and `SingleMethodInterface`, as a registry.
static FOO_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn foo() -> Value {
    ServiceObject::new("Foo")
        .method("cloneFoo", |_, _| {
            FOO_COUNTER.fetch_add(1, Ordering::SeqCst);
            Ok(foo())
        })
        .into_value()
}

fn lazy_closure_builder(
    id: &str,
    class: &str,
    lazy: bool,
) -> Arc<std::sync::Mutex<ContainerBuilder>> {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class("Foo")
            .with_method(MethodMetadata::public("cloneFoo"))
            .with_constructor(|_| Ok(foo())),
    );
    registry.add_class(
        ClassMetadata::interface("SingleMethodInterface")
            .with_method(MethodMetadata::public("theMethod")),
    );
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    let mut callable = PhpArray::new();
    callable.insert(Key::Int(0), Reference::new("foo").into());
    callable.insert(Key::Int(1), Value::from("cloneFoo"));
    builder
        .register(id, Some(class))
        .unwrap()
        .set_public(true)
        .set_factory(PhpArray::list([
            Value::from("Closure"),
            Value::from("fromCallable"),
        ]))
        .set_lazy(lazy)
        .set_arguments(PhpArray::list([Value::Array(callable)]));
    builder.register("foo", Some("Foo")).unwrap();
    builder.compile(false).unwrap();
    shared_builder(builder)
}

#[test]
fn testClosureProxy() {
    let builder = lazy_closure_builder("closure_proxy", "SingleMethodInterface", true);

    let proxy = get(&mut builder.lock().unwrap(), "closure_proxy");
    assert!(instance_of(&proxy, "SingleMethodInterface"));
    assert!(instance_of(
        &call_method(&proxy, "theMethod", &[]).unwrap(),
        "Foo"
    ));
}

#[test]
fn testClosureProxyWithStaticMethod() {
    const MY_CALLABLE: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\MyCallable";
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::interface("SingleMethodInterface")
            .with_method(MethodMetadata::public("theMethod")),
    );
    registry.add_class(
        ClassMetadata::class(MY_CALLABLE)
            .with_method(MethodMetadata::public("__invoke"))
            .with_method(static_method("theMethodImpl", |_| Ok(Value::Int(124)))),
    );
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    builder
        .register("closure_proxy", Some("SingleMethodInterface"))
        .unwrap()
        .set_public(true)
        .set_factory(PhpArray::list([
            Value::from("Closure"),
            Value::from("fromCallable"),
        ]))
        .set_arguments(PhpArray::list([Value::Array(PhpArray::list([
            Value::from(MY_CALLABLE),
            Value::from("theMethodImpl"),
        ]))]));
    builder.compile(false).unwrap();
    let builder = shared_builder(builder);

    let proxy = get(&mut builder.lock().unwrap(), "closure_proxy");
    assert!(instance_of(&proxy, "SingleMethodInterface"));
    let proxy = get(&mut builder.lock().unwrap(), "closure_proxy");
    assert!(Value::Int(124).identical(&call_method(&proxy, "theMethod", &[]).unwrap()));
}

/// The classes of `Fixtures/ProxyAndInheritance`.
fn proxy_and_inheritance_classes() -> Arc<ClassRegistry> {
    const NS: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ProxyAndInheritance\\";
    let application = format!("{NS}Application");
    let foo = format!("{NS}Foo");
    // `new Application($foo, $name = 'my-app')`, as `$class`
    let new_application = |class: String| {
        move |args: &PhpArray| {
            let name = args
                .get(&Key::Int(1))
                .cloned()
                .unwrap_or_else(|| Value::from("my-app"));
            Ok(ServiceObject::new(class.as_str())
                .with_property("foo", args.get(&Key::Int(0)).cloned().unwrap_or_default())
                .with_property("name", name)
                .method("getName", |this, _| {
                    Ok(this.property("name").unwrap_or_default())
                })
                .into_value())
        }
    };
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(&application)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("foo", Some(&foo)),
                ParameterMetadata::new("name", Some("string")).with_default(Value::from("my-app")),
            ]))
            .with_method(MethodMetadata::public("getName"))
            .with_constructor(new_application(application.clone())),
    );
    registry.add_class(
        ClassMetadata::class(&format!("{NS}RepackedApplication"))
            .with_parent(&application)
            .with_constructor(new_application(format!("{NS}RepackedApplication"))),
    );
    let mut lazy = ParameterMetadata::new("application", Some(&application));
    lazy.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php2rs_compatibility_tools::value::php_array!["lazy" => true],
    });
    let foo_class = foo.clone();
    registry.add_class(
        ClassMetadata::class(&foo)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![lazy]))
            .with_method(MethodMetadata::public("getApplicationName"))
            .with_constructor(move |args| {
                Ok(ServiceObject::new(foo_class.as_str())
                    .with_property(
                        "application",
                        args.get(&Key::Int(0)).cloned().unwrap_or_default(),
                    )
                    .method("getApplicationName", |this, _| {
                        call_method(
                            &this.property("application").unwrap_or_default(),
                            "getName",
                            &[],
                        )
                    })
                    .into_value())
            }),
    );
    Arc::new(registry)
}

#[test]
fn testProxyAndInheritance() {
    use php2rs_rustfony_dependency_injection::loader::configurator::ContainerConfigurator;
    use php2rs_rustfony_dependency_injection::loader::{PhpFileLoader, shared};

    const NS: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ProxyAndInheritance\\";
    let Some(fixtures) = crate::loader_support::fixtures() else {
        return;
    };
    let tests = fixtures.trim_end_matches("/Fixtures").to_owned();
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(proxy_and_inheritance_classes());
    let container = shared(builder);
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));

    let php_loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(symfony_config::FileLocator::new(Vec::<String>::new())),
        None,
        false,
    );
    let configurator = ContainerConfigurator::new(
        container.clone(),
        php_loader,
        &tests,
        &format!("{tests}/ContainerBuilderTest.php"),
        None,
    );

    let services = configurator.services().unwrap();
    services
        .defaults()
        .autowire(true)
        .unwrap()
        .autoconfigure(true)
        .unwrap()
        .public()
        .unwrap()
        .load(NS, &format!("{fixtures}/ProxyAndInheritance/*"))
        .unwrap();

    services
        .set(
            Some(&format!("{NS}Application")),
            Some(&format!("{NS}RepackedApplication")),
        )
        .unwrap();
    drop(services);

    container.lock().unwrap().compile(true).unwrap();

    let foo = container
        .lock()
        .unwrap()
        .get(&format!("{NS}Foo"), InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    assert!(
        Value::from("my-app").identical(&call_method(&foo, "getApplicationName", &[]).unwrap())
    );
}

#[test]
fn testLazyClosure() {
    use php2rs_rustfony_dependency_injection::closure::Closure;

    let builder = lazy_closure_builder("closure", "Closure", true);

    let cloned = FOO_COUNTER.load(Ordering::SeqCst);
    let closure = get(&mut builder.lock().unwrap(), "closure");
    let closure = Closure::from_value(&closure).unwrap();
    assert_eq!(cloned, FOO_COUNTER.load(Ordering::SeqCst));
    assert!(instance_of(&closure.invoke(&[]).unwrap(), "Foo"));
    assert_eq!(1 + cloned, FOO_COUNTER.load(Ordering::SeqCst));
}

#[test]
fn an_adapter_needs_a_one_method_interface() {
    let builder = lazy_closure_builder("adapter", "Foo", false);
    let error = builder
        .lock()
        .unwrap()
        .get("adapter", InvalidBehavior::Exception)
        .unwrap_err();
    assert_eq!(
        "Cannot create adapter for service \"adapter\" because \"Foo\" is not an interface.",
        error.message()
    );
}

#[test]
fn testCreateLazyProxy() {
    let (mut builder, _) = creating_builder();
    builder
        .set_parameter("foo1_class", "Bar\\FooClass")
        .unwrap();
    builder
        .register("foo1", Some("%foo1_class%"))
        .unwrap()
        .set_lazy(true);
    let builder = shared_builder(builder);

    let foo1 = get(&mut builder.lock().unwrap(), "foo1");

    assert!(
        foo1.identical(&get(&mut builder.lock().unwrap(), "foo1")),
        "The same proxy is retrieved on multiple subsequent calls"
    );
    assert!(instance_of(&foo1, "Bar\\FooClass"));
    assert!(
        php2rs_rustfony_dependency_injection::service_object::is_uninitialized_lazy_object(&foo1)
    );
    let real = php2rs_rustfony_dependency_injection::service_object::initialize_lazy_object(&foo1)
        .unwrap();
    assert!(instance_of(&real, "Bar\\FooClass"));
    assert!(
        !php2rs_rustfony_dependency_injection::service_object::is_uninitialized_lazy_object(&foo1)
    );
    assert!(!real.identical(&foo1), "The real instance is not the proxy");
    assert!(
        foo1.identical(&get(&mut builder.lock().unwrap(), "foo1")),
        "The container keeps the proxy"
    );
}

#[test]
fn testCreateLazyProxyForInlineDefinition() {
    let (mut builder, _) = creating_builder();
    let inline = Definition::new(Some("Bar\\FooClass"), PhpArray::new());
    inline.set_lazy(true);
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_public(true)
        .set_arguments(PhpArray::list([inline.to_value()]));
    let builder = shared_builder(builder);

    let foo = get(&mut builder.lock().unwrap(), "foo");
    let inline = property(&foo, "arguments");

    assert!(instance_of(&inline, "Bar\\FooClass"));
}

#[test]
fn testCreateServiceWithExpression() {
    let (mut builder, _) = creating_builder();
    builder.set_parameter("bar", "bar").unwrap();
    builder.register("bar", Some("BarClass")).unwrap();
    let mut argument = PhpArray::new();
    argument.insert(
        Key::from("foo"),
        Expression::object("service(\"bar\").foo ~ parameter(\"bar\")"),
    );
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .add_argument(Value::Array(argument));
    let foo = get(&mut builder, "foo");
    let arguments = property(&foo, "arguments");
    assert_eq!(
        s("foobar"),
        arguments
            .as_array()
            .unwrap()
            .get(&Key::from("foo"))
            .cloned()
            .unwrap()
    );
}

#[test]
fn testEnvExpressionFunction() {
    let env = Arc::new(support::EnvProcessor::new());
    let (mut container, _) = creating_builder();
    container.set_env_var_resolver(env.clone());
    container
        .register("bar", Some("BarClass"))
        .unwrap()
        .set_public(true)
        .set_property("foo", Expression::object("env(\"BAR_FOO\")"));
    support::compile(&mut container, true).unwrap();

    env.putenv("BAR_FOO=Foo value");

    assert_eq!(s("Foo value"), property(&get(&mut container, "bar"), "foo"));
}

#[test]
fn testExpressionInFactory() {
    let mut container = ContainerBuilder::new();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("bar", Reference::new("bar"));
    container
        .register("bar", Some("string"))
        .unwrap()
        .set_factory("@=arg(0) + args.get(0) + args.count()")
        .add_argument(123);

    support::compile(&mut container, false).unwrap();

    assert_eq!(
        Value::Int(247),
        property(&get(&mut container, "foo"), "bar")
    );
}

/// `new LazyProxyArgument($reference, $interfaces)`.
fn lazy_proxy(reference: Reference, interfaces: impl Into<Value>) -> Value {
    LazyProxyArgument::new(reference, &interfaces.into())
        .unwrap()
        .into()
}

#[test]
fn testResolveServicesWithLazyProxyArgument() {
    let (mut builder, _) = creating_builder();
    builder.register("bar", Some("BarClass")).unwrap();
    let builder = shared_builder(builder);

    let argument = lazy_proxy(Reference::new("bar"), PhpArray::new());
    let proxy = builder.lock().unwrap().resolve_services(&argument).unwrap();

    assert!(instance_of(&proxy, "BarClass"));
    assert!(
        !builder.lock().unwrap().initialized("bar"),
        "The proxied service is not instantiated upfront"
    );

    let bar = get(&mut builder.lock().unwrap(), "bar");
    object_of(&bar).set_property("foo", s("mutated"));

    assert_eq!(
        Some(s("mutated")),
        object_of(&proxy).read_property("foo").unwrap(),
        "The proxy resolves to the shared service"
    );
}

/// `LazyProxyTestInterface` and `FinalLazyProxyImplementation`.
fn add_lazy_proxy_classes(builder: &mut ContainerBuilder) -> (String, String) {
    const NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\";
    let interface = format!("{NS}LazyProxyTestInterface");
    let class = format!("{NS}FinalLazyProxyImplementation");
    let mut registry = Arc::unwrap_or_clone(builder.class_registry());
    registry.add_class(
        ClassMetadata::interface(&interface).with_method(MethodMetadata::public("getSelf")),
    );
    let implementation = {
        let (interface, class) = (interface.clone(), class.clone());
        move |_: &PhpArray| {
            Ok(ServiceObject::new(class.clone())
                .implements(interface.clone())
                .method("getSelf", |_, _| Ok(Value::Null))
                .into_value())
        }
    };
    let mut metadata = ClassMetadata::class(&class)
        .with_interfaces(&[&interface])
        .with_method(MethodMetadata::public("getSelf"))
        .with_constructor(implementation);
    metadata.is_final = true;
    registry.add_class(metadata);
    builder.set_class_registry(Arc::new(registry));
    (interface, class)
}

#[test]
fn testResolveServicesWithLazyProxyArgumentAndExplicitInterface() {
    let (mut builder, _) = creating_builder();
    let (interface, class) = add_lazy_proxy_classes(&mut builder);
    builder.register("bar", Some(&class)).unwrap();
    let builder = shared_builder(builder);

    let argument = lazy_proxy(Reference::new("bar"), interface.as_str());
    let proxy = builder.lock().unwrap().resolve_services(&argument).unwrap();

    assert!(instance_of(&proxy, &interface));
    assert!(!instance_of(&proxy, &class));
    assert!(
        !builder.lock().unwrap().initialized("bar"),
        "The proxied service is not instantiated upfront"
    );

    call_method(&proxy, "getSelf", &[]).unwrap();

    assert!(
        builder.lock().unwrap().initialized("bar"),
        "Using the proxy resolves the service"
    );
}

#[test]
fn testResolveServicesWithLazyProxyArgumentAndIgnoredMissingService() {
    let mut builder = ContainerBuilder::new();
    let reference = Reference::with_behavior("bar", InvalidBehavior::Ignore);

    assert_eq!(
        Value::Null,
        builder
            .resolve_services(&lazy_proxy(reference, PhpArray::new()))
            .unwrap()
    );
}

#[test]
fn testResolveServicesWithLazyProxyArgumentOnCompiledContainer() {
    let (mut builder, _) = creating_builder();
    builder
        .register("bar", Some("BarClass"))
        .unwrap()
        .set_public(true);
    builder
        .register("foo", Some("Bar\\FooClass"))
        .unwrap()
        .set_public(true)
        .add_argument(PhpArray::list([lazy_proxy(
            Reference::new("bar"),
            PhpArray::new(),
        )]));
    support::compile(&mut builder, false).unwrap();
    let builder = shared_builder(builder);

    let foo = get(&mut builder.lock().unwrap(), "foo");
    let proxy = first_argument(property(&foo, "arguments").as_array().unwrap());

    assert!(instance_of(&proxy, "BarClass"));
    assert!(
        !builder.lock().unwrap().initialized("bar"),
        "The proxied service is not instantiated upfront"
    );

    let bar = get(&mut builder.lock().unwrap(), "bar");
    object_of(&bar).set_property("foo", s("mutated"));

    assert_eq!(
        Some(s("mutated")),
        object_of(&proxy).read_property("foo").unwrap(),
        "The proxy resolves to the shared service"
    );
}

#[test]
fn testResolveServices() {
    let (mut builder, _) = creating_builder();
    builder.register("foo", Some("Bar\\FooClass")).unwrap();
    let foo = get(&mut builder, "foo");
    assert_eq!(
        foo,
        builder
            .resolve_services(&Reference::new("foo").into())
            .unwrap(),
        "->resolveServices() resolves service references to service instances"
    );
    let mut nested = PhpArray::new();
    nested.insert(
        Key::from("foo"),
        Value::Array(PhpArray::list([s("foo"), Reference::new("foo").into()])),
    );
    let mut expected = PhpArray::new();
    expected.insert(
        Key::from("foo"),
        Value::Array(PhpArray::list([s("foo"), foo.clone()])),
    );
    assert_eq!(
        Value::Array(expected),
        builder.resolve_services(&Value::Array(nested)).unwrap(),
        "->resolveServices() resolves service references to service instances in nested arrays"
    );
    assert_eq!(
        foo,
        builder
            .resolve_services(&Expression::object("service(\"foo\")"))
            .unwrap(),
        "->resolveServices() resolves expressions"
    );
}

#[test]
fn testAliases() {
    let (mut builder, _) = creating_builder();
    builder.register("foo", Some("stdClass")).unwrap();
    builder.set_alias("bar", "foo").unwrap();
    assert!(
        builder.has_alias("bar"),
        "->hasAlias() returns true if the alias exists"
    );
    assert!(
        !builder.has_alias("foobar"),
        "->hasAlias() returns false if the alias does not exist"
    );
    assert_eq!(
        "foo",
        builder.get_alias("bar").unwrap().to_string(),
        "->getAlias() returns the aliased service"
    );
    assert!(builder.has("bar"), "->setAlias() defines a new service");
    let bar = get(&mut builder, "bar");
    let foo = get(&mut builder, "foo");
    assert!(
        bar.identical(&foo),
        "->setAlias() creates a service that is an alias to another one"
    );

    let e = builder.set_alias("foobar", "foobar").unwrap_err();
    assert_message(
        &e,
        "InvalidArgumentException",
        "An alias cannot reference itself, got a circular reference on \"foobar\".",
    );

    let e = builder.get_alias("foobar").unwrap_err();
    assert_message(
        &e,
        "InvalidArgumentException",
        "The service alias \"foobar\" does not exist.",
    );
}

#[test]
fn testAliasesKeepInvalidBehavior() {
    let (mut builder, _) = creating_builder();

    let aliased = Definition::with_class("stdClass");
    aliased
        .add_method_call(
            "setBar",
            PhpArray::list([Reference::with_behavior("bar", InvalidBehavior::Ignore).into()]),
            false,
        )
        .unwrap();
    builder.set_definition("aliased", aliased).unwrap();
    builder.set_alias("alias", "aliased").unwrap();

    assert!(phpunit_equals(&std_class(), &get(&mut builder, "alias")));
}

#[test]
fn testCreateServiceWithAbstractArgument() {
    let (mut builder, _) = creating_builder();
    builder
        .register(
            "foo",
            Some(
                "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooWithAbstractArgument",
            ),
        )
        .unwrap()
        .set_argument(
            "$baz",
            AbstractArgument::new("should be defined by Pass").to_value(),
        )
        .set_public(true);

    support::compile(&mut builder, false).unwrap();

    let e = get_err(&mut builder, "foo");
    assert_message(
        &e,
        "Symfony\\Component\\DependencyInjection\\Exception\\RuntimeException",
        "Argument \"$baz\" of service \"foo\" is abstract: should be defined by Pass.",
    );
}

#[test]
fn testCompileWithResolveEnv() {
    let env = Arc::new(support::EnvProcessor::new());
    env.putenv("DUMMY_ENV_VAR=du%%y");
    env.set_server("DUMMY_SERVER_VAR", "ABC");
    env.set_server("HTTP_DUMMY_VAR", "DEF");

    let (mut container, _) = creating_builder();
    container.set_env_var_resolver(env);
    container.set_parameter("env(FOO)", "Foo").unwrap();
    container
        .set_parameter("env(DUMMY_ENV_VAR)", "GHI")
        .unwrap();
    container
        .set_parameter(
            "bar",
            "%% %env(DUMMY_ENV_VAR)% %env(DUMMY_SERVER_VAR)% %env(HTTP_DUMMY_VAR)%",
        )
        .unwrap();
    container.set_parameter("foo", "%env(FOO)%").unwrap();
    container.set_parameter("baz", "%foo%").unwrap();
    container.set_parameter("qux", "%%quux%%").unwrap();
    container
        .set_parameter("env(HTTP_DUMMY_VAR)", "123")
        .unwrap();
    container
        .register("teatime", Some("stdClass"))
        .unwrap()
        .set_property("foo", "%env(DUMMY_ENV_VAR)%")
        .set_public(true);
    support::compile(&mut container, true).unwrap();

    assert!(s("% du%%y ABC 123").identical(&container.get_parameter("bar").unwrap()));
    assert!(s("Foo").identical(&container.get_parameter("baz").unwrap()));
    assert!(s("du%%y").identical(&property(&get(&mut container, "teatime"), "foo")));
}

#[test]
fn testCastEnv() {
    let (mut container, _) = creating_builder();
    container.set_env_var_resolver(Arc::new(support::EnvProcessor::new()));
    container.set_parameter("env(FAKE)", "123").unwrap();

    let mut properties = PhpArray::new();
    properties.insert("fake", s("%env(int:FAKE)%"));
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_properties(properties);

    support::compile(&mut container, true).unwrap();

    assert!(Value::Int(123).identical(&property(&get(&mut container, "foo"), "fake")));
}

#[test]
fn testEnvAreNullable() {
    let (mut container, _) = creating_builder();
    container.set_env_var_resolver(Arc::new(support::EnvProcessor::new()));
    container.set_parameter("env(FAKE)", Value::Null).unwrap();

    let mut properties = PhpArray::new();
    properties.insert("fake", s("%env(resolve:FAKE)%"));
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_properties(properties);

    support::compile(&mut container, true).unwrap();

    assert_eq!(Value::Null, property(&get(&mut container, "foo"), "fake"));
}

#[test]
fn testPrivateServiceUser() {
    let foo_definition = Definition::with_class("BarClass");
    let foo_user_definition = Definition::with_class("BarUserClass");
    foo_user_definition.set_arguments(PhpArray::list([Reference::new("bar").into()]));
    let (mut container, _) = creating_builder();
    container.set_resource_tracking(false);

    foo_user_definition.set_public(true);
    container
        .add_definitions([
            ("bar".to_string(), foo_definition),
            ("bar_user".to_string(), foo_user_definition.clone()),
            ("bar_user2".to_string(), foo_user_definition),
        ])
        .unwrap();

    support::compile(&mut container, false).unwrap();
    assert_eq!(None, container.get("bar", InvalidBehavior::Null).unwrap());
    let bar = property(&get(&mut container, "bar_user"), "bar");
    assert!(instance_of(&bar, "BarClass"));

    // Ensure that accessing a public service with a shared private service
    // does not make the private service available.
    assert_eq!(None, container.get("bar", InvalidBehavior::Null).unwrap());

    // Ensure the private service is still shared.
    let bar2 = property(&get(&mut container, "bar_user2"), "bar");
    assert!(bar.identical(&bar2));
}

const FIXTURES_NS: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\";

fn tests_class(name: &str) -> String {
    format!("{TESTS_NS}{name}")
}

fn fixtures_class(name: &str) -> String {
    format!("{FIXTURES_NS}{name}")
}

/// The classes the test file declares (`A`, `B`, `X`, `C`, `D`)
/// and `Fixtures/CaseSensitiveClass.php`,
/// `Fixtures/SimilarArgumentsDummy.php`.
fn add_test_file_classes(registry: &mut ClassRegistry) {
    let simple = |class: String| {
        let owned = class.clone();
        ClassMetadata::class(&class)
            .with_constructor(move |_| Ok(ServiceObject::new(owned.as_str()).into_value()))
    };
    registry.add_class(simple(tests_class("A")));
    let b = tests_class("B");
    registry.add_class(
        ClassMetadata::class(&b)
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![ParameterMetadata::new("a", Some(&tests_class("A")))]),
            )
            .with_constructor(move |_| Ok(ServiceObject::new(b.as_str()).into_value())),
    );
    let x = tests_class("X");
    registry.add_class(ClassMetadata::interface(&x));
    registry.add_class(simple(tests_class("C")).with_interfaces(&[&x]));
    registry.add_class(simple(tests_class("D")).with_interfaces(&[&x]));
    let case_sensitive = fixtures_class("CaseSensitiveClass");
    registry.add_class(
        ClassMetadata::class(&case_sensitive)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("identifier", None).with_default(Value::Null),
            ]))
            .with_constructor(move |args| {
                Ok(ServiceObject::new(case_sensitive.as_str())
                    .with_property(
                        "identifier",
                        args.values().next().cloned().unwrap_or_default(),
                    )
                    .into_value())
            }),
    );
    let dummy = fixtures_class("SimilarArgumentsDummy");
    let case_sensitive = fixtures_class("CaseSensitiveClass");
    registry.add_class(
        ClassMetadata::class(&dummy)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("class1", Some(&case_sensitive)),
                ParameterMetadata::new("token", None),
                ParameterMetadata::new("class2", Some(&case_sensitive)),
            ]))
            .with_constructor(move |args| {
                let mut values = args.values().cloned();
                let class1 = values.next().unwrap_or_default();
                let _token = values.next();
                let class2 = values.next().unwrap_or_default();
                Ok(ServiceObject::new(dummy.as_str())
                    .with_property("class1", class1)
                    .with_property("class2", class2)
                    .into_value())
            }),
    );
}

fn parameter_names(container: &ContainerBuilder) -> Value {
    Value::Array(container.get_parameter_bag().all().clone())
}

#[test]
fn testMerge() {
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["bar" => "foo"]).unwrap(),
    );
    container.set_resource_tracking(false);
    let config = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["foo" => "bar"]).unwrap(),
    );
    container.merge(&config).unwrap();
    assert!(
        phpunit_equals(
            &Value::Array(
                php2rs_compatibility_tools::value::php_array!["bar" => "foo", "foo" => "bar"]
            ),
            &parameter_names(&container)
        ),
        "->merge() merges current parameters with the loaded ones"
    );

    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["bar" => "foo"]).unwrap(),
    );
    container.set_resource_tracking(false);
    let config = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["foo" => "%bar%"])
            .unwrap(),
    );
    container.merge(&config).unwrap();
    support::compile(&mut container, false).unwrap();
    assert!(
        phpunit_equals(
            &Value::Array(
                php2rs_compatibility_tools::value::php_array!["bar" => "foo", "foo" => "foo"]
            ),
            &parameter_names(&container)
        ),
        "->merge() evaluates the values of the parameters towards already defined ones"
    );

    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(&php2rs_compatibility_tools::value::php_array!["bar" => "foo"]).unwrap(),
    );
    container.set_resource_tracking(false);
    let config = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(
            &php2rs_compatibility_tools::value::php_array!["foo" => "%bar%", "baz" => "%foo%"],
        )
        .unwrap(),
    );
    container.merge(&config).unwrap();
    support::compile(&mut container, false).unwrap();
    assert!(
        phpunit_equals(
            &Value::Array(
                php2rs_compatibility_tools::value::php_array!["bar" => "foo", "foo" => "foo", "baz" => "foo"]
            ),
            &parameter_names(&container)
        ),
        "->merge() evaluates the values of the parameters towards already defined ones"
    );

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register("foo", Some("Bar\\FooClass")).unwrap();
    container.register("bar", Some("BarClass")).unwrap();
    let mut config = ContainerBuilder::new();
    config
        .set_definition("baz", Definition::with_class("BazClass"))
        .unwrap();
    config.set_alias("alias_for_foo", "foo").unwrap();
    container.merge(&config).unwrap();
    assert_eq!(
        vec!["service_container", "foo", "bar", "baz"],
        keys(container.get_definitions()),
        "->merge() merges definitions already defined ones"
    );

    let aliases = container.get_aliases();
    assert!(aliases.contains_key("alias_for_foo"));
    assert_eq!("foo", aliases.get("alias_for_foo").unwrap().to_string());

    let mut container = ContainerBuilder::new();
    container.set_resource_tracking(false);
    container.register("foo", Some("Bar\\FooClass")).unwrap();
    config
        .set_definition("foo", Definition::with_class("BazClass"))
        .unwrap();
    container.merge(&config).unwrap();
    assert_eq!(
        Some("BazClass".to_string()),
        container.get_definition("foo").unwrap().class(),
        "->merge() overrides already defined services"
    );

    let mut container = ContainerBuilder::new();
    let bag = ParameterBag::env_placeholder(&PhpArray::new()).unwrap();
    bag.get("env(Foo)").unwrap();
    let bar = bag.get("env(Bar)").unwrap();
    let mut config = ContainerBuilder::with_parameter_bag(bag);
    assert!(
        Value::Array(PhpArray::list([s("%env(Bar)%")])).identical(
            &config
                .resolve_env_placeholders(
                    Value::Array(PhpArray::list([bar])),
                    &EnvFormat::Placeholder,
                    None
                )
                .unwrap()
        )
    );
    container.merge(&config).unwrap();
    // assertEquals() on keyed arrays: the order of the keys is not compared.
    let counters: HashMap<String, i64> = container
        .get_env_counters()
        .iter()
        .map(|(k, v)| (k.to_string(), *v))
        .collect();
    assert_eq!(
        HashMap::from([("Foo".to_string(), 0), ("Bar".to_string(), 1)]),
        counters
    );

    let mut container = ContainerBuilder::new();
    let mut config = ContainerBuilder::new();
    let child_def_a = container.register_for_autoconfiguration("AInterface");
    let child_def_b = config.register_for_autoconfiguration("BInterface");
    container.merge(&config).unwrap();
    let instanceof = container.get_autoconfigured_instanceof();
    assert_eq!(vec!["AInterface", "BInterface"], keys(instanceof));
    assert!(instanceof.get("AInterface").unwrap().ptr_eq(&child_def_a));
    assert!(instanceof.get("BInterface").unwrap().ptr_eq(&child_def_b));
}

#[test]
fn testCaseSensitivity() {
    let (mut container, _) = creating_builder();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container
        .register("Foo", Some("stdClass"))
        .unwrap()
        .set_property("foo", Reference::new("foo"));
    container
        .register("fOO", Some("stdClass"))
        .unwrap()
        .set_property("Foo", Reference::new("Foo"))
        .set_public(true);

    assert_eq!(
        vec!["service_container", "foo", "Foo", "fOO"],
        container.get_service_ids()
    );

    support::compile(&mut container, false).unwrap();

    let foo = get(&mut container, "foo");
    let mixed_case = get(&mut container, "fOO");
    assert!(
        !foo.identical(&mixed_case),
        "->get() returns the service for the given id, case-sensitively"
    );
    assert!(
        property(&property(&mixed_case, "Foo"), "foo").identical(&foo),
        "->get() returns the service for the given id, case-sensitively"
    );
}

#[test]
fn testParameterWithMixedCase() {
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::new(
            &php2rs_compatibility_tools::value::php_array!["foo" => "bar", "FOO" => "BAR"],
        )
        .unwrap(),
    );
    container.set_class_registry(create_fixtures(&Arc::new(Statics::default())));
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_property("foo", "%FOO%");

    support::compile(&mut container, false).unwrap();

    assert!(s("BAR").identical(&property(&get(&mut container, "foo"), "foo")));
}

#[test]
fn testArgumentsHaveHigherPriorityThanBindings() {
    let (mut container, _) = creating_builder();
    let case_sensitive = fixtures_class("CaseSensitiveClass");
    container
        .register("class.via.bindings", Some(&case_sensitive))
        .unwrap()
        .set_arguments(PhpArray::list([s("via-bindings")]));
    container
        .register("class.via.argument", Some(&case_sensitive))
        .unwrap()
        .set_arguments(PhpArray::list([s("via-argument")]));
    let mut bindings = PhpArray::new();
    bindings.insert(
        case_sensitive.as_str(),
        Reference::new("class.via.bindings").into(),
    );
    bindings.insert("$token", s("1234"));
    let mut arguments = PhpArray::new();
    arguments.insert("$class1", Reference::new("class.via.argument").into());
    container
        .register("foo", Some(&fixtures_class("SimilarArgumentsDummy")))
        .unwrap()
        .set_public(true)
        .set_bindings(&bindings)
        .set_arguments(arguments);

    assert_eq!(
        vec![
            "service_container",
            "class.via.bindings",
            "class.via.argument",
            "foo"
        ],
        container.get_service_ids()
    );

    support::compile(&mut container, false).unwrap();

    let foo = get(&mut container, "foo");
    assert!(s("via-argument").identical(&property(&property(&foo, "class1"), "identifier")));
    assert!(s("via-bindings").identical(&property(&property(&foo, "class2"), "identifier")));
}

fn deprecation_messages<T>(f: impl FnOnce() -> T) -> (T, Vec<String>) {
    let (result, deprecations) = collect(f);
    let messages = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    (result, messages)
}

#[test]
fn testDirectlyAccessingDeprecatedPublicService() {
    let (mut container, _) = creating_builder();
    container
        .register(&tests_class("A"), None)
        .unwrap()
        .set_public(true)
        .add_tag(
            "container.private",
            php2rs_compatibility_tools::value::php_array!["package" => "foo/bar", "version" => "3.8"],
        );

    support::compile(&mut container, false).unwrap();

    let (result, messages) =
        deprecation_messages(|| container.get(&tests_class("A"), InvalidBehavior::Exception));
    result.unwrap();
    assert!(messages.contains(
        &"Since foo/bar 3.8: Accessing the \"Symfony\\Component\\DependencyInjection\\Tests\\A\" service directly from the container is deprecated, use dependency injection instead.".to_string()
    ));
}

#[test]
fn testReferencingDeprecatedPublicService() {
    let (mut container, _) = creating_builder();
    container
        .register(&tests_class("A"), None)
        .unwrap()
        .set_public(true)
        .add_tag(
            "container.private",
            php2rs_compatibility_tools::value::php_array!["package" => "foo/bar", "version" => "3.8"],
        );
    container
        .register(&tests_class("B"), None)
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new(tests_class("A")));

    support::compile(&mut container, false).unwrap();

    // No deprecation should be triggered.
    let (result, messages) =
        deprecation_messages(|| container.get(&tests_class("B"), InvalidBehavior::Exception));
    result.unwrap();
    assert_eq!(Vec::<String>::new(), messages);
}

#[test]
fn testNamedArgumentAfterCompile() {
    let (mut container, _) = creating_builder();
    let mut arguments = PhpArray::new();
    arguments.insert("$second", Value::Int(2));
    container
        .register(&tests_class("E"), None)
        .unwrap()
        .set_public(true)
        .set_arguments(arguments);

    support::compile(&mut container, false).unwrap();

    let e = get(&mut container, &tests_class("E"));

    assert!(s("").identical(&property(&e, "first")));
    assert!(Value::Int(2).identical(&property(&e, "second")));
}

#[test]
fn testAutoAliasing() {
    let (mut container, _) = creating_builder();
    container.register(&tests_class("C"), None).unwrap();
    container.register(&tests_class("D"), None).unwrap();

    container
        .set_parameter("foo", tests_class("D").as_str())
        .unwrap();

    let definition = Definition::with_class(&tests_class("X"));
    definition.set_public(true);
    definition.add_tag(
        "auto_alias",
        php2rs_compatibility_tools::value::php_array!["format" => "%foo%"],
    );
    container
        .set_definition(&tests_class("X"), definition)
        .unwrap();

    support::compile(&mut container, false).unwrap();

    assert!(instance_of(
        &get(&mut container, &tests_class("X")),
        &tests_class("D")
    ));
}

fn shared_get(container: &std::sync::Mutex<ContainerBuilder>, id: &str) -> Value {
    php2rs_rustfony_dependency_injection::ContainerInterface::get(
        container,
        id,
        InvalidBehavior::Exception,
    )
    .unwrap()
    .unwrap()
}

fn locator_get(locator: &Value, id: &str) -> Result<Value> {
    locator
        .as_object()
        .and_then(|o| o.downcast_ref::<ServiceLocator>())
        .unwrap()
        .get(id)
}

fn call_closure(closure: &Value) -> Value {
    Closure::from_value(closure).unwrap().invoke(&[]).unwrap()
}

/// `iterator_to_array($iterator)`.
fn iterator_to_array(iterator: &Value) -> PhpArray {
    let generator = iterator
        .as_object()
        .and_then(|o| o.downcast_ref::<RewindableGenerator>())
        .unwrap();
    let mut array = PhpArray::new();
    for pair in generator.get_iterator() {
        let (key, value) = pair.unwrap();
        array.insert(Key::from_value(&key).unwrap(), value);
    }
    array
}

/// `Fixtures/containers/container_uninitialized_ref.php`.
fn container_uninitialized_ref() -> ContainerBuilder {
    let uninitialized = |id: &str| -> Value {
        Reference::with_behavior(id, InvalidBehavior::IgnoreUninitialized).into()
    };
    let mut container = ContainerBuilder::new();
    container
        .register("foo1", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container.register("foo2", Some("stdClass")).unwrap();
    container.register("foo3", Some("stdClass")).unwrap();
    container
        .register("baz", Some("stdClass"))
        .unwrap()
        .set_property("foo3", Reference::new("foo3"))
        .set_public(true);
    let mut iter = PhpArray::new();
    iter.insert("foo1", uninitialized("foo1"));
    iter.insert("foo2", uninitialized("foo2"));
    iter.insert("foo3", uninitialized("foo3"));
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_property("foo1", uninitialized("foo1"))
        .set_property("foo2", uninitialized("foo2"))
        .set_property("foo3", uninitialized("foo3"))
        .set_property(
            "closures",
            PhpArray::list(
                ["foo1", "foo2", "foo3"]
                    .map(|id| ServiceClosureArgument::new(uninitialized(id)).to_value()),
            ),
        )
        .set_property("iter", IteratorArgument::new(iter).to_value())
        .set_public(true);
    container
}

#[test]
fn testUninitializedReference() {
    let mut container = container_uninitialized_ref();
    support::compile(&mut container, false).unwrap();
    let container = shared_builder(container);

    let bar = shared_get(&container, "bar");

    assert_eq!(Value::Null, property(&bar, "foo1"));
    assert_eq!(Value::Null, property(&bar, "foo2"));
    assert_eq!(Value::Null, property(&bar, "foo3"));
    let closures = property(&bar, "closures");
    let closure = |i: i64| {
        closures
            .as_array()
            .unwrap()
            .get(&Key::Int(i))
            .cloned()
            .unwrap()
    };
    assert_eq!(Value::Null, call_closure(&closure(0)));
    assert_eq!(Value::Null, call_closure(&closure(1)));
    assert_eq!(Value::Null, call_closure(&closure(2)));
    assert_eq!(PhpArray::new(), iterator_to_array(&property(&bar, "iter")));

    let mut container = container_uninitialized_ref();
    support::compile(&mut container, false).unwrap();
    let container = shared_builder(container);

    shared_get(&container, "foo1");
    shared_get(&container, "baz");

    let bar = shared_get(&container, "bar");

    assert!(phpunit_equals(&std_class(), &property(&bar, "foo1")));
    assert_eq!(Value::Null, property(&bar, "foo2"));
    assert!(phpunit_equals(&std_class(), &property(&bar, "foo3")));
    let closures = property(&bar, "closures");
    let closure = |i: i64| {
        closures
            .as_array()
            .unwrap()
            .get(&Key::Int(i))
            .cloned()
            .unwrap()
    };
    assert!(phpunit_equals(&std_class(), &call_closure(&closure(0))));
    assert_eq!(Value::Null, call_closure(&closure(1)));
    assert!(phpunit_equals(&std_class(), &call_closure(&closure(2))));
    let mut expected = PhpArray::new();
    expected.insert("foo1", std_class());
    expected.insert("foo3", std_class());
    assert!(phpunit_equals(
        &Value::Array(expected),
        &Value::Array(iterator_to_array(&property(&bar, "iter")))
    ));
}

#[test]
fn testUninitializedSyntheticReference() {
    let mut container = ContainerBuilder::new();
    container
        .register("foo", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_synthetic(true);
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_shared(false)
        .set_property(
            "foo",
            Reference::with_behavior("foo", InvalidBehavior::IgnoreUninitialized),
        );

    support::compile(&mut container, false).unwrap();

    let mut expected = PhpArray::new();
    expected.insert("foo", Value::Null);
    assert!(phpunit_equals(
        &StdClass::object(expected),
        &get(&mut container, "bar")
    ));

    let foo = StdClass::object(PhpArray::list([Value::Int(123)]));
    container.set("foo", Some(foo.clone())).unwrap();
    let mut expected = PhpArray::new();
    expected.insert("foo", foo);
    assert!(phpunit_equals(
        &StdClass::object(expected),
        &get(&mut container, "bar")
    ));
}

/// `Fixtures/containers/container_service_locator_argument.php`.
fn container_service_locator_argument() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    php2rs_rustfony_dependency_injection::service_locator::register_classes(&mut registry);
    let mut container = ContainerBuilder::new();
    container.set_class_registry(Arc::new(registry));
    container
        .register("foo1", Some("stdClass"))
        .unwrap()
        .set_public(true);
    container.register("foo2", Some("stdClass")).unwrap();
    container
        .register("foo3", Some("stdClass"))
        .unwrap()
        .set_shared(false);
    container
        .register("foo4", Some("stdClass"))
        .unwrap()
        .add_error(DefinitionError::Text("BOOM".to_string()));
    container
        .register("foo5", Some("stdClass"))
        .unwrap()
        .set_public(true)
        .set_synthetic(true);
    let mut locator = PhpArray::new();
    locator.insert("foo1", Reference::new("foo1").into());
    locator.insert("foo2", Reference::new("foo2").into());
    locator.insert("foo3", Reference::new("foo3").into());
    locator.insert(
        "foo4",
        Reference::with_behavior("foo4", InvalidBehavior::RuntimeException).into(),
    );
    locator.insert(
        "foo5",
        Reference::with_behavior("foo5", InvalidBehavior::IgnoreUninitialized).into(),
    );
    container
        .register("bar", Some("stdClass"))
        .unwrap()
        .set_property("locator", ServiceLocatorArgument::new(locator).to_value())
        .set_public(true);
    container
}

#[test]
fn testServiceLocatorArgument() {
    let mut container = container_service_locator_argument();
    support::compile(&mut container, false).unwrap();
    let container = shared_builder(container);

    let locator = property(&shared_get(&container, "bar"), "locator");

    assert!(instance_of(
        &locator,
        "Symfony\\Component\\DependencyInjection\\ServiceLocator"
    ));
    assert!(shared_get(&container, "foo1").identical(&locator_get(&locator, "foo1").unwrap()));
    assert!(phpunit_equals(
        &std_class(),
        &locator_get(&locator, "foo2").unwrap()
    ));
    assert!(
        locator_get(&locator, "foo2")
            .unwrap()
            .identical(&locator_get(&locator, "foo2").unwrap())
    );
    assert!(phpunit_equals(
        &std_class(),
        &locator_get(&locator, "foo3").unwrap()
    ));
    assert!(
        !locator_get(&locator, "foo3")
            .unwrap()
            .identical(&locator_get(&locator, "foo3").unwrap())
    );

    let e = locator_get(&locator, "foo4").unwrap_err();
    assert!(
        e.instance_of("RuntimeException"),
        "RuntimeException expected."
    );
    assert_eq!("BOOM", e.message());

    assert_eq!(Value::Null, locator_get(&locator, "foo5").unwrap());

    let foo5 = std_class();
    php2rs_rustfony_dependency_injection::ContainerInterface::set(
        &*container,
        "foo5",
        Some(foo5.clone()),
    )
    .unwrap();
    assert!(foo5.identical(&locator_get(&locator, "foo5").unwrap()));
}

const COMPILER_FOO: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Foo";

/// `#[Required]` on a method.
fn required(mut method: MethodMetadata) -> MethodMetadata {
    method.attributes.push(AttributeMetadata {
        class: "Symfony\\Contracts\\Service\\Attribute\\Required".to_owned(),
        arguments: PhpArray::new(),
    });
    method
}

/// `Tests\Compiler\Foo`, `Tests\Compiler\Wither` (`autowiring_classes.php`:
/// `setFoo()`, and `withFoo1()` returning `withFoo2()`, a clone with
/// `$foo`) and `Fixtures\WitherStaticReturnType` (`withFoo()`, a clone,
/// and `setFoo()`, `@return $this`), with the classes of the test file.
fn wither_classes() -> Arc<ClassRegistry> {
    fn wither(class: &'static str, foo: Value) -> Value {
        let with_foo = move |_: &ServiceObject, arguments: &[Value]| {
            Ok(wither(
                class,
                arguments.first().cloned().unwrap_or_default(),
            ))
        };
        let object = ServiceObject::new(class).with_property("foo", foo);
        if class.ends_with("StaticReturnType") {
            object
                .method("withFoo", with_foo)
                .method("setFoo", |this, arguments| {
                    this.set_property("foo", arguments.first().cloned().unwrap_or_default());
                    Ok(Value::Null)
                })
                .into_value()
        } else {
            object
                .method("setFoo", |_, _| Ok(Value::Null))
                .method("withFoo1", with_foo)
                .method("withFoo2", with_foo)
                .into_value()
        }
    }
    const WITHER: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Wither";
    const WITHER_STATIC: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\WitherStaticReturnType";
    let foo_parameter = || vec![ParameterMetadata::new("foo", Some(COMPILER_FOO))];
    let mut registry = ClassRegistry::new();
    add_test_file_classes(&mut registry);
    let mut set_foo_this = required(
        MethodMetadata::public("setFoo")
            .with_parameters(foo_parameter())
            .with_return_type("static"),
    );
    set_foo_this.doc_comment = Some("/**\n     * @return $this\n     */".to_owned());
    registry
        .add_class(
            ClassMetadata::class(COMPILER_FOO)
                .with_constructor(|_| Ok(ServiceObject::new(COMPILER_FOO).into_value())),
        )
        .add_class(
            ClassMetadata::class(WITHER)
                .with_method(required(
                    MethodMetadata::public("setFoo").with_parameters(foo_parameter()),
                ))
                .with_method(required(
                    MethodMetadata::public("withFoo1")
                        .with_parameters(foo_parameter())
                        .with_return_type("static"),
                ))
                .with_method(required(
                    MethodMetadata::public("withFoo2")
                        .with_parameters(foo_parameter())
                        .with_return_type("static"),
                ))
                .with_constructor(|_| Ok(wither(WITHER, Value::Null))),
        )
        .add_class(
            ClassMetadata::class(WITHER_STATIC)
                .with_method(required(
                    MethodMetadata::public("withFoo")
                        .with_parameters(foo_parameter())
                        .with_return_type("static"),
                ))
                .with_method(set_foo_this)
                .with_constructor(|_| Ok(wither(WITHER_STATIC, Value::Null))),
        );
    Arc::new(registry)
}

#[test]
fn testAutowiring() {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(wither_classes());

    container
        .register(&tests_class("A"), None)
        .unwrap()
        .set_public(true);
    let b_definition = container.register("b", Some(&tests_class("B"))).unwrap();
    b_definition.set_autowired(true);
    b_definition.set_public(true);

    container.compile(false).unwrap();

    let argument = container.get_definition("b").unwrap().argument(0).unwrap();
    assert_eq!(
        tests_class("A"),
        Reference::from_value(&argument).unwrap().id()
    );
}

/// `testWither()` and `testWitherWithStaticReturnType()`.
fn assert_wither(class: &str) {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(wither_classes());
    container.register(COMPILER_FOO, None).unwrap();

    container
        .register("wither", Some(class))
        .unwrap()
        .set_public(true)
        .set_autowired(true);

    container.compile(false).unwrap();

    let wither = get(&mut container, "wither");
    assert!(instance_of(&property(&wither, "foo"), COMPILER_FOO));
}

#[test]
fn testWither() {
    assert_wither("Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Wither");
}

#[test]
fn testLazyWither() {
    use php2rs_rustfony_dependency_injection::service_object::{
        call_method, initialize_lazy_object, is_uninitialized_lazy_object,
    };
    const WITHER: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Wither";
    let mut container = ContainerBuilder::new();
    container.set_class_registry(wither_classes());
    container.register(COMPILER_FOO, None).unwrap();

    container
        .register("wither", Some(WITHER))
        .unwrap()
        .set_lazy(true)
        .set_public(true)
        .set_autowired(true);

    container.compile(false).unwrap();
    let container = shared_builder(container);

    let wither = get(&mut container.lock().unwrap(), "wither");
    assert!(is_uninitialized_lazy_object(&wither));
    // `$wither->foo` initializes the lazy object.
    let foo = property(&initialize_lazy_object(&wither).unwrap(), "foo");
    assert!(instance_of(&foo, COMPILER_FOO));
    assert!(instance_of(
        &call_method(&wither, "withFoo1", &[foo]).unwrap(),
        WITHER
    ));
}

#[test]
fn testWitherWithStaticReturnType() {
    assert_wither(
        "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\WitherStaticReturnType",
    );
}

/// `$_ENV`, which a test can change.
#[derive(Clone, Default)]
struct MutableEnv(Arc<std::sync::Mutex<HashMap<String, String>>>);

impl MutableEnv {
    fn set(&self, name: &str, value: &str) {
        self.0
            .lock()
            .unwrap()
            .insert(name.to_owned(), value.to_owned());
    }
}

impl EnvVarResolver for MutableEnv {
    fn get_env(
        &self,
        prefix: &str,
        name: &str,
        parameters: &ParameterBag,
        get_env: &mut dyn FnMut(&str) -> Result<Value>,
    ) -> Result<Value> {
        // `default::NAME`: null for a missing variable
        if prefix == "default"
            && let Some(name) = name.strip_prefix(':')
        {
            return match get_env(name) {
                Err(e) if e.is(&ErrorKind::EnvNotFound) => Ok(Value::Null),
                other => other,
            };
        }
        assert_eq!("", prefix, "the fixture reads plain names only");
        if let Some(value) = self.0.lock().unwrap().get(name) {
            return Ok(Value::from(value.as_str()));
        }
        let default = format!("env({name})");
        if !parameters.has(&default) {
            return Err(Error::env_not_found(format!(
                "Environment variable not found: \"{name}\"."
            )));
        }
        parameters.get(&default)
    }
}

/// A class whose constructor sets the promoted public properties
/// `parameters` (name, type, `#[Autowire]` arguments, default).
fn env_consumer(
    class: &str,
    parameters: &[(&'static str, &str, PhpArray, Option<Value>)],
) -> ClassMetadata {
    let mut constructor = MethodMetadata::public("__construct");
    let mut names: Vec<(&'static str, Option<Value>)> = Vec::new();
    let mut list = Vec::new();
    for (name, type_, autowire, default) in parameters {
        let mut parameter = ParameterMetadata::new(name, Some(type_));
        if let Some(default) = default {
            parameter = parameter.with_default(default.clone());
        }
        parameter.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
            arguments: autowire.clone(),
        });
        list.push(parameter);
        names.push((name, default.clone()));
    }
    constructor = constructor.with_parameters(list);
    let name = class.to_owned();
    ClassMetadata::class(class)
        .with_method(constructor)
        .with_constructor(move |arguments| {
            let mut object = ServiceObject::new(name.as_str());
            for (i, (property, default)) in (0_i64..).zip(&names) {
                let value = arguments
                    .get(&Key::Int(i))
                    .cloned()
                    .or_else(|| default.clone())
                    .unwrap_or_default();
                object = object.with_property(property, value);
            }
            Ok(object.into_value())
        })
}

/// `(string) $value` of an `EnvClosure`.
fn env_closure_string(value: &Value) -> String {
    let closure = php2rs_rustfony_dependency_injection::object::downcast::<
        php2rs_rustfony_dependency_injection::argument::EnvClosure,
    >(value)
    .unwrap();
    closure.to_string().unwrap().to_string_lossy().into_owned()
}

fn is_env_closure(value: &Value) -> bool {
    instance_of(
        value,
        php2rs_rustfony_dependency_injection::argument::EnvClosure::CLASS,
    )
}

#[test]
fn testEnvClosureAutowire() {
    const CONSUMER: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\EnvClosureAutowireConsumer";
    let mut registry = ClassRegistry::new();
    registry.add_class(env_consumer(
        CONSUMER,
        &[
            (
                "getFoo",
                "Closure",
                php2rs_compatibility_tools::value::php_array!["env" => "FOO"],
                None,
            ),
            (
                "getFooStringable",
                "Stringable",
                php2rs_compatibility_tools::value::php_array!["env" => "FOO"],
                None,
            ),
            (
                "getMissingWithDefault",
                "string|Stringable",
                php2rs_compatibility_tools::value::php_array!["env" => "MISSING"],
                Some(Value::from("fallback")),
            ),
            (
                "getMissingWithNullDefault",
                "?Stringable",
                php2rs_compatibility_tools::value::php_array!["env" => "MISSING"],
                Some(Value::Null),
            ),
            (
                "getDsn",
                "?Stringable",
                php2rs_compatibility_tools::value::php_array!["redis://%env(HOST)%:%env(PORT)%"],
                Some(Value::Null),
            ),
            (
                "getDsnFromParam",
                "?Stringable",
                php2rs_compatibility_tools::value::php_array!["%dsn_template%"],
                Some(Value::Null),
            ),
        ],
    ));
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&PhpArray::new()).unwrap(),
    );
    container.set_class_registry(Arc::new(registry));
    container.set_env_var_resolver(Arc::new(MutableEnv::default()));
    container.set_parameter("env(FOO)", "foo").unwrap();
    container.set_parameter("env(HOST)", "example.com").unwrap();
    container.set_parameter("env(PORT)", "6379").unwrap();
    container
        .set_parameter("dsn_template", "redis://%env(HOST)%:%env(PORT)%")
        .unwrap();

    container
        .register("consumer", Some(CONSUMER))
        .unwrap()
        .set_public(true)
        .set_autowired(true);
    let container = shared_builder(container);
    container.lock().unwrap().compile(false).unwrap();

    let consumer = container
        .lock()
        .unwrap()
        .get("consumer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let property = |name: &str| {
        php2rs_rustfony_dependency_injection::object::downcast::<ServiceObject>(&consumer)
            .unwrap()
            .property(name)
            .unwrap_or_default()
    };

    let get_foo = property("getFoo");
    assert!(instance_of(&get_foo, Closure::CLASS));
    assert!(Value::from("foo").identical(&call_closure(&get_foo)));

    assert!(is_env_closure(&property("getFooStringable")));
    assert_eq!("foo", env_closure_string(&property("getFooStringable")));

    assert!(is_env_closure(&property("getMissingWithDefault")));
    assert_eq!(
        "fallback",
        env_closure_string(&property("getMissingWithDefault"))
    );

    assert!(is_env_closure(&property("getMissingWithNullDefault")));
    assert_eq!(
        "",
        env_closure_string(&property("getMissingWithNullDefault"))
    );

    assert!(is_env_closure(&property("getDsn")));
    assert_eq!(
        "redis://example.com:6379",
        env_closure_string(&property("getDsn"))
    );

    assert!(is_env_closure(&property("getDsnFromParam")));
    assert_eq!(
        "redis://example.com:6379",
        env_closure_string(&property("getDsnFromParam"))
    );
}

#[test]
fn testEnvClosureAutowireRefreshesAcrossEnvCacheReset() {
    const CONSUMER: &str = "Symfony\\Component\\DependencyInjection\\Tests\\EnvRefreshConsumer";
    let mut registry = ClassRegistry::new();
    registry.add_class(env_consumer(
        CONSUMER,
        &[
            (
                "host",
                "Closure",
                php2rs_compatibility_tools::value::php_array!["env" => "SYMFONY_TEST_HOST"],
                None,
            ),
            (
                "dsn",
                "?Stringable",
                php2rs_compatibility_tools::value::php_array![
                    "redis://%env(SYMFONY_TEST_HOST)%:%env(SYMFONY_TEST_PORT)%"
                ],
                Some(Value::Null),
            ),
            (
                "dsnFromParam",
                "?Stringable",
                php2rs_compatibility_tools::value::php_array!["%dsn_template%"],
                Some(Value::Null),
            ),
        ],
    ));
    // $_ENV
    let env = MutableEnv::default();
    env.set("SYMFONY_TEST_HOST", "host-1");
    env.set("SYMFONY_TEST_PORT", "6379");

    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&PhpArray::new()).unwrap(),
    );
    container.set_class_registry(Arc::new(registry));
    container.set_env_var_resolver(Arc::new(env.clone()));
    container
        .set_parameter(
            "dsn_template",
            "redis://%env(SYMFONY_TEST_HOST)%:%env(SYMFONY_TEST_PORT)%",
        )
        .unwrap();
    container
        .register("consumer", Some(CONSUMER))
        .unwrap()
        .set_public(true)
        .set_autowired(true);
    let container = shared_builder(container);
    container.lock().unwrap().compile(true).unwrap();

    let consumer = container
        .lock()
        .unwrap()
        .get("consumer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let property = |name: &str| {
        php2rs_rustfony_dependency_injection::object::downcast::<ServiceObject>(&consumer)
            .unwrap()
            .property(name)
            .unwrap_or_default()
    };

    assert!(Value::from("host-1").identical(&call_closure(&property("host"))));
    assert_eq!("redis://host-1:6379", env_closure_string(&property("dsn")));
    assert_eq!(
        "redis://host-1:6379",
        env_closure_string(&property("dsnFromParam"))
    );

    env.set("SYMFONY_TEST_HOST", "host-2");
    container.lock().unwrap().reset_env_cache();

    assert!(Value::from("host-2").identical(&call_closure(&property("host"))));
    assert_eq!("redis://host-2:6379", env_closure_string(&property("dsn")));
    assert_eq!(
        "redis://host-2:6379",
        env_closure_string(&property("dsnFromParam"))
    );
}

#[test]
fn testEnvClosureUnescapesPercentSigns() {
    const CONSUMER: &str =
        "Symfony\\Component\\DependencyInjection\\Tests\\EnvClosurePercentSignConsumer";
    let mut registry = ClassRegistry::new();
    registry.add_class(env_consumer(
        CONSUMER,
        &[
            (
                "getFoo",
                "Closure",
                php2rs_compatibility_tools::value::php_array!["env" => "FOO"],
                None,
            ),
            (
                "getTemplate",
                "Stringable",
                php2rs_compatibility_tools::value::php_array!["100%%-%env(FOO)%"],
                None,
            ),
        ],
    ));
    let mut container = ContainerBuilder::with_parameter_bag(
        ParameterBag::env_placeholder(&PhpArray::new()).unwrap(),
    );
    container.set_class_registry(Arc::new(registry));
    container.set_env_var_resolver(Arc::new(MutableEnv::default()));
    container.set_parameter("env(FOO)", "p%%ss").unwrap();
    container
        .register("consumer", Some(CONSUMER))
        .unwrap()
        .set_public(true)
        .set_autowired(true);
    let container = shared_builder(container);
    container.lock().unwrap().compile(false).unwrap();

    let consumer = container
        .lock()
        .unwrap()
        .get("consumer", InvalidBehavior::Exception)
        .unwrap()
        .unwrap();
    let property = |name: &str| {
        php2rs_rustfony_dependency_injection::object::downcast::<ServiceObject>(&consumer)
            .unwrap()
            .property(name)
            .unwrap_or_default()
    };

    assert!(Value::from("p%ss").identical(&call_closure(&property("getFoo"))));
    assert_eq!("100%-p%ss", env_closure_string(&property("getTemplate")));
}
