//! Tests/Loader/YamlFileLoaderTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's; a data provider's rows
//! run in a loop. Fixture classes are class metadata
//! (`loader_support::registry()` plus the few this file adds);
//! `ProjectExtension` is a Rust extension. `FooUnitEnum` is an enum of
//! the loader's YAML environment. `loadFile()` and `parseDefinition()`,
//! which the upstream tests call through reflection, are public here.
//! Regular expressions are checked by hand. Tests skip, with a note,
//! when `upstream/` is not fetched.
//!
//! testLoadImports's `php/simple.php` is ported as a Rust function,
//! registered on the `PhpFileLoader` under its path. Its
//! `assertMatchesRegularExpression()` patterns are literal text and
//! `.+`, matched by [`matches_pattern`].
//!
//! The tests that get services create the fixture classes through their
//! constructors in [`classes`] (`Bar`, `Bar\FooClass`) and `stdClass`.
//!
//! testPrototype keeps its id and resource assertions but not the two
//! `reflection.*` ones: the port has no `ReflectionClassResource`.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/YamlFileLoaderTest.php
#![allow(
    non_snake_case,
    clippy::unwrap_used,
    clippy::disallowed_names,
    clippy::too_many_lines
)]

use std::path::Path;
use std::sync::Arc;

use loader_support::{assert_error, di, f, message};
use opis_json_schema::Validator;
use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Value, json, php_array,
};
use php2rs_rustfony_dependency_injection::argument::{
    BoundArgument, EnvClosureArgument, IteratorArgument, LazyProxyArgument, ServiceClosureArgument,
    ServiceLocatorArgument, TaggedClassMapArgument,
};
use php2rs_rustfony_dependency_injection::attribute::property;
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use php2rs_rustfony_dependency_injection::compiler::{
    CompilerPassInterface, DecoratorServicePass, ResolveBindingsPass, TagDecoratorPass,
};
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::loader::configurator::{
    ContainerConfigurator, lazy_proxy,
};
use php2rs_rustfony_dependency_injection::loader::{
    ConfigCallable, IniFileLoader, PhpFile, PhpFileLoader, Returned, SharedContainer,
    YamlFileLoader, shared,
};
use php2rs_rustfony_dependency_injection::service_object::ServiceObject;
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};
use symfony_config::loader::{LoaderInterface, LoaderResolver};
use symfony_config::resource::{FileResource, GlobResource, ResourceInterface};
use symfony_config::{Error as ConfigError, FileLocator};
use symfony_expression_language::Expression;
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface};
use symfony_yaml::{Environment, Flags, TaggedValue};

use crate::loader_support;

const FOO_UNIT_ENUM: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooUnitEnum";

/// The fixture classes of `Tests/Fixtures` the YAML files name.
fn classes() -> Arc<ClassRegistry> {
    let mut r = Arc::unwrap_or_clone(loader_support::registry());
    let param = ParameterMetadata::new;
    let optional = |name: &str, type_: Option<&str>| param(name, type_).with_default(Value::Null);
    r.add_class(ClassMetadata::interface(&f("BarInterface")));
    r.add_class(
        ClassMetadata::class(&f("Bar"))
            .with_interfaces(&[&f("BarInterface")])
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                optional("quz", None),
                optional("nonExistent", Some("?NonExistent")),
                optional("decorated", Some(&format!("?{}", f("BarInterface")))),
                param("foo", Some("array")).with_default(Value::Array(PhpArray::new())),
                param("baz", Some("iterable")).with_default(Value::Array(PhpArray::new())),
            ]))
            .with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_parameters(vec![
                        optional("nonExistent", Some("?NonExistent")),
                        optional("factory", None),
                    ]),
            )
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(f("Bar"))
                    .with_property("quz", arguments.get(&0.into()).cloned().unwrap_or_default())
                    .into_value())
            }),
    );
    // `Fixtures/includes/foo.php`: `__construct($arguments = [])` and
    // `setBar($value = null)`.
    r.add_class(
        ClassMetadata::class("Bar\\FooClass")
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                param("arguments", None).with_default(Value::Array(PhpArray::new())),
            ]))
            .with_method(
                MethodMetadata::public("setBar").with_parameters(vec![optional("value", None)]),
            )
            .with_constructor(|arguments| {
                Ok(ServiceObject::new("Bar\\FooClass")
                    .with_property(
                        "arguments",
                        arguments
                            .get(&0.into())
                            .cloned()
                            .unwrap_or(Value::Array(PhpArray::new())),
                    )
                    .with_property("bar", Value::Null)
                    .method("setBar", |this, arguments| {
                        this.set_property("bar", arguments.first().cloned().unwrap_or_default());
                        Ok(Value::Null)
                    })
                    .into_value())
            }),
    );
    r.add_class(ClassMetadata::class(&f("CaseSensitiveClass")).with_method(
        MethodMetadata::public("__construct").with_parameters(vec![optional("identifier", None)]),
    ));
    r.add_class(
        ClassMetadata::class(&f("NamedArgumentsDummy"))
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                param("c", Some(&f("CaseSensitiveClass"))),
                param("apiKey", None),
                param("hostName", None),
                param("container", Some("Psr\\Container\\ContainerInterface")),
                param("objects", Some("iterable")),
            ]))
            .with_method(
                MethodMetadata::public("setApiKey").with_parameters(vec![param("apiKey", None)]),
            )
            .with_method(
                MethodMetadata::public("setSensitiveClass")
                    .with_parameters(vec![param("c", Some(&f("CaseSensitiveClass")))]),
            )
            .with_method(
                MethodMetadata::public("setAnotherC").with_parameters(vec![param("c", None)]),
            ),
    );
    r.add_class(
        ClassMetadata::class(&f("FooClassWithEnumAttribute")).with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![param("bar", Some(FOO_UNIT_ENUM))]),
        ),
    );
    r.add_class(
        ClassMetadata::class(&f("ConstructNotExists")).with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![param("notExist", Some(&f("NotExist")))]),
        ),
    );
    r.add_class(
        ClassMetadata::class(&f("BarFactory"))
            .with_method(
                MethodMetadata::public("__construct")
                    .with_parameters(vec![param("bars", Some("iterable"))]),
            )
            .with_method(
                MethodMetadata::public("getDefaultBar").with_return_type(&f("BarInterface")),
            ),
    );
    // Fixtures/includes/foo.php
    r.add_class(ClassMetadata::class("Acme\\Foo"));
    r.add_class(ClassMetadata::class("Acme\\WithShortCutArgs"));
    r.add_class(ClassMetadata::class("stdClass"));
    Arc::new(r)
}

fn container() -> SharedContainer {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    shared(container)
}

/// `new YamlFileLoader($container, new FileLocator($path), $env)`.
fn loader(container: &SharedContainer, path: &str, env: Option<&str>) -> Arc<YamlFileLoader> {
    let loader = YamlFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([path.to_string()])),
        env,
        false,
    );
    loader.set_yaml_environment(yaml_environment());
    loader
}

/// The YAML environment of the fixtures: it declares `FooUnitEnum`.
fn yaml_environment() -> Arc<Environment> {
    let mut environment = Environment::new();
    environment.constants.define_enum(
        FOO_UNIT_ENUM,
        vec![
            EnumCase::new(FOO_UNIT_ENUM, "BAR", None),
            EnumCase::new(FOO_UNIT_ENUM, "FOO", None),
        ],
    );
    Arc::new(environment)
}

/// A container and a loader of `Fixtures/yaml`.
fn set_up() -> Option<(SharedContainer, Arc<YamlFileLoader>)> {
    let fixtures = loader_support::fixtures()?;
    let container = container();
    let loader = loader(&container, &format!("{fixtures}/yaml"), None);
    Some((container, loader))
}

fn load(loader: &YamlFileLoader, file: &str) -> std::result::Result<Value, ConfigError> {
    loader.load(&Value::from(file), None)
}

fn compile(container: &SharedContainer) -> Result<()> {
    container.lock().unwrap().compile(false)
}

fn definition(container: &SharedContainer, id: &str) -> Definition {
    container.lock().unwrap().get_definition(id).unwrap()
}

fn parameters(container: &SharedContainer) -> PhpArray {
    container.lock().unwrap().get_parameter_bag().all().clone()
}

#[track_caller]
fn assert_equals(expected: impl Into<Value>, actual: impl Into<Value>, msg: &str) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        phpunit_equals(&expected, &actual),
        "{msg}\nexpected: {expected:?}\n  actual: {actual:?}"
    );
}

fn tags(entries: &[(&str, PhpArray)]) -> PhpArray {
    let mut tags = PhpArray::new();
    for (name, attributes) in entries {
        tags.insert(*name, Value::Array(php_array![attributes.clone()]));
    }
    tags
}

fn reference(id: &str) -> Value {
    Value::from(Reference::new(id))
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|s| (*s).to_string()).collect()
}

/// `/^\.\d+_<class>~[._A-Za-z0-9]{7}$/`.
fn is_anonymous_id(id: &str, class: &str) -> bool {
    let Some(rest) = id.strip_prefix('.') else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let Some(hash) = rest[digits..].strip_prefix(&format!("_{class}~")) else {
        return false;
    };
    digits > 0
        && hash.len() == 7
        && hash
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_')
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
            .unwrap_or_else(|| Value::from("foobar"));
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

#[test]
fn testLoadUnExistFile() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let loader = loader(&container(), &format!("{fixtures}/ini"), None);
    let e = loader.load_file("foo.yml").unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "The file \"");
    assert!(message(&e).ends_with("\" does not exist."));
}

#[test]
fn testLoadInvalidYamlFile() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let path = format!("{fixtures}/ini");
    let loader = loader(&container(), &path, None);
    let e = loader
        .load_file(&format!("{path}/parameters.ini"))
        .unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "The file \"");
    assert!(message(&e).contains("\" does not contain valid YAML"));
}

