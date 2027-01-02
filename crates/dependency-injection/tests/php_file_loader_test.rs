//! Tests/Loader/PhpFileLoaderTest.php at symfony/dependency-injection
//! v8.2.2. Names and assertions are PHPUnit's; a data provider's rows
//! run in a loop. Each PHP file of `Fixtures/config` the tests load is
//! ported below as a Rust function ([`fixture_files`]), registered on
//! the loader under the file's path; the fixture classes are class
//! metadata (`loader_support::registry()` plus the few this file adds).
//! `assertStringMatchesFormatFile()` is checked with its `%s` read as
//! the anonymous services' hash. Tests skip, with a note, when
//! `upstream/` is not fetched.
//!
//! n/a: testConfigServices, testConfigServiceClosure and testNamedClosure
//! only compare the PHP text that `PhpDumper` writes; the Rust emitter
//! replaces `PhpDumper` (owner, December 16).
//!
//! Upstream: symfony/dependency-injection Tests/Loader/PhpFileLoaderTest.php
#![allow(non_snake_case, clippy::unwrap_used, clippy::too_many_lines)]

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::vectors::phpunit_equals;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::argument::{LazyProxyArgument, ServiceLocatorArgument};
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use php2rs_rustfony_dependency_injection::dumper::{DumperInterface, YamlDumper};
use php2rs_rustfony_dependency_injection::extension::ExtensionInterface;
use php2rs_rustfony_dependency_injection::loader::configurator::{
    App, ContainerConfigurator, closure, env, expr, inline_service, lazy_proxy, service,
    service_locator, tagged_iterator, tagged_locator,
};
use php2rs_rustfony_dependency_injection::loader::{
    ConfigCallable, IgnoreErrors, PhpFile, PhpFileLoader, Returned, SharedContainer, shared,
};
use php2rs_rustfony_dependency_injection::{
    ContainerBuilder, Definition, InvalidBehavior, Reference, Result,
};
use symfony_config::FileLocator;
use symfony_config::loader::LoaderInterface;

use crate::loader_support::{self, assert_error, f};

const PROTOTYPE: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype";
const CONFIGURATOR_NS: &str = "Symfony\\Component\\DependencyInjection\\Loader\\Configurator\\";
const STATIC_CONSTRUCTOR: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Prototype\\StaticConstructor\\";

fn foo() -> String {
    format!("{PROTOTYPE}\\Foo")
}

/// `\AcmeExtension`: stores its configs in `acme.configs`.
struct AcmeExtension;

impl ExtensionInterface for AcmeExtension {
    fn class(&self) -> &'static str {
        "AcmeExtension"
    }

    fn load(&self, configs: &[Value], configuration: &mut ContainerBuilder) -> Result<()> {
        let list = PhpArray::list(configs.iter().cloned());
        configuration.set_parameter("acme.configs", Value::Array(list))?;
        Ok(())
    }

    fn get_alias(&self) -> String {
        "acme".to_string()
    }
}

/// The fixture classes the configuration files name.
fn classes() -> Arc<ClassRegistry> {
    let mut r = Arc::unwrap_or_clone(loader_support::registry());
    let param = ParameterMetadata::new;
    let optional = |name: &str, type_: Option<&str>| param(name, type_).with_default(Value::Null);
    let mut foo_class = ClassMetadata::class(&foo())
        .with_interfaces(&[
            &f("Prototype\\FooInterface"),
            &f("Prototype\\Sub\\BarInterface"),
        ])
        .with_method(MethodMetadata::public("__construct").with_parameters(vec![
            optional("bar", None),
            optional("foo", Some("?iterable")),
            optional("baz", Some("?object")),
        ]))
        .with_method(
            MethodMetadata::public("setFoo").with_parameters(vec![param("foo", Some("self"))]),
        );
    foo_class.attributes = loader_support::registry()
        .class(&foo())
        .map_or_else(Vec::new, |c| c.attributes.clone());
    r.add_class(foo_class);
    r.add_class(ClassMetadata::class("stdClass"));
    r.add_class(ClassMetadata::class(&f("StdClassDecorator")).with_method(
        MethodMetadata::public("__construct").with_parameters(vec![param("foo", Some("stdClass"))]),
    ));
    r.add_class(ClassMetadata::interface(&f("BarInterface")));
    r.add_class(ClassMetadata::class(&f("Bar")).with_interfaces(&[&f("BarInterface")]));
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
    r.add_class(ClassMetadata::class("App\\BarService"));
    r.add_class(
        ClassMetadata::class(&f("FooClassWithEnumAttribute")).with_method(
            MethodMetadata::public("__construct")
                .with_parameters(vec![param("bar", Some(&f("FooUnitEnum")))]),
        ),
    );
    r.add_class(
        ClassMetadata::class(&format!(
            "{STATIC_CONSTRUCTOR}PrototypeStaticConstructorAsArgument"
        ))
        .with_method(
            MethodMetadata::public("__construct").with_parameters(vec![param(
                "prototypeStaticConstructor",
                Some(&format!("{STATIC_CONSTRUCTOR}PrototypeStaticConstructor")),
            )]),
        ),
    );
    Arc::new(r)
}

fn container() -> SharedContainer {
    let mut container = ContainerBuilder::new();
    container.set_class_registry(classes());
    shared(container)
}

/// `new PhpFileLoader($container, new FileLocator($paths), $env,
/// $prepend)`, with the ported fixture files.
fn loader(
    container: &SharedContainer,
    paths: &[String],
    env: Option<&str>,
    prepend: bool,
    fixtures: &str,
) -> Arc<PhpFileLoader> {
    let loader = PhpFileLoader::new(
        container.clone(),
        Arc::new(FileLocator::new(paths.iter().cloned())),
        env,
        prepend,
    );
    for (name, file) in fixture_files() {
        loader.register(&format!("{fixtures}/config/{name}.php"), file);
    }
    loader.register(&format!("{fixtures}/php/simple.php"), simple());
    loader
}