#[test]
fn testLoadInvalidFile() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    for file in [
        "bad_parameters",
        "bad_imports",
        "bad_import",
        "bad_services",
        "bad_service",
        "bad_calls",
        "bad_format",
        "nonvalid1",
        "nonvalid2",
    ] {
        let e = load(&loader, &format!("{file}.yml")).unwrap_err();
        assert_error(&e, &di("InvalidArgumentException"), "");
    }
}

#[test]
fn testLoadParameters() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services2.yml").unwrap();
    assert_equals(
        php_array![
            "foo" => "bar",
            "mixedcase" => php_array!["MixedCaseKey" => "value"],
            "values" => php_array![true, false, 0, 1000.3, i64::MAX],
            "bar" => "foo",
            "escape" => "@escapeme",
            "foo_bar" => reference("foo_bar"),
        ],
        parameters(&container),
        "->load() converts YAML keys to lowercase",
    );
}

#[test]
fn testLoadWithEnvironment() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    for (env, value) in [
        ("dev", "value when on dev"),
        ("test", "value when on test"),
        ("prod", "value when on prod"),
        ("other", "default value"),
    ] {
        let loader = loader(&container, &format!("{fixtures}/yaml"), Some(env));
        load(&loader, "services29.yml").unwrap();
        assert_eq!(
            php_array![
                "imported_parameter" => value,
                ".container.known_envs" => php_array!["dev", "test", "prod"],
                "root_parameter" => value,
            ],
            parameters(&container)
        );
    }
}

#[test]
fn testResourceTags() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_resource_tags.yml").unwrap();

    let def = definition(&container, "foo");
    assert!(def.has_tag("container.excluded"));
    assert!(def.has_tag("my.tag"));
    assert!(def.has_tag("another.tag"));
    assert_eq!(php_array![php_array!["foo" => "bar"]], def.tag("my.tag"));
    assert_eq!(php_array![php_array![]], def.tag("another.tag"));
    assert!(!def.is_abstract());
}

#[test]
fn testLoadShortSyntax() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_short_syntax.yml").unwrap();

    assert_eq!(
        php_array![1, 2],
        definition(&container, "foo_bar").arguments()
    );
    assert_eq!(
        php_array!["$a" => "a", "App\\Foo" => "foo"],
        definition(&container, "bar_foo").arguments()
    );
}

#[test]
fn testLoadDeprecatedDefinitionWithoutMessageKey() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "deprecated_definition_without_message.yml").unwrap();

    let id = "service_without_deprecation_message";
    assert!(definition(&container, id).is_deprecated());
    let deprecation = definition(&container, id).deprecation(id).unwrap();
    let message = "The \"service_without_deprecation_message\" service is deprecated. You should stop using it, as it will be removed in the future.";
    assert_eq!(message, deprecation.message);
    assert_eq!("vendor/package", deprecation.package);
    assert_eq!("1.1", deprecation.version);

    let id = "alias_without_deprecation_message";
    let alias = container.lock().unwrap().get_alias(id).unwrap();
    assert!(alias.is_deprecated());
    let deprecation = alias.deprecation(id).unwrap();
    let message = "The \"alias_without_deprecation_message\" service alias is deprecated. You should stop using it, as it will be removed in the future.";
    assert_eq!(message, deprecation.message);
    assert_eq!("vendor/package", deprecation.package);
    assert_eq!("1.1", deprecation.version);
}

#[test]
fn testDeprecatedAliases() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "deprecated_alias_definitions.yml").unwrap();

    let alias = container
        .lock()
        .unwrap()
        .get_alias("alias_for_foobar")
        .unwrap();
    assert!(alias.is_deprecated());
    let message = "The \"alias_for_foobar\" service alias is deprecated.";
    let deprecation = alias.deprecation("alias_for_foobar").unwrap();
    assert_eq!(message, deprecation.message);
    assert_eq!("vendor/package", deprecation.package);
    assert_eq!("1.1", deprecation.version);
}

#[test]
fn testDeprecatedAliasesWithoutPackageAndVersion() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(
        &loader,
        "deprecated_alias_definitions_without_package_and_version.yml",
    )
    .unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Missing attribute \"package\" of the \"deprecated\" option in \"",
    );
    assert!(message(&e).starts_with("Missing attribute"));
    assert!(message(&e).ends_with("\"."));
}

#[test]
fn testFactorySyntaxError() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_factory_syntax.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The value of the \"factory\" option for the \"invalid_factory\" service must be the id of the service without the \"@\" prefix (replace \"@factory:method\" with \"factory:method\"",
    );
}

#[test]
fn testStaticConstructorWithFactory() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "constructor_with_factory.yml").unwrap_err();
    assert_error(
        &e,
        &di("LogicException"),
        "The \"invalid_service\" service cannot declare a factory as well as a constructor.",
    );
}

#[test]
fn testExtensions() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    container
        .lock()
        .unwrap()
        .register_extension(Arc::new(ProjectExtension));
    load(&loader, "services10.yml").unwrap();
    compile(&container).unwrap();
    let services = container.lock().unwrap().get_definitions().clone();
    let parameters = parameters(&container);

    assert!(
        services.contains_key("project.service.bar"),
        "->load() parses extension elements"
    );
    assert!(
        parameters.contains_key(&Key::from("project.parameter.bar")),
        "->load() parses extension elements"
    );

    assert_eq!(
        Some("BAR".to_string()),
        services.get("project.service.foo").unwrap().class(),
        "->load() parses extension elements"
    );
    assert_equals(
        "BAR",
        parameters
            .get(&Key::from("project.parameter.foo"))
            .unwrap()
            .clone(),
        "->load() parses extension elements",
    );

    let e = load(&loader, "services11.yml").unwrap_err();
    assert_error(&e, "InvalidArgumentException", "");
    assert!(
        message(&e).starts_with(
            "There is no extension able to load the configuration for \"foobarfoobar\" (in"
        ),
        "->load() throws an InvalidArgumentException if the tag is not valid"
    );
}

#[test]
fn testPrependExtensionConfig() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    container
        .lock()
        .unwrap()
        .prepend_extension_config("project", php_array!["foo" => "bar"]);
    let loader = YamlFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/yaml")])),
        None,
        true,
    );
    load(&loader, "services10.yml").unwrap();

    let expected = vec![
        Value::from(php_array!["test" => "%project.parameter.foo%"]),
        Value::from(php_array!["foo" => "bar"]),
    ];
    assert_eq!(
        expected,
        container.lock().unwrap().get_extension_config("project")
    );
}

#[test]
fn testExtensionWithScalarConfig() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    container
        .lock()
        .unwrap()
        .register_extension(Arc::new(ProjectExtension));
    load(&loader, "scalar_config.yml").unwrap();

    assert_eq!(
        vec![Value::from("a scalar")],
        container.lock().unwrap().get_extension_config("project")
    );
}

#[test]
fn testPrependExtensionConfigWithScalarConfig() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    container
        .lock()
        .unwrap()
        .prepend_extension_config("project", php_array!["foo" => "bar"]);
    let loader = YamlFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/yaml")])),
        None,
        true,
    );
    load(&loader, "scalar_config.yml").unwrap();

    assert_eq!(
        vec![
            Value::from("a scalar"),
            Value::from(php_array!["foo" => "bar"]),
        ],
        container.lock().unwrap().get_extension_config("project")
    );
}

#[test]
fn testExtensionWithNullConfig() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    container
        .lock()
        .unwrap()
        .register_extension(Arc::new(ProjectExtension));
    load(&loader, "null_config.yml").unwrap();
    compile(&container).unwrap();

    assert_eq!(
        Value::Array(php_array![php_array![]]),
        container
            .lock()
            .unwrap()
            .get_parameter("project.configs")
            .unwrap()
    );
}

#[test]
fn testSupports() {
    let loader = YamlFileLoader::new(container(), Arc::new(FileLocator::default()), None, false);

    let supports =
        |resource: &str, r#type: Option<&[u8]>| loader.supports(&Value::from(resource), r#type);
    assert!(
        supports("foo.yml", None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        supports("foo.yaml", None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !supports("foo.foo", None),
        "->supports() returns false if the resource is not loadable"
    );
    assert!(
        supports("with_wrong_ext.xml", Some(b"yml")),
        "->supports() returns true if the resource with forced type is loadable"
    );
    assert!(
        supports("with_wrong_ext.xml", Some(b"yaml")),
        "->supports() returns true if the resource with forced type is loadable"
    );
}

#[test]
fn testNonArrayTagsThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "badtag1.yml").unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "");
    assert!(
        message(&e).starts_with("Parameter \"tags\" must be an array for service"),
        "->load() throws an InvalidArgumentException if the tags key is not an array"
    );
}

#[test]
fn testTagWithoutNameThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "badtag2.yml").unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "");
    assert!(
        message(&e).starts_with("A \"tags\" entry is missing a \"name\" key for service "),
        "->load() throws an InvalidArgumentException if a tag is missing the name key"
    );
}