fn load(
    loader: &PhpFileLoader,
    resource: &str,
) -> std::result::Result<Value, symfony_config::Error> {
    loader.load(&Value::from(resource), None)
}

fn compile(container: &SharedContainer) -> Result<()> {
    container.lock().unwrap().compile(false)
}

/// `function (ContainerConfigurator $c) { ... }`.
fn configure(
    body: impl Fn(&ContainerConfigurator) -> Result<()> + Send + Sync + 'static,
) -> PhpFile {
    PhpFile::callable(ConfigCallable::new(move |a| body(&a.configurator)))
}

/// Fixtures/php/simple.php: `$container->setParameter('foo', 'foo');`.
fn simple() -> PhpFile {
    PhpFile::new(|scope| {
        scope
            .container
            .lock()
            .unwrap()
            .set_parameter("foo", "foo")?;
        Ok(Returned::Nothing)
    })
}

/// basic.php and object.php.
fn basic(c: &ContainerConfigurator) -> Result<()> {
    let mut s = c.services()?.defaults().public()?;
    s.set(Some("App\\BarService"), None)?
        .args(php_array![inline_service(Some("FooClass"))])?;
    Ok(())
}

/// `defaults.php` and `inline_binding.php` (`inline` adds the `$baz`
/// binding).
fn defaults(c: &ContainerConfigurator, inline: bool) -> Result<()> {
    c.import("basic.php", None, IgnoreErrors::Bool(false), &Value::Null)?;

    let mut s = c
        .services()?
        .defaults()
        .public()?
        .private()?
        .autoconfigure(true)?
        .autowire(true)?
        .tag("t", php_array!["a" => "b"])?
        .bind(&foo(), service("bar"))?
        .bind(
            "iterable $foo",
            tagged_iterator("foo", None, PhpArray::new(), true),
        )?;
    if inline {
        s = s.bind("object $baz", inline_service(Some("Baz")))?;
    }
    let mut s = s.public()?;

    s.set(Some(&foo()), None)?
        .args(php_array![service("bar")])?
        .public()?;
    s.set(Some("bar"), Some(&foo()))?
        .call("setFoo", PhpArray::new(), false)?
        .autoconfigure(false)?;
    Ok(())
}

/// `prototype.php` and `prototype_array.php`.
fn prototype(c: &ContainerConfigurator, excludes: &[&str]) -> Result<()> {
    let mut di = c.services()?.defaults().tag("baz", PhpArray::new())?;
    di.load(&format!("{PROTOTYPE}\\"), "../Prototype")?
        .public()?
        .autoconfigure(true)?
        .exclude(excludes.iter().copied())
        .factory("f")?
        .deprecate("vendor/package", "1.1", "%service_id%")?
        .args(php_array![0])?
        .args(php_array![1])?
        .autoconfigure(false)?
        .tag("foo", PhpArray::new())?
        .parent("foo")?;
    di.set(Some("foo"), None)?
        .lazy(true)?
        .r#abstract(true)?
        .public()?;
    di.get(&foo())?.lazy(false)?;
    Ok(())
}