#[test]
fn testTaggedArguments() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_tagged_argument.yml").unwrap();

    assert_eq!(1, definition(&container, "foo_service").tag("foo").len());
    assert_eq!(
        1,
        definition(&container, "foo_service_tagged_iterator")
            .arguments()
            .len()
    );
    assert_eq!(
        1,
        definition(&container, "foo_service_tagged_locator")
            .arguments()
            .len()
    );

    let arg0 = |id: &str| definition(&container, id).argument(0).unwrap();

    let tagged_iterator = IteratorArgument::tagged("foo", None, false, strings(&["baz"]), true);
    assert_equals(tagged_iterator, arg0("foo_service_tagged_iterator"), "");
    let tagged_iterator2 =
        IteratorArgument::tagged("foo", None, false, strings(&["baz", "qux"]), false);
    assert_equals(tagged_iterator2, arg0("foo2_service_tagged_iterator"), "");

    let tagged_iterator =
        IteratorArgument::tagged("foo", Some("foo"), true, strings(&["baz"]), true);
    assert_equals(
        ServiceLocatorArgument::from_tagged(tagged_iterator),
        arg0("foo_service_tagged_locator"),
        "",
    );
    let tagged_iterator2 =
        IteratorArgument::tagged("foo", Some("foo"), true, strings(&["baz", "qux"]), false);
    assert_equals(
        ServiceLocatorArgument::from_tagged(tagged_iterator2),
        arg0("foo2_service_tagged_locator"),
        "",
    );

    let tagged_iterator = IteratorArgument::tagged("foo", None, true, Vec::new(), true);
    assert_equals(
        ServiceLocatorArgument::from_tagged(tagged_iterator),
        arg0("bar_service_tagged_locator"),
        "",
    );
}

#[test]
fn testTaggedClassMapArguments() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_tagged_class_map_argument.yml").unwrap();

    let arg0 = |id: &str| definition(&container, id).argument(0).unwrap();
    assert_equals(
        TaggedClassMapArgument::new("foo", None, Vec::new()),
        arg0("foo_service_tagged_class_map"),
        "",
    );
    assert_equals(
        TaggedClassMapArgument::new("foo", Some("key"), strings(&["Baz"])),
        arg0("foo2_service_tagged_class_map"),
        "",
    );
    assert_equals(
        TaggedClassMapArgument::new("foo", None, strings(&["Baz", "Qux"])),
        arg0("foo3_service_tagged_class_map"),
        "",
    );
}

#[test]
fn testTaggedClassMapArgumentWithUnsupportedKey() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_tagged_class_map.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "\"!tagged_class_map\" tag contains unsupported key \"index_attribute\"; supported ones are \"tag\", \"index_by\", \"exclude\".",
    );
}

#[test]
fn testTaggedClassMapArgumentWithInvalidArgument() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_empty_tagged_class_map.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "\"!tagged_class_map\" tags only accept a non empty string or an array with a key \"tag\" in",
    );
}

#[test]
fn testDeprecatedTaggedArguments() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    symfony_deprecation_contracts::collect(|| {
        load(&loader, "services_with_deprecated_tagged_argument.yml").unwrap();
    });

    assert_eq!(1, definition(&container, "foo_service").tag("foo").len());
    assert_eq!(
        1,
        definition(&container, "foo_service_tagged_iterator")
            .arguments()
            .len()
    );
    assert_eq!(
        1,
        definition(&container, "foo_service_tagged_locator")
            .arguments()
            .len()
    );

    let (tagged_iterator, tagged_locator) = symfony_deprecation_contracts::collect(|| {
        (
            IteratorArgument::tagged_legacy(
                "foo",
                Some("barfoo"),
                Some("foobar"),
                false,
                Some("getPriority"),
                Vec::new(),
                true,
            ),
            IteratorArgument::tagged_legacy(
                "foo",
                Some("barfoo"),
                Some("foobar"),
                true,
                Some("getPriority"),
                Vec::new(),
                true,
            ),
        )
    })
    .0;
    assert_equals(
        tagged_iterator,
        definition(&container, "foo_service_tagged_iterator")
            .argument(0)
            .unwrap(),
        "",
    );
    assert_equals(
        ServiceLocatorArgument::from_tagged(tagged_locator),
        definition(&container, "foo_service_tagged_locator")
            .argument(0)
            .unwrap(),
        "",
    );
}

#[test]
fn testServiceWithServiceLocatorArgument() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_service_locator_argument.yml").unwrap();

    let values = php_array!["foo" => reference("foo_service"), "bar" => reference("bar_service")];
    assert_equals(
        php_array![ServiceLocatorArgument::new(values)],
        definition(&container, "locator_dependent_service_indexed").arguments(),
        "",
    );

    let values = php_array![reference("foo_service"), reference("bar_service")];
    assert_equals(
        php_array![ServiceLocatorArgument::new(values)],
        definition(&container, "locator_dependent_service_not_indexed").arguments(),
        "",
    );

    let values = php_array!["foo" => reference("foo_service"), 0 => reference("bar_service")];
    assert_equals(
        php_array![ServiceLocatorArgument::new(values)],
        definition(&container, "locator_dependent_service_mixed").arguments(),
        "",
    );

    let inlined_service_arguments =
        definition(&container, "locator_dependent_inline_service").arguments();
    let locator =
        ServiceLocatorArgument::from_value(inlined_service_arguments.get(&Key::Int(0)).unwrap())
            .unwrap();
    for key in ["foo", "bar"] {
        let Some(Value::Array(entry)) = locator.values().get(&Key::from(key)).cloned() else {
            panic!("{key} is not an array");
        };
        let id = Reference::from_value(entry.get(&Key::Int(0)).unwrap())
            .unwrap()
            .to_string();
        assert_equals(
            Definition::with_class("stdClass").to_value(),
            definition(&container, &id).to_value(),
            "",
        );
    }
}

#[test]
fn testParseServiceClosure() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_service_closure.yml").unwrap();

    assert_equals(
        ServiceClosureArgument::new(Value::from(Reference::with_behavior(
            "bar",
            InvalidBehavior::Ignore,
        ))),
        definition(&container, "foo").argument(0).unwrap(),
        "",
    );
}

/// `new LazyProxyArgument(new Reference($id, $behavior), $interfaces)`.
fn proxy(id: &str, behavior: InvalidBehavior, interfaces: impl Into<Value>) -> LazyProxyArgument {
    LazyProxyArgument::new(Reference::with_behavior(id, behavior), &interfaces.into()).unwrap()
}

#[test]
fn testParseLazyProxyArgument() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_lazy_proxy_argument.yml").unwrap();

    let proxy = |behavior, interfaces: Value| proxy("foo_service", behavior, interfaces);
    assert_equals(
        php_array![
            proxy(InvalidBehavior::Exception, PhpArray::new().into()),
            proxy(InvalidBehavior::Exception, "SomeInterface".into()),
            proxy(
                InvalidBehavior::Exception,
                php_array!["SomeInterface", "AnotherInterface"].into()
            ),
            proxy(InvalidBehavior::Ignore, PhpArray::new().into()),
        ],
        definition(&container, "bar_service").arguments(),
        "",
    );
}

#[test]
fn testParseLazyProxyArgumentWithUnsupportedKey() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "lazy_proxy_invalid_key.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "\"!lazy_proxy\" tag contains unsupported key \"foo\"; supported ones are \"service\", \"interface\".",
    );
}

#[test]
fn testParseLazyProxyArgumentWithUnsupportedValue() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "lazy_proxy_invalid_value.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "\"!lazy_proxy\" tag only accepts a service reference or an array with a \"service\" key in",
    );
}

#[test]
fn testParseShortLazyProxyWithUnsupportedValue() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "short_lazy_proxy_invalid_value.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The \"@~\" prefix only accepts a service reference in",
    );
}

#[test]
fn testParseShortLazyProxy() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_short_lazy_proxy.yml").unwrap();

    assert_equals(
        php_array![
            proxy("bar", InvalidBehavior::Exception, PhpArray::new()),
            proxy("bar", InvalidBehavior::Ignore, PhpArray::new()),
            proxy("bar", InvalidBehavior::IgnoreUninitialized, PhpArray::new()),
        ],
        definition(&container, "foo").arguments(),
        "",
    );
}

/// `Fixtures/config/services_with_short_lazy_proxy.php`.
fn services_with_short_lazy_proxy(configurator: &ContainerConfigurator) -> Result<()> {
    configurator
        .services()?
        .set(Some("foo"), Some("Foo"))?
        .args(php_array![
            lazy_proxy("bar", PhpArray::new()),
            lazy_proxy("bar", PhpArray::new()).ignore_on_invalid(),
            lazy_proxy("bar", PhpArray::new()).ignore_on_uninitialized(),
        ])?;
    Ok(())
}

#[test]
fn testShortLazyProxyMatchesThePhpDsl() {
    let Some((yaml_container, yaml_loader)) = set_up() else {
        return;
    };
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    load(&yaml_loader, "services_with_short_lazy_proxy.yml").unwrap();

    let php_container = container();
    let php_loader = PhpFileLoader::new(
        php_container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/config")])),
        None,
        false,
    );
    php_loader.register(
        &format!("{fixtures}/config/services_with_short_lazy_proxy.php"),
        PhpFile::callable(ConfigCallable::new(|a| {
            services_with_short_lazy_proxy(&a.configurator)
        })),
    );
    php_loader
        .load(&Value::from("services_with_short_lazy_proxy.php"), None)
        .unwrap();

    assert_equals(
        definition(&yaml_container, "foo").arguments(),
        definition(&php_container, "foo").arguments(),
        "",
    );
}

#[test]
fn testParseShortServiceClosure() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_short_service_closure.yml").unwrap();

    assert_equals(
        ServiceClosureArgument::new(reference("bar")),
        definition(&container, "foo").argument(0).unwrap(),
        "",
    );
}

#[test]
fn testParseEnvClosure() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_env_closure.yml").unwrap();

    let arguments = definition(&container, "foo").arguments();
    let arg = |i: i64| arguments.get(&Key::Int(i)).unwrap().clone();

    assert_equals(
        EnvClosureArgument::new("%env(FOO)%", Value::Null, false).unwrap(),
        arg(0),
        "",
    );
    assert_equals(
        EnvClosureArgument::new("%env(FOO)%", Value::Null, true).unwrap(),
        arg(1),
        "",
    );
    assert_equals(
        EnvClosureArgument::new("%env(BAR)%", Value::from("def"), true).unwrap(),
        arg(2),
        "",
    );
    assert_equals(
        EnvClosureArgument::new("%env(FOO)%", Value::Int(42), false).unwrap(),
        arg(3),
        "",
    );
}