/// The ported files of `Fixtures/config`, by name.
fn fixture_files() -> Vec<(&'static str, PhpFile)> {
    vec![
        ("basic", configure(basic)),
        ("object", configure(basic)),
        ("defaults", configure(|c| defaults(c, false))),
        ("inline_binding", configure(|c| defaults(c, true))),
        (
            "instanceof",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;
                s.instanceof(&foo())
                    .property("p", 0)?
                    .call("setFoo", php_array![service("foo")], false)?
                    .tag("tag", php_array!["k" => "v"])?
                    .share(false)?
                    .lazy(true)?
                    .configurator("c")?
                    .property("p", 1)?;

                s.load(&format!("{PROTOTYPE}\\"), "../Prototype")?
                    .exclude(["../Prototype/*/*"]);

                s.set(Some("foo"), Some("App\\FooService"))?;
                Ok(())
            }),
        ),
        (
            "prototype",
            configure(|c| {
                prototype(
                    c,
                    &[
                        "../Prototype/{OtherDir,BadClasses,BadAttributes,SinglyImplementedInterface,StaticConstructor}",
                    ],
                )
            }),
        ),
        (
            "prototype_array",
            configure(|c| {
                prototype(
                    c,
                    &[
                        "../Prototype/OtherDir",
                        "../Prototype/BadClasses",
                        "../Prototype/BadAttributes",
                        "../Prototype/SinglyImplementedInterface",
                        "../Prototype/StaticConstructor",
                    ],
                )
            }),
        ),
        (
            "child",
            configure(|c| {
                c.services()?
                    .set(Some("bar"), Some("Class1"))?
                    .public()?
                    .set(Some("App\\BarService"), None)?
                    .public()?
                    .r#abstract(true)?
                    .lazy(true)?
                    .set(Some("foo"), None)?
                    .parent("App\\BarService")?
                    .public()?
                    .decorate(
                        Some("bar"),
                        Some("b"),
                        1,
                        php2rs_rustfony_dependency_injection::InvalidBehavior::Exception,
                    )?
                    .args(php_array![service("b")])?
                    .class(Some("Class2"))?
                    .file("file.php")?
                    .parent("bar")?
                    .parent("App\\BarService")?;
                Ok(())
            }),
        ),
        (
            "php7",
            configure(|c| {
                c.parameters().invoke("foo", "Foo")?.invoke("bar", "Bar")?;
                c.services()?
                    .defaults()
                    .public()?
                    .set(Some(&foo()), None)?
                    .arg("$bar", service("bar"))?
                    .public()?
                    .set(Some("bar"), Some(&foo()))?
                    .call("setFoo", PhpArray::new(), false)?;
                Ok(())
            }),
        ),
        (
            "anonymous",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;

                s.set(Some("decorated"), Some("stdClass"))?;

                s.set(None, Some(&f("StdClassDecorator")))?
                    .decorate(
                        Some("decorated"),
                        Some("decorator42"),
                        0,
                        php2rs_rustfony_dependency_injection::InvalidBehavior::Exception,
                    )?
                    .args(php_array![service("decorator42")])?;

                s.set(Some("listener_aggregator"), Some("Bar\\FooClass"))?
                    .public()?
                    .args(php_array![tagged_iterator(
                        "listener",
                        None,
                        PhpArray::new(),
                        true
                    )])?;

                s.set(None, Some("stdClass"))?
                    .tag("listener", PhpArray::new())?;
                Ok(())
            }),
        ),
        (
            "lazy_fqcn",
            configure(|c| {
                let mut di = c.services()?.defaults().public()?;
                di.set(Some("foo"), Some("stdClass"))?
                    .lazy("SomeInterface")?;
                Ok(())
            }),
        ),
        (
            "remove",
            configure(|c| {
                let services = c.services()?.defaults().public()?;
                let mut services = services;
                services
                    .set(Some("foo"), Some(&format!("{CONFIGURATOR_NS}FooService")))?
                    .remove("foo")?
                    .set(Some("baz"), Some(&format!("{CONFIGURATOR_NS}BazService")))?
                    .alias("baz-alias", "baz")?
                    .remove("baz-alias")?
                    .remove("bat"); // noop
                Ok(())
            }),
        ),
        (
            "config_builder",
            PhpFile::array(|| {
                php_array![
                    "imports" => php_array!["nested_config_builder.php"],
                    "acme" => php_array!["color" => "blue"],
                ]
            }),
        ),
        (
            "nested_config_builder",
            PhpFile::array(|| php_array!["acme" => php_array!["color" => "red"]]),
        ),
        (
            "expression_factory",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;

                s.set(Some("foo"), Some("Bar\\FooClass"))?;
                s.set(Some("bar"), Some("Bar\\FooClass"))?
                    .factory(expr("service(\"foo\").getInstance()"))?;
                Ok(())
            }),
        ),
        (
            "static_constructor",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;
                s.set(Some("foo"), Some("Bar\\FooClass"))?
                    .constructor("getInstance")?;
                Ok(())
            }),
        ),
        (
            "inline_static_constructor",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;
                s.set(
                    Some("foo"),
                    Some(&format!(
                        "{STATIC_CONSTRUCTOR}PrototypeStaticConstructorAsArgument"
                    )),
                )?
                .args(php_array![
                    inline_service(Some(&format!(
                        "{STATIC_CONSTRUCTOR}PrototypeStaticConstructor"
                    )))
                    .constructor("create")?
                ])?;
                Ok(())
            }),
        ),
        (
            "instanceof_static_constructor",
            configure(|c| {
                let mut s = c.services()?.defaults().public()?;
                s.instanceof(&format!(
                    "{STATIC_CONSTRUCTOR}PrototypeStaticConstructorInterface"
                ))
                .constructor("create")?;

                s.set(
                    Some("foo"),
                    Some(&format!("{STATIC_CONSTRUCTOR}PrototypeStaticConstructor")),
                )?;
                Ok(())
            }),
        ),
        (
            "scalar_extension_config",
            configure(|c| c.extension("acme", "from the DSL", false)),
        ),
        (
            "scalar_extension_config_returned",
            PhpFile::array(|| php_array!["acme" => "from a returned array"]),
        ),
        (
            "instanceof_factory",
            PhpFile::array(|| {
                php_array![
                    "services" => php_array![
                        "_defaults" => php_array!["public" => true],
                        "_instanceof" => php_array![
                            f("BarInterface") => php_array![
                                "factory" => php_array![service(&f("BarFactory")), "getDefaultBar"],
                                "tags" => php_array!["bar"],
                            ],
                        ],
                        f("Bar") => Value::Null,
                        f("BarFactory") => php_array![
                            "arguments" => php_array![
                                tagged_iterator("bar", None, PhpArray::new(), true)
                            ],
                        ],
                    ],
                ]
            }),
        ),
        (
            "services_with_lazy_proxy_argument",
            configure(|c| {
                let services = c.services()?;

                services.set(Some("foo_service"), Some("stdClass"))?;

                services
                    .set(Some("bar_service"), Some("ArrayObject"))?
                    .args(php_array![
                        lazy_proxy("foo_service", PhpArray::new()),
                        lazy_proxy("foo_service", "SomeInterface"),
                        lazy_proxy(
                            "foo_service",
                            php_array!["SomeInterface", "AnotherInterface"]
                        ),
                    ])?;
                Ok(())
            }),
        ),
        (
            "services_with_lazy_proxy_invalid_behavior",
            configure(|c| {
                let services = c.services()?;

                services.set(Some("foo_service"), Some("stdClass"))?;

                services
                    .set(Some("bar_service"), Some("ArrayObject"))?
                    .args(php_array![
                        lazy_proxy("foo_service", PhpArray::new()).ignore_on_invalid(),
                        lazy_proxy("foo_service", PhpArray::new()).null_on_invalid(),
                        lazy_proxy("foo_service", PhpArray::new()).ignore_on_uninitialized(),
                        lazy_proxy("foo_service", "SomeInterface").ignore_on_invalid(),
                        lazy_proxy(
                            "foo_service",
                            php_array!["SomeInterface", "AnotherInterface"]
                        )
                        .null_on_invalid(),
                    ])?;
                Ok(())
            }),
        ),
        (
            "closure",
            configure(|c| {
                c.services()?
                    .set(Some("closure_property"), Some("stdClass"))?
                    .public()?
                    .property("foo", closure(service("bar"))?)?
                    .set(Some("bar"), Some("stdClass"))?;
                Ok(())
            }),
        ),
        (
            "from_callable",
            configure(|c| {
                c.services()?
                    .set(Some("from_callable"), Some("stdClass"))?
                    .from_callable(php_array![service("bar"), "do"])?
                    .public()?
                    .set(Some("bar"), Some("stdClass"))?;
                Ok(())
            }),
        ),
        (
            "env_param",
            PhpFile::callable(ConfigCallable::with_parameters(
                &[
                    (ContainerConfigurator::CLASS, "container"),
                    ("string", "env"),
                ],
                |a| {
                    let color = if a.env.as_deref() == Some("prod") {
                        "blue"
                    } else {
                        "red"
                    };
                    a.configurator
                        .extension("acme", php_array!["color" => color], false)
                },
            )),
        ),
        (
            "array_config",
            PhpFile::array(|| {
                php_array![
                    "parameters" => php_array!["foo" => "bar"],
                    "services" => php_array![
                        "_defaults" => php_array!["public" => true],
                        f("Bar") => Value::Null,
                        "my_service" => php_array![
                            "class" => f("Bar"),
                            "arguments" => php_array!["%foo%"],
                        ],
                    ],
                ]
            }),
        ),
        (
            "object_array_config",
            PhpFile::array(|| {
                php_array![
                    "parameters" => php_array!["foo" => "bar"],
                    "services" => php_array![
                        "_defaults" => php_array!["public" => true],
                        f("Bar") => Value::Null,
                        "my_service" => php_array![
                            "class" => f("Bar"),
                            "arguments" => php_array!["%foo%"],
                        ],
                    ],
                ]
            }),
        ),
        (
            "array_config_alias",
            PhpFile::array(|| {
                php_array![
                    "services" => php_array![
                        "_defaults" => php_array!["public" => true],
                        f("Bar") => Value::Null,
                        f("BarInterface") => service(&f("Bar")),
                        "expression_factory" => php_array![
                            "class" => f("Bar"),
                            "factory" => expr("service(\"bar_factory\").getDefaultBar()"),
                        ],
                        "stack" => php_array![
                            "public" => true,
                            "stack" => php_array![
                                php_array![
                                    "class" => "stdClass",
                                    "arguments" => php_array![service(".inner")],
                                ],
                                service(&f("Bar")),
                            ],
                        ],
                    ],
                ]
            }),
        ),
        (
            "array_config_tagged_iterator",
            PhpFile::array(|| {
                php_array![
                    "services" => php_array![
                        "_defaults" => php_array![
                            "public" => true,
                            "autowire" => true,
                            "bind" => php_array![
                                "iterable $foo" => tagged_iterator("app.rule", None, PhpArray::new(), true),
                            ],
                        ],
                        foo() => Value::Null,
                        "bar" => php_array![
                            "class" => foo(),
                            "arguments" => php_array![
                                "$foo" => tagged_iterator("app.handler", None, PhpArray::new(), true),
                                "$baz" => tagged_locator("app.handler", None, PhpArray::new(), true),
                            ],
                        ],
                    ],
                ]
            }),
        ),
        (
            "return_when_env",
            PhpFile::array(|| {
                php_array![
                    "when@prod" => php_array![
                        "parameters" => php_array!["foo_param" => "bar_value"],
                        "services" => php_array![
                            "_defaults" => php_array!["public" => true],
                            f("Bar") => Value::Null,
                            "my_service" => php_array![
                                "class" => f("Bar"),
                                "arguments" => php_array!["%foo_param%"],
                            ],
                        ],
                    ],
                ]
            }),
        ),
        (
            "resource_tags",
            configure(|c| {
                let services = c.services()?;
                services
                    .set(Some("foo"), Some("stdClass"))?
                    .resource_tag("my.tag", php_array!["foo" => "bar"])?
                    .resource_tag("another.tag", PhpArray::new())?;
                Ok(())
            }),
        ),
        (
            "services_autoconfigure_with_parent",
            configure(|c| {
                c.services()?
                    .defaults()
                    .public()?
                    .set(Some("parent_service"), Some("stdClass"))?
                    .set(Some("child_service"), None)?
                    .parent("parent_service")?
                    .autoconfigure(true)?;
                Ok(())
            }),
        ),
        (
            "array_config_factory",
            PhpFile::array(|| {
                let bar_factory = f("BarFactory");
                App::config(php_array![
                    "services" => php_array![
                        "_defaults" => php_array!["public" => true],
                        bar_factory.clone() => php_array!["arguments" => php_array![PhpArray::new()]],
                        "invokable_factory" => php_array![
                            "class" => f("Bar"),
                            "factory" => service(&bar_factory),
                        ],
                        "array_factory" => php_array![
                            "class" => f("Bar"),
                            "factory" => php_array![service(&bar_factory), "getDefaultBar"],
                        ],
                        "invokable_configurator" => php_array![
                            "class" => f("Bar"),
                            "configurator" => service(&bar_factory),
                        ],
                    ],
                ])
            }),
        ),
        (
            "factory_short_notation",
            configure(|c| {
                c.services()?
                    .set(Some("service"), Some("stdClass"))?
                    .factory("factory:method")?;
                Ok(())
            }),
        ),
        (
            "env_configurator",
            configure(|c| {
                let services = c.services()?;
                services
                    .set(Some("foo"), Some("stdClass"))?
                    .public()?
                    .args(php_array![env("CCC").int()])?;
                Ok(())
            }),
        ),
        (
            "when_env",
            PhpFile::callable(
                ConfigCallable::with_parameters(&[], |_| panic!("This code should not be run."))
                    .when("prod"),
            ),
        ),
        (
            "not_when_env",
            PhpFile::callable(
                ConfigCallable::with_parameters(&[], |_| panic!("This code should not be run."))
                    .when_not("prod"),
            ),
        ),
        (
            "when_not_when_env",
            PhpFile::callable(
                ConfigCallable::with_parameters(&[], |_| panic!("This code should not be run."))
                    .when("dev")
                    .when_not("prod"),
            ),
        ),
        (
            "services_with_service_locator_argument",
            configure(|c| {
                let mut services = c.services()?.defaults().public()?;

                services.set(Some("foo_service"), Some("stdClass"))?;

                services.set(Some("bar_service"), Some("stdClass"))?;

                services
                    .set(
                        Some("locator_dependent_service_indexed"),
                        Some("ArrayObject"),
                    )?
                    .args(php_array![service_locator(php_array![
                        "foo" => service("foo_service"),
                        "bar" => service("bar_service"),
                    ])?])?;

                services
                    .set(
                        Some("locator_dependent_service_not_indexed"),
                        Some("ArrayObject"),
                    )?
                    .args(php_array![service_locator(php_array![
                        service("foo_service"),
                        service("bar_service"),
                    ])?])?;

                let mut mixed = PhpArray::new();
                mixed.insert("foo", Value::from(service("foo_service")));
                mixed.insert(0, Value::from(service("bar_service")));
                services
                    .set(Some("locator_dependent_service_mixed"), Some("ArrayObject"))?
                    .args(php_array![service_locator(mixed)?])?;

                services
                    .set(
                        Some("locator_dependent_inline_service"),
                        Some("ArrayObject"),
                    )?
                    .args(php_array![service_locator(php_array![
                        "foo" => inline_service(Some("stdClass")),
                        "bar" => inline_service(Some("stdClass")),
                    ])?])?;
                Ok(())
            }),
        ),
        (
            "array_env_configurator",
            PhpFile::array(|| php_array!["acme" => php_array!["color" => env("COLOR")]]),
        ),
        (
            "instanceof_import_parent",
            PhpFile::callable(ConfigCallable::with_parameters(
                &[
                    (ContainerConfigurator::CLASS, "container"),
                    (
                        "Symfony\\Component\\DependencyInjection\\Loader\\PhpFileLoader",
                        "loader",
                    ),
                ],
                |a| {
                    let services = a.configurator.services()?;

                    services
                        .instanceof("stdClass")
                        .tag("foo_tag", PhpArray::new())?;

                    services.set(Some("service_before"), Some("stdClass"))?;

                    a.loader
                        .file_loader()
                        .import(
                            &Value::from("instanceof_import_child.php"),
                            None,
                            IgnoreErrors::Bool(false),
                            None,
                            &Value::Null,
                        )
                        .map_err(|e| {
                            php2rs_rustfony_dependency_injection::loader::from_config_error(&e)
                        })?;

                    services.set(Some("service_after"), Some("stdClass"))?;
                    Ok(())
                },
            )),
        ),
        ("instanceof_import_child", configure(|_| Ok(()))),
        ("stack", configure(stack)),
        (
            "stack_decorates",
            configure(|c| {
                let services = c.services()?;

                services
                    .set(Some("original_service"), Some("stdClass"))?
                    .public()?
                    .property("label", "original")?;

                services.stack("my_stack", &decorator_layers())?.decorate(
                    Some("original_service"),
                    None,
                    0,
                    InvalidBehavior::Exception,
                )?;
                Ok(())
            }),
        ),
        (
            "stack_decorates_tag",
            configure(|c| {
                let services = c.services()?;

                services
                    .set(Some("foo"), Some("stdClass"))?
                    .public()?
                    .tag("my_tag", PhpArray::new())?
                    .property("label", "foo")?;

                services
                    .set(Some("bar"), Some("stdClass"))?
                    .public()?
                    .tag("my_tag", PhpArray::new())?
                    .property("label", "bar")?;

                services
                    .stack("my_stack", &decorator_layers())?
                    .decorate_tag("my_tag", 0, InvalidBehavior::Exception)?;
                Ok(())
            }),
        ),
    ]
}

/// `inline_service('stdClass')->property('label', $label)`, with
/// `->property('inner', service('.inner'))` when it decorates.
fn layer(label: &str, decorates: bool) -> Result<Value> {
    let layer = inline_service(Some("stdClass")).property("label", label)?;
    Ok(if decorates {
        layer.property("inner", service(".inner"))?.into()
    } else {
        layer.into()
    })
}

/// The A and B layers of `stack_decorates.php` and `stack_decorates_tag.php`.
fn decorator_layers() -> PhpArray {
    PhpArray::list([layer("A", true).unwrap(), layer("B", true).unwrap()])
}

/// Fixtures/config/stack.php.
fn stack(c: &ContainerConfigurator) -> Result<()> {
    let services = c.services()?;

    services
        .stack(
            "stack_a",
            &PhpArray::list([layer("A", true)?, layer("B", true)?, layer("C", false)?]),
        )?
        .public()?;

    services.stack(
        "stack_abstract",
        &PhpArray::list([layer("A", true)?, layer("B", true)?]),
    )?;

    services
        .stack(
            "stack_b",
            &PhpArray::list([service("stack_abstract").into(), layer("C", false)?]),
        )?
        .public()?;

    services
        .stack(
            "stack_c",
            &PhpArray::list([layer("Z", true)?, service("stack_a").into()]),
        )?
        .public()?;

    services
        .stack(
            "stack_d",
            &PhpArray::list([
                inline_service(None)
                    .parent("stack_abstract")?
                    .property("label", "Z")?
                    .into(),
                layer("C", false)?,
            ]),
        )?
        .public()?;
    Ok(())
}