#[test]
fn testEnvClosureParametersAreResolvedAtCompileTime() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "env_closure_with_parameters.yml").unwrap();
    {
        let mut container = container.lock().unwrap();
        container
            .set_parameter("overridden", "new-%env(FOO)%")
            .unwrap();
        container
            .set_parameter("defined_later", "later-%env(FOO)%")
            .unwrap();
    }
    compile(&container).unwrap();

    let arguments = definition(&container, "foo").arguments();
    let value = |i: i64| {
        let argument =
            EnvClosureArgument::from_value(arguments.get(&Key::Int(i)).unwrap()).unwrap();
        container
            .lock()
            .unwrap()
            .resolve_env_placeholders(
                Value::from(argument.value()),
                &php2rs_rustfony_dependency_injection::container_builder::EnvFormat::Placeholder,
                None,
            )
            .unwrap()
    };
    assert!(Value::from("new-%env(FOO)%").identical(&value(0)));
    assert!(Value::from("later-%env(FOO)%").identical(&value(1)));
}

#[test]
fn testNameOnlyTagsAreAllowedAsString() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "tag_name_only.yml").unwrap();

    assert_eq!(1, definition(&container, "foo_service").tag("foo").len());
}

#[test]
fn testTagWithAttributeArray() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "tag_array_arguments.yml").unwrap();

    let definition = definition(&container, "foo_service");
    assert_equals(
        php_array!["foo" => php_array![php_array!["bar" => php_array!["foo" => "foo", "bar" => "bar"]]]],
        definition.tags(),
        "",
    );
}

#[test]
fn testLoadYamlOnlyWithKeys() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services21.yml").unwrap();

    let definition = definition(&container, "manager");
    assert_equals(
        php_array![
            php_array!["setLogger", php_array![reference("logger")]],
            php_array!["setClass", php_array!["User"]],
        ],
        definition.method_calls(),
        "",
    );
    assert_equals(php_array![true], definition.arguments(), "");
    assert_equals(
        php_array!["manager" => php_array![php_array!["alias" => "user"]]],
        definition.tags(),
        "",
    );
}

#[test]
fn testTagWithEmptyNameThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "tag_name_empty_string.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The tag name for service \"",
    );
    assert!(message(&e).contains(" must be a non-empty string"));
}

#[test]
fn testTagWithNonStringNameThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "tag_name_no_string.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The tag name for service \"",
    );
    assert!(message(&e).contains(" must be a non-empty string"));
}

#[test]
fn testAutowire() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services23.yml").unwrap();

    assert!(definition(&container, "bar_service").is_autowired());
}

#[test]
fn testClassFromId() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "class_from_id.yml").unwrap();
    compile(&container).unwrap();

    let class = f("CaseSensitiveClass");
    assert_eq!(Some(class.clone()), definition(&container, &class).class());
}

/// The ids of the definitions without the `container.excluded` tag,
/// sorted.
fn not_excluded_ids(container: &SharedContainer) -> Vec<String> {
    let mut ids: Vec<String> = container
        .lock()
        .unwrap()
        .get_definitions()
        .iter()
        .filter(|(_, d)| !d.has_tag("container.excluded"))
        .map(|(id, _)| id.to_string())
        .collect();
    ids.sort();
    ids
}

#[test]
fn testPrototype() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_prototype.yml").unwrap();

    assert_eq!(
        vec![
            f("Prototype\\Foo"),
            f("Prototype\\NotFoo"),
            f("Prototype\\Sub\\Bar"),
            "service_container".to_string()
        ],
        not_excluded_ids(&container)
    );

    let resources: Vec<String> = container
        .lock()
        .unwrap()
        .get_resources()
        .iter()
        .map(|r| String::from_utf8_lossy(&ResourceInterface::to_string(r.as_ref())).into_owned())
        .collect();

    let fixtures_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/dependency-injection/Tests/Fixtures");
    let file = fixtures_dir.join("yaml").join("services_prototype.yml");
    let file_resource = FileResource::new(file.to_string_lossy().as_bytes()).unwrap();
    assert!(resources.contains(
        &String::from_utf8_lossy(&ResourceInterface::to_string(&file_resource)).into_owned()
    ));

    let prototype = fixtures_dir.join("Prototype");
    let prototype_real_path = FileResource::new(prototype.to_string_lossy().as_bytes()).unwrap();
    let prototype_real_path =
        Path::new(std::str::from_utf8(prototype_real_path.get_resource()).unwrap());
    let mut excluded = PhpArray::new();
    for dir in [
        "BadClasses",
        "BadAttributes",
        "OtherDir",
        "SinglyImplementedInterface",
        "StaticConstructor",
    ] {
        let path = prototype_real_path
            .join(dir)
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        excluded.insert(path.as_str(), Value::Bool(true));
    }
    let glob_resource = GlobResource::new(
        prototype.to_string_lossy().as_bytes(),
        b"",
        true,
        false,
        excluded,
    )
    .unwrap();
    assert!(
        resources.contains(
            &String::from_utf8_lossy(&ResourceInterface::to_string(&glob_resource)).into_owned()
        ),
        "{resources:?}"
    );
}

#[test]
fn testPrototypeWithNullOrEmptyNode() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    for file in [
        "services_prototype_with_null_node.yml",
        "services_prototype_with_empty_node.yml",
    ] {
        let e = load(&loader, file).unwrap_err();
        assert_error(
            &e,
            &di("InvalidArgumentException"),
            "The exclude list must not contain a \"null\" value.",
        );
    }
}

#[test]
fn testPrototypeWithNamespace() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_prototype_namespace.yml").unwrap();

    let service1 = f("Prototype\\OtherDir\\Component1\\Dir1\\Service1");
    let service2 = f("Prototype\\OtherDir\\Component1\\Dir2\\Service2");
    let service4 = f("Prototype\\OtherDir\\Component2\\Dir1\\Service4");
    let service5 = f("Prototype\\OtherDir\\Component2\\Dir2\\Service5");
    assert_eq!(
        vec![
            service1.clone(),
            service2.clone(),
            service4.clone(),
            service5.clone(),
            "service_container".to_string(),
        ],
        not_excluded_ids(&container)
    );

    assert!(definition(&container, &service1).has_tag("foo"));
    assert!(definition(&container, &service4).has_tag("foo"));
    assert!(!definition(&container, &service1).has_tag("bar"));
    assert!(!definition(&container, &service4).has_tag("bar"));

    assert!(definition(&container, &service2).has_tag("bar"));
    assert!(definition(&container, &service5).has_tag("bar"));
    assert!(!definition(&container, &service2).has_tag("foo"));
    assert!(!definition(&container, &service5).has_tag("foo"));
}

#[test]
fn testPrototypeWithNamespaceAndNoResource() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "services_prototype_namespace_without_resource.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "A \"resource\" attribute must be set when the \"namespace\" attribute is set for service \"",
    );
}

#[test]
fn testDefaults() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services28.yml").unwrap();
    let foo_tag = || tags(&[("foo", php_array![])]);

    let with_defaults = definition(&container, "with_defaults");
    assert!(!with_defaults.is_public());
    assert_eq!(foo_tag(), with_defaults.tags());
    assert!(with_defaults.is_autowired());
    assert!(!with_defaults.changes().contains(&"public".to_string()));
    assert!(!with_defaults.changes().contains(&"autowire".to_string()));

    for alias in ["with_defaults_aliased", "with_defaults_aliased_short"] {
        assert!(
            !container
                .lock()
                .unwrap()
                .get_alias(alias)
                .unwrap()
                .is_public()
        );
    }

    let short_cut = definition(&container, "Acme\\WithShortCutArgs");
    assert!(!short_cut.is_public());
    assert_eq!(foo_tag(), short_cut.tags());
    assert!(short_cut.is_autowired());

    compile(&container).unwrap();

    assert!(definition(&container, "with_null").is_public());
    assert!(definition(&container, "no_defaults").is_public());

    // foo tag is inherited from defaults
    assert_eq!(foo_tag(), definition(&container, "with_null").tags());
    assert_eq!(foo_tag(), definition(&container, "no_defaults").tags());

    assert!(definition(&container, "with_null").is_autowired());
    assert!(!definition(&container, "no_defaults").is_autowired());

    assert!(definition(&container, "child_def").is_public());
    assert_eq!(foo_tag(), definition(&container, "child_def").tags());
    assert!(!definition(&container, "child_def").is_autowired());
}

#[test]
fn testNamedArguments() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_named_args.yml").unwrap();
    let dummy = f("NamedArgumentsDummy");

    assert_equals(
        php_array![0 => Value::Null, "$apiKey" => "ABCD"],
        definition(&container, &dummy).arguments(),
        "",
    );
    assert_equals(
        php_array!["$apiKey" => "ABCD", f("CaseSensitiveClass").as_str() => Value::Null],
        definition(&container, "another_one").arguments(),
        "",
    );

    compile(&container).unwrap();

    assert_equals(
        php_array![Value::Null, "ABCD"],
        definition(&container, &dummy).arguments(),
        "",
    );
    assert_equals(
        php_array![Value::Null, "ABCD"],
        definition(&container, "another_one").arguments(),
        "",
    );
    assert_equals(
        php_array![php_array!["setApiKey", php_array!["123"]]],
        definition(&container, "another_one").method_calls(),
        "",
    );
}

#[test]
fn testInstanceof() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_instanceof.yml").unwrap();
    compile(&container).unwrap();

    let definition = definition(&container, &f("Bar"));
    assert!(definition.is_autowired());
    assert!(definition.is_lazy());
    assert_eq!(
        tags(&[("foo", php_array![]), ("bar", php_array![])]),
        definition.tags()
    );
}

#[test]
fn testInstanceOfAndChildDefinition() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_instanceof_with_parent.yml").unwrap();
    compile(&container).unwrap();

    assert!(definition(&container, "child_service").is_autowired());
}