#[test]
fn testSupports() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let loader = loader(&container(), &[], None, false, &fixtures);

    assert!(
        loader.supports(&Value::from("foo.php"), None),
        "->supports() returns true if the resource is loadable"
    );
    assert!(
        !loader.supports(&Value::from("foo.foo"), None),
        "->supports() returns false if the resource is not loadable"
    );
    assert!(
        loader.supports(&Value::from("with_wrong_ext.yml"), Some(b"php")),
        "->supports() returns true if the resource with forced type is loadable"
    );
}

#[test]
fn testLoad() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);

    load(&loader, &format!("{fixtures}/php/simple.php")).unwrap();

    assert_eq!(
        Value::from("foo"),
        container.lock().unwrap().get_parameter("foo").unwrap(),
        "->load() loads a PHP file resource"
    );
}

fn acme_container() -> SharedContainer {
    let container = container();
    container
        .lock()
        .unwrap()
        .register_extension(Arc::new(AcmeExtension));
    container
}

#[test]
fn testPrependExtensionConfigWithLoadMethod() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = acme_container();
    container
        .lock()
        .unwrap()
        .prepend_extension_config("acme", php_array!["foo" => "bar"]);
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        Some("prod"),
        true,
        &fixtures,
    );
    load(&loader, "config_builder.php").unwrap();

    let expected = vec![
        Value::from(php_array!["color" => "red"]),
        Value::from(php_array!["color" => "blue"]),
        Value::from(php_array!["foo" => "bar"]),
    ];
    assert_eq!(
        expected,
        container.lock().unwrap().get_extension_config("acme")
    );
}

#[test]
fn testPrependExtensionConfigWithImportMethod() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = acme_container();
    container
        .lock()
        .unwrap()
        .prepend_extension_config("acme", php_array!["foo" => "bar"]);
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        Some("prod"),
        true,
        &fixtures,
    );
    loader
        .file_loader()
        .import(
            &Value::from("config_builder.php"),
            None,
            IgnoreErrors::Bool(false),
            None,
            &Value::Null,
        )
        .unwrap();

    let expected = vec![
        Value::from(php_array!["color" => "red"]),
        Value::from(php_array!["color" => "blue"]),
        Value::from(php_array!["foo" => "bar"]),
    ];
    assert_eq!(
        expected,
        container.lock().unwrap().get_extension_config("acme")
    );
}

#[test]
fn testExtensionWithScalarConfig() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = acme_container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        None,
        false,
        &fixtures,
    );
    load(&loader, "scalar_extension_config.php").unwrap();
    load(&loader, "scalar_extension_config_returned.php").unwrap();

    assert_eq!(
        vec![
            Value::from("from the DSL"),
            Value::from("from a returned array"),
        ],
        container.lock().unwrap().get_extension_config("acme")
    );
}

/// `assertEquals()`.
#[track_caller]
fn assert_equals(expected: impl Into<Value>, actual: impl Into<Value>) {
    let (expected, actual) = (expected.into(), actual.into());
    assert!(
        phpunit_equals(&expected, &actual),
        "expected {expected:?}, got {actual:?}"
    );
}

/// `assertStringMatchesFormatFile()`: the fixtures' only placeholder is
/// `%s`, one or more characters other than a line break.
fn assert_matches_format(expected: &str, actual: &str, file: &str) {
    fn matches(parts: &[&str], text: &str) -> bool {
        let Some((first, rest)) = parts.split_first() else {
            return text.is_empty();
        };
        let Some(text) = text.strip_prefix(first) else {
            return false;
        };
        if rest.is_empty() {
            return text.is_empty();
        }
        let line = text.find(['\r', '\n']).unwrap_or(text.len());
        (1..=line)
            .filter(|n| text.is_char_boundary(*n))
            .any(|n| matches(rest, &text[n..]))
    }
    let parts: Vec<&str> = expected.split("%s").collect();
    assert!(
        matches(&parts, actual),
        "{file}: expected\n{expected}\ngot\n{actual}"
    );
}

#[test]
fn testConfig() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    for file in [
        "basic",
        "object",
        "defaults",
        "instanceof",
        "prototype",
        "prototype_array",
        "child",
        "php7",
        "anonymous",
        "lazy_fqcn",
        "inline_binding",
        "remove",
        "config_builder",
        "expression_factory",
        "static_constructor",
        "inline_static_constructor",
        "instanceof_static_constructor",
        "instanceof_factory",
        "closure",
        "from_callable",
        "env_param",
        "array_config",
        "array_config_alias",
        "array_config_tagged_iterator",
        "object_array_config",
        "return_when_env",
    ] {
        let container = acme_container();
        let loader = loader(&container, &[], Some("prod"), false, &fixtures);
        load(&loader, &format!("{fixtures}/config/{file}.php"))
            .unwrap_or_else(|e| panic!("{file}: {}", loader_support::message(&e)));

        compile(&container).unwrap_or_else(|e| panic!("{file}: {}", e.message()));

        let mut container = container.lock().unwrap();
        let dumped = YamlDumper::new(&mut container)
            .dump(&PhpArray::new())
            .unwrap_or_else(|e| panic!("{file}: {}", e.message()));
        let dumped = String::from_utf8_lossy(dumped.as_bytes()).replace("{  }", "{}");
        let expected =
            std::fs::read_to_string(format!("{fixtures}/config/{file}.expected.yml")).unwrap();
        assert_matches_format(&expected, &dumped, file);
    }
}

#[test]
fn testConfigLazyProxyArgument() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(
        &loader,
        &format!("{fixtures}/config/services_with_lazy_proxy_argument.php"),
    )
    .unwrap();

    let proxy = |interfaces: Value| {
        LazyProxyArgument::new(Reference::new("foo_service"), &interfaces).unwrap()
    };
    assert_equals(
        php_array![
            proxy(PhpArray::new().into()),
            proxy("SomeInterface".into()),
            proxy(php_array!["SomeInterface", "AnotherInterface"].into()),
        ],
        container
            .lock()
            .unwrap()
            .get_definition("bar_service")
            .unwrap()
            .arguments(),
    );
}

#[test]
fn testConfigLazyProxyArgumentWithInvalidBehavior() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(
        &loader,
        &format!("{fixtures}/config/services_with_lazy_proxy_invalid_behavior.php"),
    )
    .unwrap();

    let proxy = |behavior: InvalidBehavior, interfaces: Value| {
        LazyProxyArgument::new(
            Reference::with_behavior("foo_service", behavior),
            &interfaces,
        )
        .unwrap()
    };
    assert_equals(
        php_array![
            proxy(InvalidBehavior::Ignore, PhpArray::new().into()),
            proxy(InvalidBehavior::Null, PhpArray::new().into()),
            proxy(InvalidBehavior::IgnoreUninitialized, PhpArray::new().into()),
            proxy(InvalidBehavior::Ignore, "SomeInterface".into()),
            proxy(
                InvalidBehavior::Null,
                php_array!["SomeInterface", "AnotherInterface"].into()
            ),
        ],
        container
            .lock()
            .unwrap()
            .get_definition("bar_service")
            .unwrap()
            .arguments(),
    );
}