#[test]
fn testAutoConfigureAndChildDefinition() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_autoconfigure_with_parent.yml").unwrap();
    compile(&container).unwrap();

    assert!(definition(&container, "child_service").is_autoconfigured());
}

#[test]
fn testDefaultsAndChildDefinition() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_defaults_with_parent.yml").unwrap();
    compile(&container).unwrap();

    assert!(definition(&container, "child_service").is_autowired());
}

#[test]
fn testChildDefinitionWithWrongSyntaxThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_parent.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The value of the \"parent\" option for the \"bar\" service must be the id of the service without the \"@\" prefix (replace \"@foo\" with \"foo\").",
    );
}

#[test]
fn testDecoratedServicesWithWrongSyntaxThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_decorates.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The value of the \"decorates\" option for the \"bar\" service must be the id of the service without the \"@\" prefix (replace \"@foo\" with \"foo\").",
    );
}

#[test]
fn testDecoratedServicesWithWrongOnInvalidSyntaxThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_decoration_on_invalid_null.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Did you mean null (without quotes)",
    );
}

#[test]
fn testInvalidTagsWithDefaults() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "services31_invalid_tags.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Parameter \"tags\" must be an array for service \"Foo\\Bar\" in \"",
    );
    assert!(message(&e).ends_with("services31_invalid_tags.yml\"."));
}

#[test]
fn testUnderscoreServiceId() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "services_underscore.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Service names that start with an underscore are reserved. Rename the \"_foo\" service or define it in XML instead.",
    );
}

#[test]
fn testAnonymousServices() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "anonymous_services.yml").unwrap();

    let definition = definition(&container, "Foo");
    assert!(definition.is_autowired());

    // Anonymous service in an argument
    let args = definition.arguments();
    assert_eq!(1, args.len());
    let arg = Reference::from_value(args.get(&Key::Int(0)).unwrap())
        .expect("assertInstanceOf(Reference::class)")
        .to_string();
    assert!(container.lock().unwrap().has(&arg));
    assert!(is_anonymous_id(&arg, "Bar"), "{arg}");

    let anonymous = self::definition(&container, &arg);
    assert_eq!(Some("Bar".to_string()), anonymous.class());
    assert!(!anonymous.is_public());
    assert!(anonymous.is_autowired());

    // Anonymous service in a callable
    let Value::Array(factory) = definition.factory() else {
        panic!("assertIsArray($factory)");
    };
    let factory0 = Reference::from_value(factory.get(&Key::Int(0)).unwrap())
        .expect("assertInstanceOf(Reference::class)")
        .to_string();
    assert!(container.lock().unwrap().has(&factory0));
    assert!(is_anonymous_id(&factory0, "Quz"), "{factory0}");
    assert_equals(
        "constructFoo",
        factory.get(&Key::Int(1)).unwrap().clone(),
        "",
    );

    let anonymous = self::definition(&container, &factory0);
    assert_eq!(Some("Quz".to_string()), anonymous.class());
    assert!(!anonymous.is_public());
    assert!(!anonymous.is_autowired());
}

#[test]
fn testAnonymousServicesIdsDoNotDependOnTheProjectDirectory() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let fixtures = Path::new(&fixtures).join("yaml");
    let mut ids = Vec::new();

    for project in ["project_a", "project_b"] {
        let dir = std::env::temp_dir().join(format!(
            "sf_anonymous_services_{project}_{}",
            std::process::id()
        ));
        let config = dir.join("config");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::copy(
            fixtures.join("anonymous_services.yml"),
            config.join("services.yml"),
        )
        .unwrap();
        std::fs::copy(
            fixtures.join("anonymous_services_in_instanceof.yml"),
            config.join("anonymous_services_in_instanceof.yml"),
        )
        .unwrap();

        let container = container();
        container
            .lock()
            .unwrap()
            .set_parameter("kernel.project_dir", dir.to_string_lossy().as_ref())
            .unwrap();

        let result = load(
            &loader(&container, &config.to_string_lossy(), None),
            "services.yml",
        );
        // finally
        std::fs::remove_dir_all(&dir).unwrap();
        result.unwrap();

        let project_ids: Vec<String> = container
            .lock()
            .unwrap()
            .get_definitions()
            .keys()
            .map(ToString::to_string)
            .collect();
        ids.push(project_ids);
    }

    assert_eq!(ids[0], ids[1]);
}

#[test]
fn testAnonymousServicesInDifferentFilesWithSameNameDoNotConflict() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();

    let loader1 = loader(&container, &format!("{fixtures}/yaml/foo"), None);
    load(&loader1, "services.yml").unwrap();

    let loader2 = loader(&container, &format!("{fixtures}/yaml/bar"), None);
    load(&loader2, "services.yml").unwrap();

    assert_eq!(5, container.lock().unwrap().get_definitions().len());
}

#[test]
fn testAnonymousServicesInWhenEnvDoNotConflict() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &format!("{fixtures}/yaml"), Some("some-env"));
    load(&loader, "anonymous_services_when_env.yml").unwrap();

    let anonymous_argument = |id: &str| {
        let argument = definition(&container, id).argument(0).unwrap();
        let anonymous = Reference::from_value(&argument).unwrap().to_string();
        definition(&container, &anonymous).arguments()
    };
    assert_equals(
        Value::Array(php_array!["default"]),
        Value::Array(anonymous_argument("foo")),
        "",
    );
    assert_equals(
        Value::Array(php_array!["some-env"]),
        Value::Array(anonymous_argument("baz")),
        "",
    );
}

#[test]
fn testAnonymousServicesInInstanceof() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "anonymous_services_in_instanceof.yml").unwrap();

    let definition = definition(&container, "Dummy");

    let instanceof = definition.instanceof_conditionals();
    assert_eq!(3, instanceof.len());
    let dummy_interface = instanceof
        .get(&Key::from("DummyInterface"))
        .expect("assertArrayHasKey('DummyInterface')");

    let args = Definition::from_value(dummy_interface)
        .unwrap()
        .properties();
    assert_eq!(1, args.len());
    let foo = Reference::from_value(args.get(&Key::from("foo")).unwrap())
        .expect("assertInstanceOf(Reference::class)")
        .to_string();
    assert!(container.lock().unwrap().has(&foo));

    let anonymous = self::definition(&container, &foo);
    assert_eq!(Some("Anonymous".to_string()), anonymous.class());
    assert!(!anonymous.is_public());
    assert_eq!(PhpArray::new(), anonymous.instanceof_conditionals());

    assert!(!container.lock().unwrap().has("Bar"));
}

#[test]
fn testAnonymousServicesWithAliases() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "anonymous_services_alias.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Creating an alias using the tag \"!service\" is not allowed in \"",
    );
    assert!(message(&e).ends_with("anonymous_services_alias.yml\"."));
}

#[test]
fn testAnonymousServicesInParameters() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "anonymous_services_in_parameters.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Using an anonymous service in a parameter is not allowed in \"",
    );
    assert!(message(&e).ends_with("anonymous_services_in_parameters.yml\"."));
}

#[test]
fn testAutoConfigureInstanceof() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_autoconfigure.yml").unwrap();

    assert!(definition(&container, "use_defaults_settings").is_autoconfigured());
    assert!(!definition(&container, "override_defaults_settings_to_false").is_autoconfigured());
}

#[test]
fn testEmptyDefaultsThrowsClearException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_empty_defaults.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Service \"_defaults\" key must be an array, \"null\" given in \"",
    );
    assert!(message(&e).ends_with("bad_empty_defaults.yml\"."));
}

#[test]
fn testEmptyInstanceofThrowsClearException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_empty_instanceof.yml").unwrap_err();
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "Service \"_instanceof\" key must be an array, \"null\" given in \"",
    );
    assert!(message(&e).ends_with("bad_empty_instanceof.yml\"."));
}

#[test]
fn testUnsupportedKeywordThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_keyword.yml").unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "");
    assert!(
        message(&e)
            .starts_with("The configuration key \"private\" is unsupported for definition \"bar\"")
    );
}

#[test]
fn testUnsupportedKeywordInServiceAliasThrowsException() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "bad_alias.yml").unwrap_err();
    assert_error(&e, &di("InvalidArgumentException"), "");
    assert!(message(&e).starts_with(
        "The configuration key \"calls\" is unsupported for the service \"bar\" which is defined as an alias"
    ));
}

#[test]
fn testBindings() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_bindings.yml").unwrap();
    compile(&container).unwrap();

    let first_values = |bindings: PhpArray| {
        let mut values = PhpArray::new();
        for (k, v) in bindings.iter() {
            let bound = BoundArgument::from_value(v).unwrap();
            values.insert(k.clone(), bound.values().get(&Key::Int(0)).unwrap().clone());
        }
        values
    };

    let bar = f("Bar");
    let definition = definition(&container, "bar");
    assert_equals(
        php_array![
            "NonExistent" => Value::Null,
            f("BarInterface").as_str() => reference(&bar),
            "$foo" => php_array![Value::Null],
            "$quz" => "quz",
            "$factory" => "factory",
            "iterable $baz" => IteratorArgument::tagged("bar", None, false, Vec::new(), true),
        ],
        first_values(definition.bindings()),
        "",
    );
    assert_equals(
        php_array![
            "quz",
            Value::Null,
            reference(&bar),
            php_array![Value::Null],
            IteratorArgument::tagged("bar", None, false, Vec::new(), true),
        ],
        definition.arguments(),
        "",
    );

    let definition = self::definition(&container, &bar);
    assert_equals(
        php_array![Value::Null, "factory"],
        definition.arguments(),
        "",
    );
    assert_equals(
        php_array![
            "NonExistent" => Value::Null,
            "$quz" => "quz",
            "$factory" => "factory",
        ],
        first_values(definition.bindings()),
        "",
    );
}