#[test]
fn testResourceTags() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(&loader, &format!("{fixtures}/config/resource_tags.php")).unwrap();

    let def = container.lock().unwrap().get_definition("foo").unwrap();
    assert!(def.has_tag("container.excluded"));
    assert!(def.has_tag("my.tag"));
    assert!(def.has_tag("another.tag"));
    assert_eq!(php_array![php_array!["foo" => "bar"]], def.tag("my.tag"));
    assert_eq!(php_array![PhpArray::new()], def.tag("another.tag"));
    assert!(!def.is_abstract());
}

#[test]
fn testAnonymousServicesIdsDoNotDependOnTheProjectDirectory() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let anonymous = fixture_files()
        .into_iter()
        .find(|(name, _)| *name == "anonymous")
        .map(|(_, file)| file)
        .unwrap();
    let mut ids = Vec::new();

    for project in ["project_a", "project_b"] {
        let dir = std::env::temp_dir().join(format!(
            "sf_anonymous_services_{project}_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::copy(
            format!("{fixtures}/config/anonymous.php"),
            dir.join("config/services.php"),
        )
        .unwrap();
        let dir_str = dir.to_string_lossy().into_owned();

        let container = container();
        container
            .lock()
            .unwrap()
            .set_parameter("kernel.project_dir", dir_str.as_str())
            .unwrap();

        let loader = loader(
            &container,
            &[format!("{dir_str}/config")],
            None,
            false,
            &fixtures,
        );
        // The file locator joins the path with DIRECTORY_SEPARATOR.
        let sep = std::path::MAIN_SEPARATOR;
        loader.register(
            &format!("{dir_str}/config{sep}services.php"),
            anonymous.clone(),
        );
        let result = load(&loader, "services.php");
        std::fs::remove_dir_all(&dir).unwrap();
        result.unwrap();

        ids.push(
            container
                .lock()
                .unwrap()
                .get_definitions()
                .keys()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
        );
    }

    assert_eq!(ids[0], ids[1]);
}

#[test]
fn testAutoConfigureAndChildDefinition() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(
        &loader,
        &format!("{fixtures}/config/services_autoconfigure_with_parent.php"),
    )
    .unwrap();
    compile(&container).unwrap();

    assert!(
        container
            .lock()
            .unwrap()
            .get_definition("child_service")
            .unwrap()
            .is_autoconfigured()
    );
}

#[test]
fn testArrayConfigInvokableFactoryAndConfigurator() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(
        &loader,
        &format!("{fixtures}/config/array_config_factory.php"),
    )
    .unwrap();

    let bar_factory_ref = Value::from(Reference::new(f("BarFactory")));
    let container = container.lock().unwrap();

    let callable = |method: &str| {
        Value::Array(PhpArray::list([
            bar_factory_ref.clone(),
            Value::from(method),
        ]))
    };
    assert_equals(
        callable("__invoke"),
        container
            .get_definition("invokable_factory")
            .unwrap()
            .factory(),
    );
    assert_equals(
        callable("getDefaultBar"),
        container.get_definition("array_factory").unwrap().factory(),
    );
    assert_equals(
        callable("__invoke"),
        container
            .get_definition("invokable_configurator")
            .unwrap()
            .configurator(),
    );
}

#[test]
fn testFactoryShortNotationNotAllowed() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    let e = load(
        &loader,
        &format!("{fixtures}/config/factory_short_notation.php"),
    )
    .unwrap_err();
    assert_error(
        &e,
        &loader_support::di("InvalidArgumentException"),
        "Invalid factory \"factory:method\": the \"service:method\" notation is not available when using PHP-based DI configuration. Use \"[service('factory'), 'method']\" instead.",
    );
}

#[test]
fn testEnvConfigurator() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        Some("some-env"),
        false,
        &fixtures,
    );
    load(&loader, "env_configurator.php").unwrap();

    assert_eq!(
        Value::from("%env(int:CCC)%"),
        container
            .lock()
            .unwrap()
            .get_definition("foo")
            .unwrap()
            .argument(0)
            .unwrap()
    );
}

#[test]
fn testWhenEnv() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let loader = loader(&container(), &[], Some("dev"), false, &fixtures);

    load(&loader, &format!("{fixtures}/config/when_env.php")).unwrap();
}

#[test]
fn testNotWhenEnv() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let loader = loader(&container(), &[], Some("prod"), false, &fixtures);

    load(&loader, &format!("{fixtures}/config/not_when_env.php")).unwrap();
}

#[test]
fn testUsingBothWhenAndNotWhenEnv() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let loader = loader(&container(), &[], Some("prod"), false, &fixtures);

    let e = load(&loader, &format!("{fixtures}/config/when_not_when_env.php")).unwrap_err();
    assert_error(
        &e,
        &loader_support::di("LogicException"),
        "Using both #[When] and #[WhenNot] attributes on the same target is not allowed.",
    );
}