#[test]
fn testProcessNotExistingActionParam() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_not_existing.yml").unwrap();
    let e = compile(&container).unwrap_err();
    assert!(e.instance_of(&di("RuntimeException")), "{}", e.class());
    assert!(
        e.message().contains("Cannot autowire service \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ConstructNotExists\": argument \"$notExist\" of method \"__construct()\" has type \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\NotExist\" but this class was not found."),
        "{}",
        e.message()
    );
}

#[test]
fn testFqcnLazyProxy() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_lazy_fqcn.yml").unwrap();

    let definition = definition(&container, "foo");
    assert_eq!(
        php_array![php_array!["interface" => "SomeInterface"]],
        definition.tag("proxy")
    );
}

#[test]
fn testServiceWithSameNameAsInterfaceAndFactoryIsNotTagged() {
    // provideServiceInstanceOfFactoryFiles
    for file in [
        "service_instanceof_factory.yml",
        "service_instanceof_factory2.yml",
    ] {
        let Some((container, loader)) = set_up() else {
            return;
        };
        load(&loader, file).unwrap();
        symfony_deprecation_contracts::collect(|| compile(&container).unwrap());

        let tagged = container
            .lock()
            .unwrap()
            .find_tagged_service_ids("bar", false)
            .unwrap();
        assert_eq!(1, tagged.len(), "{file}");
    }
}

#[test]
fn testDefaultValueOfTagged() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "tagged_iterator_optional.yml").unwrap();

    let iterator_argument = definition(&container, "iterator_service")
        .argument(0)
        .unwrap();
    let iterator_argument = IteratorArgument::from_value(&iterator_argument)
        .filter(IteratorArgument::is_tagged)
        .expect("assertInstanceOf(TaggedIteratorArgument::class)");
    assert_eq!(None, iterator_argument.index_attribute());
}

#[test]
fn testEnumeration() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_with_enumeration.yml").unwrap();
    compile(&container).unwrap();

    let definition = definition(&container, &f("FooClassWithEnumAttribute"));
    let arguments = definition.arguments();
    assert_eq!(1, arguments.len());
    let Some(Value::Object(case)) = arguments.get(&Key::Int(0)) else {
        panic!("not an enum case: {arguments:?}");
    };
    let case = case.downcast_ref::<EnumCase>().unwrap();
    assert_eq!(
        (FOO_UNIT_ENUM, "BAR"),
        (PhpObject::class(case), case.name()),
        "assertSame([FooUnitEnum::BAR])"
    );
}

#[test]
fn testInvalidEnumeration() {
    let Some((_, loader)) = set_up() else {
        return;
    };
    let e = load(&loader, "services_with_invalid_enumeration.yml").unwrap_err();
    // `Yaml::dump(FooUnitEnum::BAR)` starts with '!php/enum' (symfony/yaml 8).
    assert_error(
        &e,
        &di("InvalidArgumentException"),
        "The string \"Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooUnitEnum::BAZ\" is not the name of a valid enum",
    );
}

#[test]
fn testReturnsClone() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "returns_clone.yaml").unwrap();

    let expected = php_array![
        php_array!["bar", php_array![1], true],
        php_array!["bar", php_array![2], true],
    ];
    assert_eq!(expected, definition(&container, "foo").method_calls());
}

#[test]
fn testSinglyImplementedInterfacesInMultipleResources() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(
        &loader,
        "singly_implemented_interface_in_multiple_resources.yml",
    )
    .unwrap();

    let alias = container
        .lock()
        .unwrap()
        .get_alias(&f(
            "Prototype\\SinglyImplementedInterface\\Port\\PortInterface",
        ))
        .unwrap();
    assert_eq!(
        f("Prototype\\SinglyImplementedInterface\\Adapter\\Adapter"),
        alias.to_string()
    );
}

#[test]
fn testNotSinglyImplementedInterfacesInMultipleResources() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(
        &loader,
        "not_singly_implemented_interface_in_multiple_resources.yml",
    )
    .unwrap();

    assert!(!container.lock().unwrap().has_alias(&f(
        "Prototype\\SinglyImplementedInterface\\Port\\PortInterface"
    )));
}

#[test]
fn testNotSinglyImplementedInterfacesInMultipleResourcesWithPreviouslyRegisteredAlias() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(
        &loader,
        "not_singly_implemented_interface_in_multiple_resources_with_previously_registered_alias.yml",
    )
    .unwrap();

    let alias = container
        .lock()
        .unwrap()
        .get_alias(&f(
            "Prototype\\SinglyImplementedInterface\\Port\\PortInterface",
        ))
        .unwrap();
    assert_eq!(
        f("Prototype\\SinglyImplementedInterface\\Adapter\\Adapter"),
        alias.to_string()
    );
}

#[test]
fn testNotSinglyImplementedInterfacesInMultipleResourcesWithPreviouslyRegisteredAlias2() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(
        &loader,
        "not_singly_implemented_interface_in_multiple_resources_with_previously_registered_alias2.yml",
    )
    .unwrap();

    let alias = container
        .lock()
        .unwrap()
        .get_alias(&f(
            "Prototype\\SinglyImplementedInterface\\Port\\PortInterface",
        ))
        .unwrap();
    assert_eq!(
        f("Prototype\\SinglyImplementedInterface\\Adapter\\Adapter"),
        alias.to_string()
    );
}

#[test]
fn testAlternativeMethodCalls() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "alt_call.yaml").unwrap();

    let expected = php_array![
        php_array!["foo", php_array![1, 2, 3]],
        php_array!["bar", php_array![1, 2, 3], true],
        php_array!["method", php_array!["url"]],
    ];
    assert_eq!(expected, definition(&container, "foo").method_calls());
}

#[test]
fn testWhenEnv() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &format!("{fixtures}/yaml"), Some("some-env"));
    load(&loader, "when-env.yaml").unwrap();

    assert_eq!(
        php_array![
            "foo" => 234,
            ".container.known_envs" => php_array!["some-env", "some-other-env"],
            "bar" => 345,
        ],
        parameters(&container)
    );
}

#[test]
fn testClosure() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "closure.yml").unwrap();

    let definition = definition(&container, "closure_property")
        .properties()
        .get(&Key::from("foo"))
        .unwrap()
        .clone();
    let expected = Definition::with_class("Closure");
    expected
        .set_factory(php_array!["Closure", "fromCallable"])
        .add_argument(reference("bar"));
    assert_equals(expected.to_value(), definition, "");
}

#[test]
fn testFromCallable() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "from_callable.yml").unwrap();

    let definition = definition(&container, "from_callable");
    let expected = Definition::with_class("stdClass");
    expected
        .set_factory(php_array!["Closure", "fromCallable"])
        .add_argument(php_array![reference("bar"), "do"])
        .set_lazy(true);
    assert_equals(expected.to_value(), definition.to_value(), "");
}

#[test]
fn testStaticConstructor() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "static_constructor.yml").unwrap();

    let definition = definition(&container, "static_constructor");
    let expected = Definition::with_class("stdClass");
    expected.set_factory(php_array![Value::Null, "create"]);
    assert_equals(expected.to_value(), definition.to_value(), "");
}

#[test]
fn testSchemaAcceptsTheFilesTheLoaderAccepts() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let validator = SchemaValidator::new();
    let schema = PhpString::from(SERVICES_SCHEMA);
    // A service without a class cannot be compiled, so the schema rejects the short syntax for ids that are not class names.
    let ignored = ["services_short_syntax.yml"];
    let mut failures = PhpArray::new();

    let mut files = Vec::new();
    for extension in ["yml", "yaml"] {
        let mut found: Vec<_> = std::fs::read_dir(format!("{fixtures}/yaml"))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file() && path.extension().is_some_and(|e| e == extension))
            .collect();
        found.sort();
        files.extend(found);
    }
    for file in files {
        let name = file
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        if ignored.contains(&name.as_str()) {
            continue;
        }
        let dir = file
            .parent()
            .map_or_default(|dir| dir.to_string_lossy().into_owned());

        if load(&loader(&container(), &dir, Some("dev")), &name).is_err() {
            continue;
        }

        let Ok(data) = symfony_yaml::Parser::with_environment(yaml_environment()).parse_file(
            &file.to_string_lossy(),
            Flags::PARSE_CONSTANT | Flags::PARSE_CUSTOM_TAGS | Flags::PARSE_OBJECT_FOR_MAP,
        ) else {
            continue;
        };
        if data.is_null() {
            continue;
        }

        let errors = validator
            .validate(&to_json_data(&data), &schema, None)
            .unwrap();

        if !errors.is_empty() {
            failures.insert(name, format!("{errors:?}").into());
        }
    }

    assert_eq!(failures, PhpArray::new());
}

#[test]
fn testSchemaRejectsTagsGivenAsAMap() {
    let schema = services_schema();
    let data = symfony_yaml::parse(
        b"services:\n    App\\Processor:\n        tags: { name: monolog.processor, handler: main }",
        Flags::PARSE_OBJECT_FOR_MAP,
    )
    .unwrap();

    assert!(
        !Validator::default()
            .validate(&to_json_data(&data), schema, None, None)
            .unwrap()
            .is_valid()
    );
}