#[test]
fn testServiceWithServiceLocatorArgument() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(&container, &[], None, false, &fixtures);
    load(
        &loader,
        &format!("{fixtures}/config/services_with_service_locator_argument.php"),
    )
    .unwrap();
    let container = container.lock().unwrap();

    let reference = |id: &str| Value::from(Reference::new(id));
    let locator_values = |id: &str| {
        let arguments = container.get_definition(id).unwrap().arguments();
        assert_eq!(1, arguments.len());
        ServiceLocatorArgument::from_value(arguments.values().next().unwrap())
            .unwrap()
            .values()
    };

    assert_equals(
        php_array!["foo" => reference("foo_service"), "bar" => reference("bar_service")],
        locator_values("locator_dependent_service_indexed"),
    );

    assert_equals(
        php_array![reference("foo_service"), reference("bar_service")],
        locator_values("locator_dependent_service_not_indexed"),
    );

    let mut mixed = PhpArray::new();
    mixed.insert("foo", reference("foo_service"));
    mixed.insert(0, reference("bar_service"));
    assert_equals(mixed, locator_values("locator_dependent_service_mixed"));

    // assertEquals() of new Definition(\stdClass::class).
    let inline = locator_values("locator_dependent_inline_service");
    assert_eq!(2, inline.len());
    for (key, value) in inline.iter() {
        assert!(
            ["foo", "bar"]
                .contains(&String::from_utf8_lossy(&symfony_config::php::key_bytes(key)).as_ref())
        );
        let definition = Definition::from_value(value).unwrap();
        assert_eq!(Some("stdClass".to_string()), definition.class());
    }
}

#[test]
fn testArrayEnvConfigurator() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = acme_container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        Some("prod"),
        false,
        &fixtures,
    );
    load(&loader, "array_env_configurator.php").unwrap();

    let configs = container.lock().unwrap().get_extension_config("acme");
    assert!(matches!(
        configs[0]
            .as_array()
            .and_then(|config| config.get(&php2rs_compatibility_tools::value::Key::from("color"))),
        Some(Value::String(_))
    ));
}

#[test]
fn testInstanceofStateIsRestoredAfterImport() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };
    let container = container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        None,
        false,
        &fixtures,
    );
    load(&loader, "instanceof_import_parent.php").unwrap();
    let container = container.lock().unwrap();

    let conditionals_before = container
        .get_definition("service_before")
        .unwrap()
        .instanceof_conditionals();
    assert!(
        conditionals_before.contains_key(&php2rs_compatibility_tools::value::Key::from("stdClass")),
        "Pre-import definition missing instanceof rule."
    );

    let conditionals_after = container
        .get_definition("service_after")
        .unwrap()
        .instanceof_conditionals();
    assert!(
        conditionals_after.contains_key(&php2rs_compatibility_tools::value::Key::from("stdClass")),
        "Post-import definition missing instanceof rule (State corruption detected)."
    );
}

const FOO_UNIT_ENUM: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooUnitEnum";

#[test]
fn testEnumeration() {
    let Some(fixtures) = loader_support::fixtures() else {
        return;
    };

    let bar = || Value::Object(Arc::new(EnumCase::new(FOO_UNIT_ENUM, "BAR", None)));
    let foo_case = || Value::Object(Arc::new(EnumCase::new(FOO_UNIT_ENUM, "FOO", None)));
    let class = f("FooClassWithEnumAttribute");

    let container = container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        None,
        false,
        &fixtures,
    );
    let class_for_file = class.clone();
    loader.register(
        &format!("{fixtures}/config/services_with_enumeration.php"),
        configure(move |c| {
            c.parameters()
                .set("unit_enum", bar())?
                .set("enum_array", php_array![bar(), foo_case()])?;

            let services = c.services()?;

            services.defaults().public()?;

            services
                .set(
                    Some("service_container"),
                    Some("Symfony\\Component\\DependencyInjection\\ContainerInterface"),
                )?
                .synthetic(true)?;

            services
                .set(Some(&class_for_file), None)?
                .args(php_array![bar()])?;
            Ok(())
        }),
    );
    load(&loader, "services_with_enumeration.php").unwrap();

    compile(&container).unwrap();

    let definition = container.lock().unwrap().get_definition(&class).unwrap();
    assert_equals(php_array![bar()], definition.arguments());
}

/// `(object) ['label' => $label, 'inner' => $inner]`.
fn std_object(label: &str, inner: Option<Value>) -> Value {
    let mut properties = php_array!["label" => label];
    if let Some(inner) = inner {
        properties.insert("inner", inner);
    }
    StdClass::object(properties)
}

/// `$container->get($id)`.
fn get(container: &SharedContainer, id: &str) -> Value {
    container
        .lock()
        .unwrap()
        .get(id, InvalidBehavior::Exception)
        .unwrap()
        .unwrap()
}

/// `new ContainerBuilder()`, then `load($file)` and `compile()`.
fn compiled_fixture(file: &str) -> Option<SharedContainer> {
    let fixtures = loader_support::fixtures()?;
    let container = container();
    let loader = loader(
        &container,
        &[format!("{fixtures}/config")],
        None,
        false,
        &fixtures,
    );
    load(&loader, file).unwrap();
    compile(&container).unwrap();
    Some(container)
}

#[test]
fn testStack() {
    let Some(container) = compiled_fixture("stack.php") else {
        return;
    };

    let expected = std_object("A", Some(std_object("B", Some(std_object("C", None)))));
    assert_equals(expected.clone(), get(&container, "stack_a"));
    assert_equals(expected.clone(), get(&container, "stack_b"));

    let expected = std_object("Z", Some(expected));
    assert_equals(expected, get(&container, "stack_c"));

    // $expected = $expected->inner; $expected->label = 'Z';
    let expected = std_object("Z", Some(std_object("B", Some(std_object("C", None)))));
    assert_equals(expected, get(&container, "stack_d"));
}

#[test]
fn testStackDecorates() {
    let Some(container) = compiled_fixture("stack_decorates.php") else {
        return;
    };

    let expected = std_object(
        "A",
        Some(std_object("B", Some(std_object("original", None)))),
    );
    assert_equals(expected, get(&container, "original_service"));
}

#[test]
fn testStackDecoratesTag() {
    let Some(container) = compiled_fixture("stack_decorates_tag.php") else {
        return;
    };

    let expected_foo = std_object("A", Some(std_object("B", Some(std_object("foo", None)))));
    let expected_bar = std_object("A", Some(std_object("B", Some(std_object("bar", None)))));

    assert_equals(expected_foo, get(&container, "foo"));
    assert_equals(expected_bar, get(&container, "bar"));
}