#[test]
fn testFromCallableTriggersDeprecationOnForbiddenKeys() {
    let provide_forbidden_keys: [(&str, Value); 7] = [
        ("parent", Value::from("App\\SomeParent")),
        ("synthetic", Value::Bool(true)),
        ("file", Value::from("some_file.php")),
        ("arguments", Value::Array(PhpArray::new())),
        ("properties", Value::Array(php_array!["foo" => "bar"])),
        ("configurator", Value::from("some_configurator")),
        (
            "calls",
            Value::Array(php_array![
                php_array!["method" => "setFoo", "arguments" => php_array!["bar"]]
            ]),
        ),
    ];
    for (key, value) in provide_forbidden_keys {
        let loader =
            YamlFileLoader::new(container(), Arc::new(FileLocator::default()), None, false);
        let mut service = php_array!["from_callable" => "strlen"];
        service.insert(key, value);
        let (_, deprecations) = symfony_deprecation_contracts::collect(|| {
            loader.parse_definition(
                "my_service",
                &Value::Array(service),
                "config/services.yaml",
                &PhpArray::new(),
            )
        });
        let expected = format!(
            "Since symfony/dependency-injection 8.1: Configuring the \"{key}\" key for the service \"my_service\" when using \"from_callable\" is deprecated and will throw an \"InvalidArgumentException\" in 9.0."
        );
        assert!(
            deprecations
                .iter()
                .any(|d| d.message == expected.as_bytes()),
            "{key}: {deprecations:?}"
        );
    }
}

#[test]
fn testDecorationOrder() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_decoration_order.yaml").unwrap();

    let order =
        |id: &str| Value::Array(definition(&container, id).tag("container.decoration_order"));
    assert!(
        order("uri_template").identical(&Value::Array(php_array![php_array![
            "within" => php_array!["traceable"],
            "around" => php_array!["retryable"],
            "priority" => Value::Null,
        ]]))
    );
    assert!(
        order("logging").identical(&Value::Array(php_array![php_array![
            "around" => php_array!["caching"],
            "priority" => Value::Null,
        ]]))
    );
    assert!(
        order("mailer_stack").identical(&Value::Array(php_array![php_array![
            "around" => php_array!["throttling"],
        ]]))
    );
    assert!(!definition(&container, "retryable").has_tag("container.decoration_order"));

    compile(&container).unwrap();

    // `(object) ['label' => $first, 'inner' => (object) [...]]`
    let chain = |labels: &[&str]| {
        let mut labels = labels.iter().rev();
        let last = object(php_array!["label" => *labels.next().unwrap()]);
        labels.fold(last, |inner, label| {
            object(php_array!["label" => *label, "inner" => inner])
        })
    };
    assert_equals(
        chain(&["traceable", "uri_template", "retryable", "original"]),
        get(&container, "http_client"),
        "",
    );
    assert_equals(
        chain(&["logging", "caching", "handler"]),
        get(&container, "handler"),
        "",
    );
    assert_equals(
        chain(&["A", "B", "audit", "throttling", "mailer"]),
        get(&container, "mailer"),
        "",
    );
}

#[test]
fn testDecoratesTag() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_decorates_tag.yml").unwrap();

    let mut c = container.lock().unwrap();
    TagDecoratorPass.process(&mut c).unwrap();
    DecoratorServicePass::new().process(&mut c).unwrap();

    assert!(!c.has("tag_decorator"));

    assert!(c.has_alias("foo"));
    assert!(c.has_alias("bar"));

    assert!(
        c.get_alias("foo")
            .unwrap()
            .to_string()
            .contains(".decorator.foo.")
    );
}

/// Upstream's loader is a subclass that rewrites the file as soon as it
/// has read it. Here the file is rewritten after the load; that it is
/// tracked before it is read shows when it cannot be parsed.
#[test]
fn testFileIsTrackedBeforeItIsRead() {
    let path = std::env::temp_dir().join(format!("sf_yaml_{}", std::process::id()));
    std::fs::write(&path, "").unwrap();
    let file = php2rs_compatibility_tools::value::path::realpath(path.to_string_lossy().as_bytes());
    let file = String::from_utf8(file.unwrap()).unwrap();
    let new_loader = |container: &SharedContainer| {
        YamlFileLoader::new(
            container.clone(),
            Arc::new(FileLocator::default()),
            None,
            false,
        )
    };

    std::fs::write(&path, "parameters: [\n").unwrap();
    let unreadable = container();
    let result = load(&new_loader(&unreadable), &file);

    std::fs::write(&path, "parameters:\n    foo: v1\n").unwrap();
    let container = container();
    let loaded = load(&new_loader(&container), &file);
    std::fs::write(&path, "parameters:\n    foo: v2\n").unwrap();
    let mtime = std::fs::metadata(&path)
        .unwrap()
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mtime = i64::try_from(mtime).unwrap();
    let is_fresh = |container: &SharedContainer| {
        let resources = container.lock().unwrap().get_resources().clone();
        assert_eq!(1, resources.len());
        assert_eq!(file.as_bytes(), resources[0].to_string());
        resources[0]
            .as_self_checking()
            .unwrap()
            .is_fresh(mtime)
            .unwrap()
    };
    let fresh = is_fresh(&container);
    is_fresh(&unreadable);
    std::fs::remove_file(&path).unwrap();

    result.unwrap_err();
    loaded.unwrap();
    let foo = container.lock().unwrap().get_parameter("foo").unwrap();
    assert!(Value::from("v1").identical(&foo));
    assert!(!fresh);
}

/// `.../Loader/schema/services.schema.json`.
const SERVICES_SCHEMA: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/resources/schema/services.schema.json"
);

/// `json_decode(file_get_contents(.../Loader/schema/services.schema.json))`.
fn services_schema() -> Value {
    let bytes = std::fs::read(SERVICES_SCHEMA).unwrap();
    json::decode_object(&bytes, 512, false).unwrap()
}

/// `self::toJsonData($value)`.
fn to_json_data(value: &Value) -> Value {
    let object = value.as_object();
    if let Some(tagged) = object.and_then(|o| o.downcast_ref::<TaggedValue>()) {
        return to_json_data(tagged.get_value());
    }
    if let Some(object) = object.filter(|o| o.downcast_ref::<StdClass>().is_some()) {
        return StdClass::object(map(&object.properties()));
    }
    match value {
        Value::Array(array) => Value::Array(map(array)),
        _ => value.clone(),
    }
}

/// `array_map(self::toJsonData(...), $array)`.
fn map(array: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in array.iter() {
        out.insert(key.clone(), to_json_data(value));
    }
    out
}

fn decorated(container: &SharedContainer, id: &str) -> Value {
    Value::Array(
        definition(container, id)
            .decorated_service()
            .map_or_default(|d| d.to_array()),
    )
}

#[test]
fn testLoadServices() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services6.yml").unwrap();
    let services = container.lock().unwrap().get_definitions().clone();
    assert!(
        services.contains_key("foo"),
        "->load() parses service elements"
    );
    assert!(
        !services.get("not_shared").unwrap().is_shared(),
        "->load() parses the shared flag"
    );
    // assertInstanceOf(Definition::class, ...): the map holds definitions.
    assert_eq!(
        Some("FooClass".to_string()),
        services.get("foo").unwrap().class(),
        "->load() parses the class attribute"
    );
    assert_eq!(
        Some("%path%/foo.php".to_string()),
        services.get("file").unwrap().file(),
        "->load() parses the file tag"
    );
    assert_equals(
        php_array!["foo", reference("foo"), php_array![true, false]],
        services.get("arguments").unwrap().arguments(),
        "->load() parses the argument tags",
    );
    assert_equals(
        "sc_configure",
        services.get("configurator1").unwrap().configurator(),
        "->load() parses the configurator tag",
    );
    assert_equals(
        php_array![reference("baz"), "configure"],
        services.get("configurator2").unwrap().configurator(),
        "->load() parses the configurator tag",
    );
    assert_equals(
        php_array!["BazClass", "configureStatic"],
        services.get("configurator3").unwrap().configurator(),
        "->load() parses the configurator tag",
    );
    assert_equals(
        php_array![
            php_array!["setBar", PhpArray::new()],
            php_array!["setBar", PhpArray::new()],
            php_array![
                "setBar",
                php_array![Expression::object(
                    "service(\"foo\").foo() ~ (container.hasParameter(\"foo\") ? parameter(\"foo\") : \"default\")"
                )]
            ],
        ],
        services.get("method_call1").unwrap().method_calls(),
        "->load() parses the method_call tag",
    );
    assert_equals(
        php_array![php_array![
            "setBar",
            php_array!["foo", reference("foo"), php_array![true, false]]
        ]],
        services.get("method_call2").unwrap().method_calls(),
        "->load() parses the method_call tag",
    );
    assert_equals(
        "factory",
        services.get("new_factory1").unwrap().factory(),
        "->load() parses the factory tag",
    );
    assert_equals(
        php_array![reference("baz"), "getClass"],
        services.get("new_factory2").unwrap().factory(),
        "->load() parses the factory tag",
    );
    assert_equals(
        php_array!["BazClass", "getInstance"],
        services.get("new_factory3").unwrap().factory(),
        "->load() parses the factory tag",
    );
    assert_eq!(
        Value::Array(php_array![Value::Null, "getInstance"]),
        services.get("new_factory4").unwrap().factory(),
        "->load() accepts factory tag without class"
    );
    assert_equals(
        php_array![reference("baz"), "__invoke"],
        services.get("new_factory5").unwrap().factory(),
        "->load() accepts service reference as invokable factory",
    );
    assert_equals(
        php_array!["foo", reference("baz")],
        services.get("Acme\\WithShortCutArgs").unwrap().arguments(),
        "->load() parses short service definition",
    );

    let aliases = container.lock().unwrap().get_aliases().clone();
    assert!(
        aliases.contains_key("alias_for_foo"),
        "->load() parses aliases"
    );
    assert_eq!(
        "foo",
        aliases.get("alias_for_foo").unwrap().to_string(),
        "->load() parses aliases"
    );
    assert!(!aliases.get("alias_for_foo").unwrap().is_public());
    assert!(aliases.contains_key("another_alias_for_foo"));
    assert_eq!(
        "foo",
        aliases.get("another_alias_for_foo").unwrap().to_string()
    );
    assert!(aliases.get("another_alias_for_foo").unwrap().is_public());

    assert_equals(
        php_array!["decorated", Value::Null, 0],
        decorated(&container, "decorator_service"),
        "",
    );
    assert_equals(
        php_array!["decorated", "decorated.pif-pouf", 0],
        decorated(&container, "decorator_service_with_name"),
        "",
    );
    assert_equals(
        php_array!["decorated", "decorated.pif-pouf", 5],
        decorated(&container, "decorator_service_with_name_and_priority"),
        "",
    );
    assert_equals(
        php_array![
            "decorated",
            "decorated.pif-pouf",
            5,
            InvalidBehavior::Ignore.as_int()
        ],
        decorated(
            &container,
            "decorator_service_with_name_and_priority_and_on_invalid",
        ),
        "",
    );
}

#[test]
fn testParsesIteratorArgument() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services9.yml").unwrap();

    let lazy_definition = definition(&container, "lazy_context");

    assert_equals(
        php_array![
            IteratorArgument::new(php_array![
                "k1" => reference("foo.baz"),
                "k2" => reference("service_container")
            ])
            .to_value(),
            IteratorArgument::new(PhpArray::new()).to_value()
        ],
        lazy_definition.arguments(),
        "->load() parses lazy arguments",
    );

    let message = "The \"deprecated_service\" service is deprecated. You should stop using it, as it will be removed in the future.";
    assert_eq!(
        message,
        definition(&container, "deprecated_service")
            .deprecation("deprecated_service")
            .unwrap()
            .message
    );
}

/// `$container->get($id)`.
fn get(container: &SharedContainer, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(
            id,
            php2rs_rustfony_dependency_injection::InvalidBehavior::Exception,
        )
        .unwrap()
        .unwrap_or_default()
}

/// `(object) $properties`.
fn object(properties: PhpArray) -> Value {
    StdClass::object(properties)
}

#[test]
fn testStack() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "stack.yaml").unwrap();

    let short = definition(&container, "stack_short")
        .arguments()
        .get(&Key::Int(0))
        .and_then(Definition::from_value)
        .unwrap();
    assert!(Value::Array(php_array![0 => 1, 1 => 2]).identical(&Value::Array(short.arguments())));

    compile(&container).unwrap();

    let expected = object(php_array![
        "label" => "A",
        "inner" => object(php_array![
            "label" => "B",
            "inner" => object(php_array!["label" => "C"]),
        ]),
    ]);
    assert_equals(expected.clone(), get(&container, "stack_a"), "stack_a");
    assert_equals(expected.clone(), get(&container, "stack_b"), "stack_b");

    let expected = object(php_array!["label" => "Z", "inner" => expected]);
    assert_equals(expected, get(&container, "stack_c"), "stack_c");

    // `$expected = $expected->inner; $expected->label = 'Z';`
    let expected = object(php_array![
        "label" => "Z",
        "inner" => object(php_array![
            "label" => "B",
            "inner" => object(php_array!["label" => "C"]),
        ]),
    ]);
    assert_equals(expected.clone(), get(&container, "stack_d"), "stack_d");

    let expected = object(php_array!["label" => "Y", "inner" => expected]);
    assert_equals(expected, get(&container, "stack_e"), "stack_e");
}

#[test]
fn testStackDecorates() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "stack_decorates.yaml").unwrap();

    compile(&container).unwrap();

    let expected = object(php_array![
        "label" => "A",
        "inner" => object(php_array![
            "label" => "B",
            "inner" => object(php_array!["label" => "original"]),
        ]),
    ]);
    assert_equals(expected, get(&container, "original_service"), "");
}

#[test]
fn testStackDecoratesTag() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "stack_decorates_tag.yaml").unwrap();

    compile(&container).unwrap();

    let expected = |label: &str| {
        object(php_array![
            "label" => "A",
            "inner" => object(php_array![
                "label" => "B",
                "inner" => object(php_array!["label" => label]),
            ]),
        ])
    };
    assert_equals(expected("foo"), get(&container, "foo"), "foo");
    assert_equals(expected("bar"), get(&container, "bar"), "bar");
}

#[test]
fn testCaseSensitivity() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "services_case.yml").unwrap();
    compile(&container).unwrap();

    {
        let container = container.lock().unwrap();
        assert!(container.has("bar"));
        assert!(container.has("BAR"));
        assert!(!container.has("baR"));
    }
    let upper = get(&container, "BAR");
    let lower = get(&container, "bar");
    assert!(!upper.identical(&lower));
    let arguments = property(&upper, "arguments");
    assert!(property(&arguments, "bar").identical(&lower));
    assert!(property(&upper, "bar").identical(&lower));
}

#[test]
fn testOverriddenDefaultsBindings() {
    let Some((container, loader)) = set_up() else {
        return;
    };
    load(&loader, "defaults_bindings.yml").unwrap();
    load(&loader, "defaults_bindings2.yml").unwrap();

    ResolveBindingsPass::new()
        .process(&mut container.lock().unwrap())
        .unwrap();

    assert!(Value::from("overridden").identical(&property(&get(&container, "bar"), "quz")));
}

/// Fixtures/php/simple.php: `$container->setParameter('foo', 'foo');`.
fn simple_php() -> PhpFile {
    PhpFile::new(|scope| {
        scope
            .container
            .lock()
            .unwrap()
            .set_parameter("foo", "foo")?;
        Ok(Returned::Nothing)
    })
}

/// `preg_match()` of a pattern made of these literal parts joined by
/// `.+` (one or more characters other than a line break), anchored at
/// both ends.
fn matches_pattern(text: &str, parts: &[&str]) -> bool {
    let Some((first, rest)) = parts.split_first() else {
        return text.is_empty();
    };
    let Some(tail) = text.strip_prefix(first) else {
        return false;
    };
    if rest.is_empty() {
        return tail.is_empty();
    }
    (1..=tail.len())
        .filter(|&at| tail.is_char_boundary(at))
        .take_while(|&at| !tail[..at].contains('\n'))
        .any(|at| matches_pattern(&tail[at..], rest))
}

#[track_caller]
fn assert_matches(text: &str, parts: &[&str], message: &str) {
    assert!(matches_pattern(text, parts), "{message}: {text:?}");
}

#[test]
fn testLoadImports() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let php = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new([format!("{fixtures}/php")])),
        None,
        false,
    );
    php.register(&format!("{fixtures}/php/simple.php"), simple_php());
    let loader = loader(&container, &format!("{fixtures}/yaml"), None);
    let resolver = LoaderResolver::new(vec![
        IniFileLoader::new(
            container.clone(),
            Arc::new(FileLocator::new([format!("{fixtures}/ini")])),
            None,
            false,
        ),
        php,
        loader.clone(),
    ]);
    loader.set_resolver(resolver);
    load(&loader, "services4.yml").unwrap();

    let actual = parameters(&container);
    let expected_keys = [
        "foo",
        "values",
        "bar",
        "escape",
        "foo_bar",
        "mixedcase",
        "imported_from_ini",
        "with_wrong_ext",
    ];

    assert_equals(
        Value::Array(PhpArray::list(expected_keys.map(Value::from))),
        Value::Array(PhpArray::list(actual.keys().map(|k| {
            Value::from(String::from_utf8_lossy(&k.bytes()).into_owned())
        }))),
        "->load() imports and merges imported files",
    );
    assert!(Value::Bool(true).identical(actual.get(&Key::from("imported_from_ini")).unwrap()));

    // Bad import throws no exception due to ignore_errors value.
    load(&loader, "services4_bad_import.yml").unwrap();

    // Bad import with nonexistent file throws no exception due to ignore_errors: not_found value.
    load(&loader, "services4_bad_import_file_not_found.yml").unwrap();

    let e = load(&loader, "services4_bad_import_with_errors.yml").unwrap_err();
    assert!(
        loader_support::instance_of(
            &e,
            "Symfony\\Component\\Config\\Exception\\LoaderLoadException"
        ),
        "->load() throws a LoaderLoadException if the imported yaml file does not exist"
    );
    assert_matches(
        &message(&e),
        &[
            "The file \"foo_fake.yml\" does not exist (in: ",
            ") in foo_fake.yml (which is being imported from \"",
            "services4_bad_import_with_errors.yml\").",
        ],
        "->load() throws a LoaderLoadException if the imported yaml file does not exist",
    );
    let e = e.get_previous().unwrap();
    assert!(
        loader_support::instance_of(
            e,
            "Symfony\\Component\\Config\\Exception\\FileLocatorFileNotFoundException"
        ),
        "->load() throws a FileLocatorFileNotFoundException if the imported yaml file does not exist"
    );
    assert_matches(
        &message(e),
        &["The file \"foo_fake.yml\" does not exist (in: ", ")."],
        "->load() throws a FileLocatorFileNotFoundException if the imported yaml file does not exist",
    );

    let e = load(&loader, "services4_bad_import_nonvalid.yml").unwrap_err();
    assert!(
        loader_support::instance_of(
            &e,
            "Symfony\\Component\\Config\\Exception\\LoaderLoadException"
        ),
        "->load() throws a LoaderLoadException if the tag in the imported yaml file is not valid"
    );
    assert_matches(
        &message(&e),
        &[
            "The service file \"",
            "nonvalid2.yml\" is not valid. It should contain an array in ",
            "nonvalid2.yml (which is being imported from \"",
            "services4_bad_import_nonvalid.yml\").",
        ],
        "->load() throws a LoaderLoadException if the tag in the imported yaml file is not valid",
    );
    let e = e.get_previous().unwrap();
    assert!(
        loader_support::instance_of(e, "InvalidArgumentException"),
        "->load() throws an InvalidArgumentException if the tag in the imported yaml file is not valid"
    );
    assert_matches(
        &message(e),
        &[
            "The service file \"",
            "nonvalid2.yml\" is not valid. It should contain an array.",
        ],
        "->load() throws an InvalidArgumentException if the tag in the imported yaml file is not valid",
    );
}
