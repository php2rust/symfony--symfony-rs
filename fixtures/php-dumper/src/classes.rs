//! The classes `PhpDumperTest`'s containers create, as the class registry
//! holds them: upstream's fixture classes with the Rust code of their
//! constructors and methods.
//!
//! Upstream: none

use std::cell::Cell;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::object::{EnumCase, StdClass};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, php_array};
use symfony_dependency_injection::argument::RewindableGenerator;
use symfony_dependency_injection::class_metadata::{
    AttributeMetadata, ClassMetadata, ClassRegistry, FunctionMetadata, Implementation,
    MethodMetadata, ParameterMetadata, PropertyMetadata,
};
use symfony_dependency_injection::env_var_classes::ENV_VAR_PROCESSOR_INTERFACE;
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object::call_method;
use symfony_dependency_injection::{
    EnvProcessor, EnvProcessorObject, Error, ErrorKind, Reference, Result, ServiceObject,
};

/// `FactoryChecker` (Fixtures/includes/classes.php).
pub const FACTORY_CHECKER: &str = "FactoryChecker";
/// `FactoryCircular`.
pub const FACTORY_CIRCULAR: &str = "FactoryCircular";
/// `FooCircular`.
pub const FOO_CIRCULAR: &str = "FooCircular";
/// `BarCircular`.
pub const BAR_CIRCULAR: &str = "BarCircular";
/// `FoobarCircular`.
pub const FOOBAR_CIRCULAR: &str = "FoobarCircular";
/// `Tests\Fixtures\FooForCircularWithAddCalls`.
pub const FOO_FOR_CIRCULAR_WITH_ADD_CALLS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooForCircularWithAddCalls";

/// The classes of `containers/container_almost_circular.php`.
fn almost_circular_classes(registry: &mut ClassRegistry) {
    let with_property = |class: &'static str, property: &'static str| {
        move |arguments: &PhpArray| {
            Ok(ServiceObject::new(class)
                .with_property(property, constructor_arg(arguments, 0))
                .into_value())
        }
    };
    registry
        .add_class(
            ClassMetadata::class(FACTORY_CHECKER).with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_parameters(vec![ParameterMetadata::new("config", None)])
                    .with_implementation(|arguments| {
                        // if (!isset($config->flag))
                        let flag = constructor_arg(arguments, 0)
                            .as_object()
                            .and_then(|o| o.properties().get(&Key::from("flag")).cloned());
                        if flag.is_none_or(|f| f.is_null()) {
                            return Err(Error::logic(
                                "The injected config must contain a \"flag\" property.",
                            ));
                        }
                        Ok(StdClass::object(PhpArray::new()))
                    }),
            ),
        )
        .add_class(
            ClassMetadata::class(FACTORY_CIRCULAR)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("services", None)]),
                )
                .with_method(MethodMetadata::public("create"))
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(FACTORY_CIRCULAR)
                        .with_property("services", constructor_arg(arguments, 0))
                        // foreach ($this->services as $service) { return $service; }
                        .method("create", |this, _| {
                            let services = this.property("services").unwrap_or_default();
                            if let Some(generator) = downcast::<RewindableGenerator>(&services)
                                && let Some(item) = generator.get_iterator().next()
                            {
                                return Ok(item?.1);
                            }
                            Ok(Value::Null)
                        })
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(FOO_CIRCULAR)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("bar", Some(BAR_CIRCULAR))]),
                )
                .with_constructor(with_property(FOO_CIRCULAR, "bar")),
        )
        .add_class(
            ClassMetadata::class(BAR_CIRCULAR)
                .with_method(MethodMetadata::public("addFoobar").with_parameters(vec![
                    ParameterMetadata::new("foobar", Some(FOOBAR_CIRCULAR)),
                ]))
                .with_constructor(|_| {
                    Ok(ServiceObject::new(BAR_CIRCULAR)
                        .with_property("foobar", Value::Null)
                        .method("addFoobar", |this, arguments| {
                            this.set_property("foobar", arg(arguments, 0));
                            Ok(Value::Null)
                        })
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(FOOBAR_CIRCULAR)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("foo", Some(FOO_CIRCULAR))]),
                )
                .with_constructor(with_property(FOOBAR_CIRCULAR, "foo")),
        )
        .add_class(
            ClassMetadata::class(FOO_FOR_CIRCULAR_WITH_ADD_CALLS)
                .with_method(
                    MethodMetadata::public("call").with_parameters(vec![ParameterMetadata::new(
                        "argument",
                        Some("stdClass"),
                    )]),
                )
                .with_constructor(|_| {
                    Ok(ServiceObject::new(FOO_FOR_CIRCULAR_WITH_ADD_CALLS)
                        .method("call", |_, _| Ok(Value::Null))
                        .into_value())
                }),
        );
}

/// `Tests\Fixtures\DependencyContainer`.
pub const DEPENDENCY_CONTAINER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\DependencyContainer";
/// `Tests\Fixtures\DependencyContainerInterface`.
pub const DEPENDENCY_CONTAINER_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\DependencyContainerInterface";

/// `DependencyContainerInterface` and `DependencyContainer`, whose
/// constructor sets its public `$dependency`, which `getDependency()`
/// gives.
fn dependency_container(registry: &mut ClassRegistry) {
    let get_dependency = || MethodMetadata::public("getDependency").with_return_type("mixed");
    registry
        .add_class(
            ClassMetadata::interface(DEPENDENCY_CONTAINER_INTERFACE).with_method(get_dependency()),
        )
        .add_class(
            ClassMetadata::class(DEPENDENCY_CONTAINER)
                .with_interfaces(&[DEPENDENCY_CONTAINER_INTERFACE])
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("dependency", Some("mixed"))]),
                )
                .with_method(get_dependency())
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(DEPENDENCY_CONTAINER)
                        .implements(DEPENDENCY_CONTAINER_INTERFACE)
                        .with_property("dependency", constructor_arg(arguments, 0))
                        .method("getDependency", |this, _| {
                            Ok(this.property("dependency").unwrap_or(Value::Null))
                        })
                        .into_value())
                }),
        );
}

/// `Tests\Fixtures\FooUnitEnum`.
pub const FOO_UNIT_ENUM: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooUnitEnum";
/// `Tests\Fixtures\FooClassWithEnumAttribute`.
pub const FOO_CLASS_WITH_ENUM_ATTRIBUTE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooClassWithEnumAttribute";

/// `FooUnitEnum::$name`.
pub fn foo_unit_enum(name: &str) -> Value {
    Value::new_object(EnumCase::new(FOO_UNIT_ENUM, name, None))
}

/// `enum FooUnitEnum { case BAR; case FOO; }` and
/// `FooClassWithEnumAttribute`, whose constructor keeps its
/// `FooUnitEnum $bar` for `getBar()`.
fn enumeration_classes(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class(FOO_UNIT_ENUM)
                .with_constant("BAR", foo_unit_enum("BAR"))
                .with_constant("FOO", foo_unit_enum("FOO")),
        )
        .add_class(
            ClassMetadata::class(FOO_CLASS_WITH_ENUM_ATTRIBUTE)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("bar", Some(FOO_UNIT_ENUM))]),
                )
                .with_method(MethodMetadata::public("getBar").with_return_type(FOO_UNIT_ENUM))
                .with_constructor(|arguments| {
                    let bar = constructor_arg(arguments, 0);
                    Ok(ServiceObject::new(FOO_CLASS_WITH_ENUM_ATTRIBUTE)
                        .with_property("bar", bar.clone())
                        .method("getBar", move |_, _| Ok(bar.clone()))
                        .into_value())
                }),
        );
}

/// `Tests\Fixtures\ScalarFactory`.
pub const SCALAR_FACTORY: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\ScalarFactory";

/// `Tests\Dumper\Rot13EnvVarProcessor` (declared in PhpDumperTest.php).
pub const ROT13_ENV_VAR_PROCESSOR: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\Rot13EnvVarProcessor";

/// Argument `i` of a call, or `null`.
fn arg(arguments: &[Value], i: usize) -> Value {
    arguments.get(i).cloned().unwrap_or_default()
}

/// `str_rot13()`.
fn rot13(text: &[u8]) -> Vec<u8> {
    text.iter()
        .map(|&b| match b {
            b'a'..=b'z' => (b - b'a' + 13) % 26 + b'a',
            b'A'..=b'Z' => (b - b'A' + 13) % 26 + b'A',
            _ => b,
        })
        .collect()
}

/// `Rot13EnvVarProcessor`: `str_rot13($getEnv($name))`.
struct Rot13;

impl EnvProcessor for Rot13 {
    fn get_env(
        &self,
        _prefix: &str,
        name: &str,
        get_env: &dyn Fn(&str) -> Result<Value>,
    ) -> Result<Value> {
        let value = get_env(name)?.to_php_string().unwrap_or_default();
        Ok(Value::String(PhpString::from(rot13(value.as_bytes()))))
    }

    fn get_provided_types() -> Vec<(String, String)> {
        vec![("rot13".to_owned(), "string".to_owned())]
    }
}

/// `PhpDumperTest_ConstructorSelfReference` (declared in `PhpDumperTest.php`).
pub const CONSTRUCTOR_SELF_REFERENCE: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_ConstructorSelfReference";
/// `EnvClosurePercentSignConsumer` (declared in `PhpDumperTest.php`).
pub const ENV_CLOSURE_PERCENT_SIGN_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\EnvClosurePercentSignConsumer";

fn constructor_self_reference(registry: &mut ClassRegistry) {
    let create = |arguments: &PhpArray| {
        Ok(ServiceObject::new(CONSTRUCTOR_SELF_REFERENCE)
            .with_property("self", constructor_arg(arguments, 0))
            .into_value())
    };
    let parameter = || vec![ParameterMetadata::new("self", Some("self"))];
    registry.add_class(
        ClassMetadata::class(CONSTRUCTOR_SELF_REFERENCE)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameter()))
            .with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_parameters(parameter())
                    .with_implementation(create),
            )
            .with_constructor(create),
    );
}

fn env_closure_percent_sign_consumer(registry: &mut ClassRegistry) {
    let parameter = |name: &str, type_: &str, arguments: PhpArray| {
        let mut parameter = ParameterMetadata::new(name, Some(type_));
        parameter.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
            arguments,
        });
        parameter
    };
    registry.add_class(
        ClassMetadata::class(ENV_CLOSURE_PERCENT_SIGN_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                parameter("getFoo", "Closure", php_array!["env" => "FOO"]),
                parameter("getTemplate", "Stringable", php_array!["100%%-%env(FOO)%"]),
            ]))
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(ENV_CLOSURE_PERCENT_SIGN_CONSUMER)
                    .with_property("getFoo", constructor_arg(arguments, 0))
                    .with_property("getTemplate", constructor_arg(arguments, 1))
                    .into_value())
            }),
    );
}

/// `PhpDumperTest_ExpressionSelfReference*` (declared in `PhpDumperTest.php`).
pub const EXPRESSION_SELF_REFERENCE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_ExpressionSelfReference";
pub const EXPRESSION_SELF_REFERENCE_STRATEGY: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_ExpressionSelfReferenceStrategy";
pub const EXPRESSION_SELF_REFERENCE_LOCATOR: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_ExpressionSelfReferenceLocator";

/// The configuration (`setStrategy()`, `getDirectory()`), its strategy
/// (`public $locator`) and the locator (`public string $directory`).
fn expression_self_reference(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class(EXPRESSION_SELF_REFERENCE)
                .with_method(MethodMetadata::public("setStrategy"))
                .with_method(MethodMetadata::public("getDirectory"))
                .with_constructor(|_| {
                    Ok(ServiceObject::new(EXPRESSION_SELF_REFERENCE)
                        .with_property("strategy", Value::Null)
                        .method("setStrategy", |this, arguments| {
                            this.set_property("strategy", arg(arguments, 0));
                            Ok(Value::Null)
                        })
                        .method("getDirectory", |_, _| Ok(Value::from("/tmp/proxies")))
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(EXPRESSION_SELF_REFERENCE_STRATEGY).with_constructor(
                |arguments| {
                    Ok(ServiceObject::new(EXPRESSION_SELF_REFERENCE_STRATEGY)
                        .with_property("locator", constructor_arg(arguments, 0))
                        .into_value())
                },
            ),
        )
        .add_class(
            ClassMetadata::class(EXPRESSION_SELF_REFERENCE_LOCATOR).with_constructor(|arguments| {
                Ok(ServiceObject::new(EXPRESSION_SELF_REFERENCE_LOCATOR)
                    .with_property("directory", constructor_arg(arguments, 0))
                    .into_value())
            }),
        );
}

/// `Tests\Compiler\Foo`, `FooVoid`, `SingleMethodInterface` and
/// `Tests\Fixtures\WitherStaticReturnType`.
pub const COMPILER_FOO: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Foo";
pub const COMPILER_FOO_VOID: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\FooVoid";
pub const SINGLE_METHOD_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\SingleMethodInterface";
pub const WITHER: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Wither";
pub const WITHER_STATIC_RETURN_TYPE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\WitherStaticReturnType";

/// `#[Required]` on a method.
fn required(mut method: MethodMetadata) -> MethodMetadata {
    method.attributes.push(AttributeMetadata {
        class: "Symfony\\Contracts\\Service\\Attribute\\Required".to_owned(),
        arguments: PhpArray::new(),
    });
    method
}

/// `withFoo()` (a clone with `$foo`) and `setFoo()` (`$this` with
/// `$foo`), both `#[Required]` and `: static`.
fn wither_static_return_type(registry: &mut ClassRegistry) {
    let foo_parameter = || vec![ParameterMetadata::new("foo", Some(COMPILER_FOO))];
    registry
        .add_class(
            ClassMetadata::class(COMPILER_FOO)
                .with_method(required(
                    MethodMetadata::public("cloneFoo")
                        .with_parameters(vec![
                            ParameterMetadata::new("bar", Some("?stdClass"))
                                .with_default(Value::Null),
                        ])
                        .with_return_type("static"),
                ))
                .with_constructor(|_| Ok(compiler_foo())),
        )
        .add_class(
            ClassMetadata::class(COMPILER_FOO_VOID)
                .with_method(
                    MethodMetadata::public("__invoke")
                        .with_parameters(vec![ParameterMetadata::new("name", Some("string"))])
                        .with_return_type("void"),
                )
                .with_constructor(|_| {
                    Ok(ServiceObject::new(COMPILER_FOO_VOID)
                        .method("__invoke", |_, _| {
                            FOO_VOID_COUNTER.set(FOO_VOID_COUNTER.get() + 1);
                            Ok(Value::Null)
                        })
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::interface(SINGLE_METHOD_INTERFACE)
                .with_method(MethodMetadata::public("theMethod")),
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
                .with_constructor(|_| Ok(wither(Value::Null))),
        )
        .add_class(
            ClassMetadata::class(WITHER_STATIC_RETURN_TYPE)
                .with_method(required(
                    MethodMetadata::public("withFoo")
                        .with_parameters(foo_parameter())
                        .with_return_type("static"),
                ))
                .with_method({
                    let mut set_foo = required(
                        MethodMetadata::public("setFoo")
                            .with_parameters(foo_parameter())
                            .with_return_type("static"),
                    );
                    set_foo.doc_comment = Some("/**\n     * @return $this\n     */".to_owned());
                    set_foo
                })
                .with_constructor(|_| Ok(wither_static(Value::Null))),
        );
}

thread_local! {
    /// `Tests\Compiler\Foo::$counter`, per test thread.
    static FOO_COUNTER: Cell<i64> = const { Cell::new(0) };
    /// `Tests\Compiler\FooVoid::$counter`, per test thread.
    static FOO_VOID_COUNTER: Cell<i64> = const { Cell::new(0) };
}

/// `Foo::$counter`.
pub fn foo_counter() -> i64 {
    FOO_COUNTER.get()
}

/// `FooVoid::$counter`.
pub fn foo_void_counter() -> i64 {
    FOO_VOID_COUNTER.get()
}

/// A `Tests\Compiler\Foo`: `cloneFoo()` counts in `Foo::$counter` and
/// gives a clone.
fn compiler_foo() -> Value {
    ServiceObject::new(COMPILER_FOO)
        .with_property("foo", Value::Int(0))
        .method("cloneFoo", |_, _| {
            FOO_COUNTER.set(FOO_COUNTER.get() + 1);
            Ok(compiler_foo())
        })
        .into_value()
}

/// A `Tests\\Compiler\\Wither` whose `$foo` is `foo_value`:
/// `withFoo1()` and `withFoo2()` give a clone with the new `$foo`,
/// `setFoo()` does nothing.
fn wither(foo_value: Value) -> Value {
    ServiceObject::new(WITHER)
        .with_property("foo", foo_value)
        .method("setFoo", |_, _| Ok(Value::Null))
        .method("withFoo1", |_, arguments| Ok(wither(arg(arguments, 0))))
        .method("withFoo2", |_, arguments| Ok(wither(arg(arguments, 0))))
        .into_value()
}

fn wither_static(foo_value: Value) -> Value {
    ServiceObject::new(WITHER_STATIC_RETURN_TYPE)
        .with_property("foo", foo_value)
        .method("withFoo", |_, arguments| {
            Ok(wither_static(arg(arguments, 0)))
        })
        // `return $this`: the container calls `setFoo()` as a setter
        // (its `@return $this`) and does not read what it returns.
        .method("setFoo", |this, arguments| {
            this.set_property("foo", arg(arguments, 0));
            Ok(Value::Null)
        })
        .into_value()
}

/// `Tests\Dumper\ReentrantFactory` (declared in `PhpDumperTest.php`).
pub const REENTRANT_FACTORY: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\ReentrantFactory";

thread_local! {
    /// `ReentrantFactory::$reentrantInstance`, per test thread.
    static REENTRANT_INSTANCE: std::cell::RefCell<Value> = const { std::cell::RefCell::new(Value::Null) };
    /// `ReentrantFactory::$shouldReenter`, per test thread.
    static SHOULD_REENTER: Cell<bool> = const { Cell::new(true) };
}

/// `ReentrantFactory::reset()`.
pub fn reset_reentrant_factory() {
    REENTRANT_INSTANCE.with_borrow_mut(|v| *v = Value::Null);
    SHOULD_REENTER.set(true);
}

/// `ReentrantFactory::$reentrantInstance`.
pub fn reentrant_instance() -> Value {
    REENTRANT_INSTANCE.with_borrow(Clone::clone)
}

/// `ReentrantFactory::create($locator, $inner)`: the first call gets
/// `decorated_service` from the locator (once) before it returns
/// `(object) ['inner' => $inner]`.
fn reentrant_factory(registry: &mut ClassRegistry) {
    registry.add_class(
        ClassMetadata::class(REENTRANT_FACTORY).with_method(
            MethodMetadata::public("create")
                .with_static(true)
                .with_return_type("stdClass")
                .with_implementation(|arguments| {
                    if SHOULD_REENTER.get() {
                        SHOULD_REENTER.set(false);
                        let instance = call_method(
                            &constructor_arg(arguments, 0),
                            "get",
                            &[Value::from("decorated_service")],
                        );
                        SHOULD_REENTER.set(true);
                        let instance = instance?;
                        REENTRANT_INSTANCE.with_borrow_mut(|v| *v = instance);
                    }
                    Ok(StdClass::object(
                        php_array!["inner" => constructor_arg(arguments, 1)],
                    ))
                }),
        ),
    );
}

/// `Tests\Fixtures\Bar`.
pub const FIXTURES_BAR: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Bar";

/// `new Bar($quz = null, ...)`: keeps `$quz`.
fn fixtures_bar(registry: &mut ClassRegistry) {
    registry.add_class(
        ClassMetadata::class(FIXTURES_BAR)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                ParameterMetadata::new("quz", None).with_default(Value::Null),
                ParameterMetadata::new("nonExistent", Some("?NonExistent")).with_default(Value::Null),
                ParameterMetadata::new("decorated", Some("?Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\BarInterface"))
                    .with_default(Value::Null),
                ParameterMetadata::new("foo", Some("array")).with_default(Value::Array(PhpArray::new())),
                ParameterMetadata::new("baz", Some("iterable")).with_default(Value::Array(PhpArray::new())),
            ]))
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(FIXTURES_BAR)
                    .with_property("quz", constructor_arg(arguments, 0))
                    .into_value())
            }),
    );
}

/// `includes/classes.php`'s `BazClass` and `BarClass` (`extends
/// BazClass`, `$foo = 'foo'`, `setBaz()`, `getBaz()`).
fn baz_and_bar(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class("BazClass")
                .with_method(MethodMetadata::public("configure"))
                .with_method(
                    MethodMetadata::public("getInstance")
                        .with_static(true)
                        .with_implementation(|_| Ok(baz_class())),
                )
                .with_method(
                    MethodMetadata::public("configureStatic1")
                        .with_static(true)
                        .with_implementation(|_| Ok(Value::Null)),
                )
                .with_constructor(|_| Ok(baz_class())),
        )
        .add_class(
            ClassMetadata::class("BarClass")
                .with_parent("BazClass")
                .with_method(MethodMetadata::public("setBaz"))
                .with_method(MethodMetadata::public("getBaz"))
                .with_constructor(|_| {
                    Ok(ServiceObject::new("BarClass")
                        .with_property("foo", Value::from("foo"))
                        .method("setBaz", |this, arguments| {
                            this.set_property("baz", arg(arguments, 0));
                            Ok(Value::Null)
                        })
                        .method("getBaz", |this, _| {
                            Ok(this.property("baz").unwrap_or_default())
                        })
                        .into_value())
                }),
        );
}

/// `new BazClass()`: `configure($instance)` calls `$instance->configure()`.
fn baz_class() -> Value {
    ServiceObject::new("BazClass")
        .method("configure", |_, arguments| {
            call_method(&arg(arguments, 0), "configure", &[])
        })
        .into_value()
}

/// `includes/foo.php`'s `Bar\FooClass`.
pub const BAR_FOO_CLASS: &str = "Bar\\FooClass";
/// `includes/foo_lazy.php`'s `Bar\FooLazyClass` (`public int $foo = 0`).
pub const FOO_LAZY_CLASS: &str = "Bar\\FooLazyClass";

/// `new Bar\FooClass($arguments = [])`.
fn bar_foo_class(arguments: &PhpArray) -> ServiceObject {
    let arguments = match constructor_arg(arguments, 0) {
        Value::Null => Value::Array(PhpArray::new()),
        value => value,
    };
    let mut object = ServiceObject::new(BAR_FOO_CLASS);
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
        .method("setBar", |this, arguments| {
            this.set_property("bar", arg(arguments, 0));
            Ok(Value::Null)
        })
        .method("setOtherInstances", |this, arguments| {
            this.set_property("otherInstances", arg(arguments, 0));
            Ok(Value::Null)
        })
}

/// The classes of `containers/container9.php` that its tests create:
/// `Bar\FooClass` (`includes/foo.php`), `sc_configure()`
/// (`includes/classes.php`; `BazClass` is in [`baz_and_bar`]) and
/// `Bar\FooLazyClass`.
fn container9_classes(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class(BAR_FOO_CLASS)
                .with_method(MethodMetadata::public("__construct"))
                .with_method(
                    MethodMetadata::public("getInstance")
                        .with_static(true)
                        .with_implementation(|arguments| {
                            let object = bar_foo_class(arguments);
                            object.set_property("called", Value::Bool(true));
                            Ok(object.into_value())
                        }),
                )
                .with_constructor(|arguments| Ok(bar_foo_class(arguments).into_value())),
        )
        .add_class(
            ClassMetadata::class(FOO_LAZY_CLASS)
                .with_property(PropertyMetadata {
                    name: "foo".to_owned(),
                    type_: Some("int".to_owned()),
                    default: Some(Value::Int(0)),
                    ..PropertyMetadata::default()
                })
                .with_constructor(|_| {
                    Ok(ServiceObject::new(FOO_LAZY_CLASS)
                        .with_property("foo", Value::Int(0))
                        .into_value())
                }),
        );
    registry.add_function(FunctionMetadata {
        name: "sc_configure".to_owned(),
        implementation: Some(Implementation::new(|arguments| {
            call_method(&constructor_arg(arguments, 0), "configure", &[])
        })),
        ..FunctionMetadata::default()
    });
}

/// `Tests\Dumper\FooForDeepGraph` (declared in `PhpDumperTest.php`).
pub const FOO_FOR_DEEP_GRAPH: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\FooForDeepGraph";

/// `clone $object` of a plain object: its properties, copied.
fn shallow_clone(object: &Value) -> Value {
    let Some(o) = object.as_object() else {
        return object.clone();
    };
    let mut copy = ServiceObject::new(o.class());
    for (name, value) in o.properties().iter() {
        copy = copy.with_property(&String::from_utf8_lossy(&name.bytes()), value.clone());
    }
    copy.into_value()
}

/// `includes/classes.php`'s `BarUserClass`, `LazyContext` and
/// `MethodCallClass`, and
/// `FooForDeepGraph`.
fn users(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class("BarUserClass").with_constructor(|arguments| {
                Ok(ServiceObject::new("BarUserClass")
                    .with_property("foo", Value::Null)
                    .with_property("bar", constructor_arg(arguments, 0))
                    .into_value())
            }),
        )
        .add_class(
            // `new LazyContext($lazyValues, $lazyEmptyValues)`.
            ClassMetadata::class("LazyContext").with_constructor(|arguments| {
                Ok(ServiceObject::new("LazyContext")
                    .with_property("lazyValues", constructor_arg(arguments, 0))
                    .with_property("lazyEmptyValues", constructor_arg(arguments, 1))
                    .into_value())
            }),
        )
        .add_class(
            ClassMetadata::class("MethodCallClass")
                .with_method(MethodMetadata::public("callMe"))
                .with_method(MethodMetadata::public("callPassed"))
                .with_constructor(|_| {
                    Ok(ServiceObject::new("MethodCallClass")
                        .with_property("simple", Value::Null)
                        .with_property("complex", Value::Null)
                        // `$this->callPassed = is_scalar($this->simple) &&
                        // is_object($this->complex)`.
                        .method("callMe", |this, _| {
                            let simple = this.property("simple").unwrap_or_default();
                            let complex = this.property("complex").unwrap_or_default();
                            let scalar = matches!(
                                simple,
                                Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
                            );
                            this.set_property(
                                "\0MethodCallClass\0callPassed",
                                Value::Bool(scalar && complex.as_object().is_some()),
                            );
                            Ok(Value::Null)
                        })
                        .method("callPassed", |this, _| {
                            Ok(this
                                .property("\0MethodCallClass\0callPassed")
                                .unwrap_or(Value::Bool(false)))
                        })
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(FOO_FOR_DEEP_GRAPH).with_constructor(|arguments| {
                // `$this->bClone = clone $b`: $b is complete before it is passed.
                Ok(ServiceObject::new(FOO_FOR_DEEP_GRAPH)
                    .with_property("bClone", shallow_clone(&constructor_arg(arguments, 1)))
                    .into_value())
            }),
        );
}

/// Constructor argument `i`, or `null`.
fn constructor_arg(arguments: &PhpArray, i: i64) -> Value {
    arguments.get(&Key::Int(i)).cloned().unwrap_or_default()
}

/// `PhpDumperTest_*` classes (declared in `PhpDumperTest.php`).
pub const FAILING_SETUP: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_FailingSetup";
pub const WITHER_FAILING_SETUP: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_WitherFailingSetup";
pub const CIRCULAR_SETTER_A: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_CircularSetterA";
pub const CIRCULAR_SETTER_B: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_CircularSetterB";
pub const FAILS_ONCE_CONFIGURATOR: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_FailsOnceConfigurator";

thread_local! {
    /// `PhpDumperTest_FailingSetup::$attempts`, per test thread.
    static ATTEMPTS: Cell<i64> = const { Cell::new(0) };
    /// `PhpDumperTest_FailsOnceConfigurator::$calls`, per test thread.
    static CALLS: Cell<i64> = const { Cell::new(0) };
}

/// `PhpDumperTest_FailingSetup::$attempts`.
pub fn failing_setup_attempts() -> i64 {
    ATTEMPTS.get()
}

/// `PhpDumperTest_FailingSetup::$attempts = 0`.
pub fn reset_failing_setup_attempts() {
    ATTEMPTS.set(0);
}

/// `PhpDumperTest_FailsOnceConfigurator::$calls = 0`.
pub fn reset_fails_once_configurator() {
    CALLS.set(0);
}

/// `new PhpDumperTest_WitherFailingSetup()`: `withNothing()` gives a
/// copy, `fail()` throws.
fn wither_failing_setup() -> Value {
    ServiceObject::new(WITHER_FAILING_SETUP)
        .method("withNothing", |_, _| Ok(wither_failing_setup()))
        .method("fail", |_, _| Err(Error::runtime("Setup failed.")))
        .into_value()
}

/// A setter `set{Name}` of the property `name`.
fn setter(class: &'static str, property: &'static str, method: &'static str) -> ClassMetadata {
    ClassMetadata::class(class)
        .with_method(MethodMetadata::public(method))
        .with_constructor(move |_| {
            Ok(ServiceObject::new(class)
                .with_property(property, Value::Null)
                .method(method, move |this, arguments| {
                    this.set_property(property, arg(arguments, 0));
                    Ok(Value::Null)
                })
                .into_value())
        })
}

/// The `PhpDumperTest_*` classes of the setup failure tests.
fn failing(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class(FAILING_SETUP)
                .with_method(MethodMetadata::public("fail"))
                .with_method(
                    MethodMetadata::public("failToConfigure")
                        .with_static(true)
                        .with_implementation(|_| {
                            ATTEMPTS.set(ATTEMPTS.get() + 1);
                            Err(Error::runtime("Configuration failed."))
                        }),
                )
                .with_property(PropertyMetadata {
                    name: "count".to_owned(),
                    type_: Some("int".to_owned()),
                    default: Some(Value::Int(0)),
                    ..PropertyMetadata::default()
                })
                .with_constructor(|_| {
                    Ok(ServiceObject::new(FAILING_SETUP)
                        .with_property("count", Value::Int(0))
                        .method("fail", |_, _| {
                            ATTEMPTS.set(ATTEMPTS.get() + 1);
                            Err(Error::runtime("Setup failed."))
                        })
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(WITHER_FAILING_SETUP)
                .with_method(MethodMetadata::public("withNothing").with_return_type("static"))
                .with_method(MethodMetadata::public("fail"))
                .with_constructor(|_| Ok(wither_failing_setup())),
        )
        .add_class(setter(CIRCULAR_SETTER_A, "b", "setB"))
        .add_class(setter(CIRCULAR_SETTER_B, "a", "setA"))
        .add_class(
            ClassMetadata::class(FAILS_ONCE_CONFIGURATOR).with_method(
                MethodMetadata::public("configure")
                    .with_static(true)
                    .with_implementation(|_| {
                        CALLS.set(CALLS.get() + 1);
                        if CALLS.get() == 1 {
                            return Err(Error::runtime("First attempt fails."));
                        }
                        Ok(Value::Null)
                    }),
            ),
        );
}

/// `Tests\Fixtures\BarTagClass`, `Tests\Fixtures\Foo` and the tagged
/// iterator classes of `PhpDumperTest.php`.
pub const BAR_TAG_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\BarTagClass";
pub const FOO_TAG_CLASS: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\FooTagClass";
pub const FOO: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Fixtures\\Foo";
pub const CIRCULAR_WITHER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_CircularWither";
pub const TAGGED_ITERATOR_SERVICE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_TaggedIteratorService";
pub const TAGGED_ITERATOR_WRAPPER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_TaggedIteratorWrapper";
pub const TAGGED_ITERATOR_WRAPPER_FACTORY: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\PhpDumperTest_TaggedIteratorWrapperFactory";

thread_local! {
    /// `PhpDumperTest_TaggedIteratorService::$constructed`, per test thread.
    static CONSTRUCTED: Cell<i64> = const { Cell::new(0) };
}

/// `PhpDumperTest_TaggedIteratorService::$constructed`.
pub fn tagged_iterator_service_constructed() -> i64 {
    CONSTRUCTED.get()
}

/// `PhpDumperTest_TaggedIteratorService::reset()`.
pub fn reset_tagged_iterator_service() {
    CONSTRUCTED.set(0);
}

/// A `PhpDumperTest_CircularWither` whose `$b` is `b`: `withB()` gives a
/// copy with another `$b`.
fn circular_wither(b: Value) -> Value {
    ServiceObject::new(CIRCULAR_WITHER)
        .with_property("b", b)
        .method("withB", |_, arguments| {
            Ok(circular_wither(arg(arguments, 0)))
        })
        .into_value()
}

/// `new PhpDumperTest_TaggedIteratorWrapper($taggedServices)`.
fn tagged_iterator_wrapper(tagged_services: Value) -> Value {
    ServiceObject::new(TAGGED_ITERATOR_WRAPPER)
        .method("getTaggedServices", move |_, _| Ok(tagged_services.clone()))
        .into_value()
}

/// The entries of an `\ArrayObject`.
fn locked(entries: &Mutex<PhpArray>) -> MutexGuard<'_, PhpArray> {
    entries.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `new \ArrayObject($array)`.
fn array_object(array: &Value) -> Value {
    let entries = Arc::new(Mutex::new(array.as_array().cloned().unwrap_or_default()));
    let (copied, counted, read) = (entries.clone(), entries.clone(), entries.clone());
    ServiceObject::new("ArrayObject")
        .method("getArrayCopy", move |_, _| {
            Ok(Value::Array(locked(&copied).clone()))
        })
        .method("count", move |_, _| {
            let count = locked(&counted).len();
            Ok(Value::Int(i64::try_from(count).unwrap_or(i64::MAX)))
        })
        // `$object[$key] = $value`
        .method("offsetSet", move |_, arguments| {
            let value = arg(arguments, 1);
            match arguments.first() {
                Some(Value::Int(i)) => locked(&entries).insert(Key::Int(*i), value),
                Some(Value::String(k)) => locked(&entries).insert(Key::Str(k.clone()), value),
                _ => {
                    let _ = locked(&entries).push(value);
                }
            }
            Ok(Value::Null)
        })
        // `$object[$key]`
        .method("offsetGet", move |_, arguments| {
            Ok(match arguments.first() {
                Some(Value::Int(i)) => locked(&read).get(&Key::Int(*i)).cloned(),
                Some(Value::String(k)) => locked(&read).get(&Key::Str(k.clone())).cloned(),
                _ => None,
            }
            .unwrap_or_default())
        })
        .into_value()
}

/// `\ArrayObject`, `BarTagClass`, `Foo`, `PhpDumperTest_CircularWither`
/// and the tagged iterator classes.
fn others(registry: &mut ClassRegistry) {
    registry
        .add_class(
            ClassMetadata::class("ArrayObject")
                .with_method(MethodMetadata::public("getArrayCopy"))
                .with_method(MethodMetadata::public("count"))
                .with_method(
                    MethodMetadata::public("offsetGet")
                        .with_parameters(vec![ParameterMetadata::new("key", Some("mixed"))]),
                )
                .with_method(MethodMetadata::public("offsetSet").with_parameters(vec![
                    ParameterMetadata::new("key", Some("mixed")),
                    ParameterMetadata::new("value", Some("mixed")),
                ]))
                .with_constructor(|arguments| Ok(array_object(&constructor_arg(arguments, 0)))),
        )
        .add_class(
            ClassMetadata::class(BAR_TAG_CLASS).with_method(
                MethodMetadata::public("getDefaultFooName")
                    .with_static(true)
                    .with_implementation(|_| Ok(Value::from("bar_tag_class"))),
            ),
        )
        .add_class(ClassMetadata::class(FOO_TAG_CLASS))
        .add_class(
            ClassMetadata::class(FOO)
                .with_constructor(|_| Ok(ServiceObject::new(FOO).into_value())),
        )
        .add_class(
            ClassMetadata::class(CIRCULAR_WITHER)
                .with_method(MethodMetadata::public("withB").with_return_type("static"))
                .with_constructor(|_| Ok(circular_wither(Value::Null))),
        )
        .add_class(
            ClassMetadata::class(TAGGED_ITERATOR_SERVICE).with_constructor(|_| {
                CONSTRUCTED.set(CONSTRUCTED.get() + 1);
                Ok(ServiceObject::new(TAGGED_ITERATOR_SERVICE).into_value())
            }),
        )
        .add_class(
            ClassMetadata::class(TAGGED_ITERATOR_WRAPPER)
                .with_method(MethodMetadata::public("getTaggedServices"))
                .with_constructor(|arguments| {
                    Ok(tagged_iterator_wrapper(constructor_arg(arguments, 0)))
                }),
        )
        .add_class(
            ClassMetadata::class(TAGGED_ITERATOR_WRAPPER_FACTORY)
                .with_method(MethodMetadata::public("create"))
                .with_constructor(|arguments| {
                    let tagged_services = constructor_arg(arguments, 0);
                    Ok(ServiceObject::new(TAGGED_ITERATOR_WRAPPER_FACTORY)
                        .method("create", move |_, _| {
                            Ok(tagged_iterator_wrapper(tagged_services.clone()))
                        })
                        .into_value())
                }),
        );
}

/// Adds the fixture classes to `registry`, with PHP's `Closure` and
/// `current()`.
pub fn register(registry: &mut ClassRegistry) {
    symfony_dependency_injection::closure::register_classes(registry);
    registry.add_function(FunctionMetadata {
        name: "current".to_owned(),
        parameters: vec![ParameterMetadata::new("array", Some("array|object"))],
        return_type: Some("mixed".to_owned()),
        // `current($array)`: its first value, or false.
        implementation: Some(Implementation::new(|arguments| {
            Ok(match constructor_arg(arguments, 0) {
                Value::Array(array) => array.values().next().cloned().unwrap_or(Value::Bool(false)),
                _ => Value::Bool(false),
            })
        })),
        ..FunctionMetadata::default()
    });
    others(registry);
    expression_self_reference(registry);
    constructor_self_reference(registry);
    env_closure_percent_sign_consumer(registry);
    wither_static_return_type(registry);
    lazy_closure_classes(registry);
    callable_adapter_consumer(registry);
    lazy_service_consumer(registry);
    inline_adapter_consumer(registry);
    lazy_closure_consumer(registry);
    listeners(registry);
    intersection_consumers(registry);
    dedup_proxy_classes(registry);
    enumeration_classes(registry);
    dependency_container(registry);
    almost_circular_classes(registry);
    nullable_lazy_service_consumer(registry);
    lazy_proxy_argument_classes(registry);
    autowire_callable_classes(registry);
    reentrant_factory(registry);
    fixtures_bar(registry);
    baz_and_bar(registry);
    container9_classes(registry);
    users(registry);
    failing(registry);
    registry
        .add_class(
            ClassMetadata::class(SCALAR_FACTORY).with_method(
                MethodMetadata::public("getSomeValue")
                    .with_static(true)
                    .with_return_type("string")
                    .with_implementation(|_| Ok(Value::from("some value"))),
            ),
        )
        .add_class(ClassMetadata::interface(ENV_VAR_PROCESSOR_INTERFACE))
        .add_class(
            ClassMetadata::class(ROT13_ENV_VAR_PROCESSOR)
                .with_interfaces(&[ENV_VAR_PROCESSOR_INTERFACE])
                .with_method(
                    MethodMetadata::public("getProvidedTypes")
                        .with_static(true)
                        .with_return_type("array")
                        .with_returns(Value::Array(php_array!["rot13" => "string"])),
                )
                .with_constructor(|_| {
                    Ok(EnvProcessorObject::value(
                        ROT13_ENV_VAR_PROCESSOR,
                        Arc::new(Rot13),
                    ))
                }),
        );
}

/// `Tests\Dumper\CallableAdapterConsumer` (declared in
/// `PhpDumperTest.php`): `__construct(#[AutowireCallable(service: 'foo',
/// method: 'cloneFoo')] public SingleMethodInterface $foo)`.
pub const CALLABLE_ADAPTER_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\CallableAdapterConsumer";

fn callable_adapter_consumer(registry: &mut ClassRegistry) {
    let mut parameter = ParameterMetadata::new("foo", Some(SINGLE_METHOD_INTERFACE));
    parameter.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireCallable".to_owned(),
        arguments: php_array!["service" => "foo", "method" => "cloneFoo"],
    });
    registry.add_class(
        ClassMetadata::class(CALLABLE_ADAPTER_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![parameter]))
            .with_property(PropertyMetadata {
                name: "foo".to_owned(),
                type_: Some(SINGLE_METHOD_INTERFACE.to_owned()),
                ..PropertyMetadata::default()
            })
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(CALLABLE_ADAPTER_CONSUMER)
                    .with_property("foo", constructor_arg(arguments, 0))
                    .into_value())
            }),
    );
}

/// `Tests\Dumper\LazyServiceConsumer` (declared in `PhpDumperTest.php`):
/// `__construct(#[Autowire(lazy: true)] public Foo $foo)`.
pub const LAZY_SERVICE_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\LazyServiceConsumer";

fn lazy_service_consumer(registry: &mut ClassRegistry) {
    let mut parameter = ParameterMetadata::new("foo", Some(COMPILER_FOO));
    parameter.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php_array!["lazy" => true],
    });
    registry.add_class(
        ClassMetadata::class(LAZY_SERVICE_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![parameter]))
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(LAZY_SERVICE_CONSUMER)
                    .with_property("foo", constructor_arg(arguments, 0))
                    .into_value())
            }),
    );
}

/// `Tests\Dumper\NullableLazyServiceConsumer` (declared in
/// `PhpDumperTest.php`): `__construct(#[Autowire(lazy: true)] public ?Foo
/// $foo, #[Autowire(service: 'missing', lazy: true)] public ?Foo $bar,
/// #[Autowire(lazy: true)] public ?Foo $baz = null)`.
pub const NULLABLE_LAZY_SERVICE_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\NullableLazyServiceConsumer";

fn nullable_lazy_service_consumer(registry: &mut ClassRegistry) {
    let nullable_foo = format!("?{COMPILER_FOO}");
    let parameter = |name: &str, arguments: PhpArray| {
        let mut parameter = ParameterMetadata::new(name, Some(&nullable_foo));
        parameter.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
            arguments,
        });
        parameter
    };
    let parameters = vec![
        parameter("foo", php_array!["lazy" => true]),
        parameter("bar", php_array!["service" => "missing", "lazy" => true]),
        parameter("baz", php_array!["lazy" => true]).with_default(Value::Null),
    ];
    registry.add_class(
        ClassMetadata::class(NULLABLE_LAZY_SERVICE_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(NULLABLE_LAZY_SERVICE_CONSUMER)
                    .with_property("foo", constructor_arg(arguments, 0))
                    .with_property("bar", constructor_arg(arguments, 1))
                    .with_property("baz", constructor_arg(arguments, 2))
                    .into_value())
            }),
    );
}

/// The fixture classes of `Tests/Argument/LazyClosureTest.php`.
pub const STATIC_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\StaticCallable";
pub const INHERITED_STATIC_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\InheritedStaticCallable";
pub const FUNCTIONAL_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\FunctionalInterface";
pub const NEVER_RETURNING_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\NeverReturningInterface";
pub const NEVER_RETURNING_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Argument\\NeverReturningCallable";

/// An instance of `$class`, a `StaticCallable`: its `create()`,
/// `createOrNull()` and `createOrFalse()` give `new static()`.
fn static_callable(class: &'static str) -> Value {
    let create = move |_: &ServiceObject, _: &[Value]| Ok(static_callable(class));
    ServiceObject::new(class)
        .implements(STATIC_CALLABLE)
        .method("create", create)
        .method("createOrNull", create)
        .method("createOrFalse", create)
        .into_value()
}

fn lazy_closure_classes(registry: &mut ClassRegistry) {
    let method = |name: &str, static_: bool, return_type: &str| {
        MethodMetadata::public(name)
            .with_static(static_)
            .with_return_type(return_type)
    };
    registry
        .add_class(
            ClassMetadata::class(STATIC_CALLABLE)
                .with_method(method("create", true, "static"))
                .with_method(method("createOrNull", true, "?static"))
                .with_method(method("createOrFalse", false, "static|false"))
                .with_constructor(|_| Ok(static_callable(STATIC_CALLABLE))),
        )
        .add_class(
            ClassMetadata::class(INHERITED_STATIC_CALLABLE)
                .with_parent(STATIC_CALLABLE)
                .with_constructor(|_| Ok(static_callable(INHERITED_STATIC_CALLABLE))),
        )
        .add_class(
            ClassMetadata::interface(FUNCTIONAL_INTERFACE)
                .with_method(MethodMetadata::public("foo")),
        )
        .add_class(
            ClassMetadata::interface(NEVER_RETURNING_INTERFACE)
                .with_method(MethodMetadata::public("__invoke").with_return_type("never")),
        )
        .add_class(
            ClassMetadata::class(NEVER_RETURNING_CALLABLE)
                .with_method(MethodMetadata::public("__invoke").with_return_type("never"))
                .with_constructor(|_| {
                    Ok(ServiceObject::new(NEVER_RETURNING_CALLABLE)
                        .method("__invoke", |_, _| {
                            Err(Error::new(
                                ErrorKind::Other("DomainException".to_owned()),
                                "Call failed.",
                            ))
                        })
                        .into_value())
                }),
        );
}

/// The fixture classes' registry.
pub fn registry() -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    register(&mut registry);
    Arc::new(registry)
}

/// `Tests\\Compiler\\MyInlineService` (in `autowiring_classes.php`).
pub const MY_INLINE_SERVICE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\MyInlineService";
/// `Tests\\Compiler\\MyFactory` (in `autowiring_classes.php`).
pub const MY_FACTORY: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\MyFactory";
/// `Tests\\Compiler\\InlineAdapterConsumer` (in `autowiring_classes.php`).
pub const INLINE_ADAPTER_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\InlineAdapterConsumer";

/// The promoted properties of `InlineAdapterConsumer::__construct()`.
pub const INLINE_ADAPTER_CONSUMER_PROPERTIES: [&str; 13] = [
    "inlined",
    "inlinedWithParams",
    "factoredFromClass",
    "factoredFromClassWithParams",
    "factoredFromService",
    "factoredFromServiceWithParam",
    "factoredFromClassWithoutMethod",
    "factoredFromClassWithoutMethodWithParams",
    "inlinedWithCall",
    "inlinedWithCalls",
    "inlinedWithCallsWithArgument",
    "inlinedWithCallsWithReferenceArgument",
    "inlinedWithCallsWithParamArgument",
];

/// `new MyInlineService($someParam)`.
fn my_inline_service(some_param: Value) -> Value {
    ServiceObject::new(MY_INLINE_SERVICE)
        .with_property("someParam", some_param.clone())
        .method("someMethod", |_, _| Ok(Value::Null))
        .method("someMethod1", |_, _| Ok(Value::Null))
        .method("someMethod2", |_, _| Ok(Value::Null))
        .method("getSomeParam", move |_, _| Ok(some_param.clone()))
        .into_value()
}

/// `MyInlineService` and `MyFactory`.
fn my_factory(registry: &mut ClassRegistry) {
    let some_param = || vec![ParameterMetadata::new("someParam", Some("mixed"))];
    let factory_method =
        |name: &str| MethodMetadata::public(name).with_return_type(MY_INLINE_SERVICE);
    registry
        .add_class(
            ClassMetadata::class(MY_INLINE_SERVICE)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new("someParam", Some("?string")).with_default(Value::Null),
                ]))
                .with_method(MethodMetadata::public("someMethod").with_return_type("void"))
                .with_method(MethodMetadata::public("someMethod1").with_return_type("void"))
                .with_method(MethodMetadata::public("someMethod2").with_return_type("void"))
                .with_method(MethodMetadata::public("getSomeParam").with_return_type("?string"))
                .with_constructor(|arguments| Ok(my_inline_service(constructor_arg(arguments, 0)))),
        )
        .add_class(
            ClassMetadata::class(MY_FACTORY)
                .with_method(factory_method("__invoke").with_parameters(vec![
                    ParameterMetadata::new("someParam", Some("mixed")).with_default(Value::Null),
                ]))
                .with_method(factory_method("createFoo"))
                .with_method(factory_method("createFooWithParam").with_parameters(some_param()))
                .with_method(
                    factory_method("staticCreateFoo")
                        .with_static(true)
                        .with_implementation(|_| Ok(my_inline_service(Value::from("someString")))),
                )
                .with_method(
                    factory_method("staticCreateFooWithParam")
                        .with_parameters(some_param())
                        .with_static(true)
                        .with_implementation(|arguments| {
                            Ok(my_inline_service(constructor_arg(arguments, 0)))
                        }),
                )
                .with_constructor(|_| {
                    Ok(ServiceObject::new(MY_FACTORY)
                        .method("__invoke", |_, arguments| {
                            let some_param = match arg(arguments, 0) {
                                Value::Null => Value::from("someString"),
                                value => value,
                            };
                            Ok(my_inline_service(some_param))
                        })
                        .method("createFoo", |_, _| {
                            Ok(my_inline_service(Value::from("someString")))
                        })
                        .method("createFooWithParam", |_, arguments| {
                            Ok(my_inline_service(arg(arguments, 0)))
                        })
                        .into_value())
                }),
        );
}

/// The `#[AutowireInline]` attributes of `InlineAdapterConsumer::__construct()`.
fn inline_adapter_attributes() -> [AttributeMetadata; 13] {
    let factory = || Value::from(Reference::new("factory"));
    let list = |values: Vec<Value>| Value::Array(PhpArray::list(values));
    let call =
        |method: &str, arguments: Vec<Value>| list(vec![Value::from(method), list(arguments)]);
    let inline = |positional: Vec<Value>, calls: Option<Value>| {
        let mut arguments = PhpArray::list(positional);
        if let Some(calls) = calls {
            arguments.insert("calls", calls);
        }
        AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireInline".to_owned(),
            arguments,
        }
    };
    let class = || Value::from(MY_INLINE_SERVICE);
    [
        inline(vec![class()], None),
        inline(vec![class(), list(vec![Value::from("bar")])], None),
        inline(
            vec![list(vec![
                Value::from(MY_FACTORY),
                Value::from("staticCreateFoo"),
            ])],
            None,
        ),
        inline(
            vec![
                list(vec![
                    Value::from(MY_FACTORY),
                    Value::from("staticCreateFooWithParam"),
                ]),
                list(vec![Value::from("someParam")]),
            ],
            None,
        ),
        inline(vec![list(vec![factory(), Value::from("createFoo")])], None),
        inline(
            vec![
                list(vec![factory(), Value::from("createFooWithParam")]),
                list(vec![Value::from("someParam")]),
            ],
            None,
        ),
        inline(vec![list(vec![factory()])], None),
        inline(
            vec![list(vec![factory()]), list(vec![Value::from("someParam")])],
            None,
        ),
        inline(vec![class()], Some(list(vec![call("someMethod", vec![])]))),
        inline(
            vec![class()],
            Some(list(vec![
                call("someMethod1", vec![]),
                call("someMethod2", vec![]),
            ])),
        ),
        inline(
            vec![class()],
            Some(list(vec![
                call("someMethod1", vec![Value::from("someArg")]),
                call("someMethod2", vec![]),
            ])),
        ),
        inline(
            vec![class()],
            Some(list(vec![
                call("someMethod1", vec![factory()]),
                call("someMethod2", vec![]),
            ])),
        ),
        inline(
            vec![class()],
            Some(list(vec![
                call("someMethod1", vec![Value::from("%someParam%")]),
                call("someMethod2", vec![]),
            ])),
        ),
    ]
}

/// `MyInlineService`, `MyFactory` and `InlineAdapterConsumer`.
fn inline_adapter_consumer(registry: &mut ClassRegistry) {
    my_factory(registry);
    let attributes = inline_adapter_attributes();
    let parameters = INLINE_ADAPTER_CONSUMER_PROPERTIES
        .iter()
        .zip(attributes)
        .map(|(name, attribute)| {
            let mut parameter = ParameterMetadata::new(name, Some(MY_INLINE_SERVICE));
            parameter.attributes.push(attribute);
            parameter
        })
        .collect();
    registry.add_class(
        ClassMetadata::class(INLINE_ADAPTER_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
            .with_constructor(|arguments| {
                let mut object = ServiceObject::new(INLINE_ADAPTER_CONSUMER);
                for (i, name) in (0_i64..).zip(INLINE_ADAPTER_CONSUMER_PROPERTIES) {
                    object = object.with_property(name, constructor_arg(arguments, i));
                }
                Ok(object.into_value())
            }),
    );
}

/// `Tests\\Compiler\\MyCallable` (in `autowiring_classes.php`).
pub const MY_CALLABLE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\MyCallable";
/// `Tests\\Dumper\\LazyClosureConsumer` (declared in `PhpDumperTest.php`).
pub const LAZY_CLOSURE_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\LazyClosureConsumer";

/// The promoted properties of `LazyClosureConsumer::__construct()`.
const LAZY_CLOSURE_CONSUMER_PROPERTIES: [&str; 8] = [
    "foo",
    "baz",
    "buz",
    "bar",
    "getFoo",
    "getBar",
    "getDsn",
    "getDsnFromParam",
];

/// `var_dump()`, `MyCallable` and `LazyClosureConsumer`.
fn lazy_closure_consumer(registry: &mut ClassRegistry) {
    registry.add_function(FunctionMetadata {
        name: "var_dump".to_owned(),
        parameters: vec![ParameterMetadata::new("value", Some("mixed"))],
        return_type: Some("void".to_owned()),
        implementation: Some(Implementation::new(|_| Ok(Value::Null))),
        ..FunctionMetadata::default()
    });
    registry.add_class(
        ClassMetadata::class(MY_CALLABLE)
            .with_method(MethodMetadata::public("__invoke").with_return_type("void"))
            .with_method(
                MethodMetadata::public("theMethodImpl")
                    .with_return_type("int")
                    .with_static(true)
                    .with_implementation(|_| Ok(Value::Int(124))),
            )
            .with_constructor(|_| {
                Ok(ServiceObject::new(MY_CALLABLE)
                    .method("__invoke", |_, _| Ok(Value::Null))
                    .into_value())
            }),
    );
    let attribute = |class: &str, arguments: PhpArray| AttributeMetadata {
        class: format!("Symfony\\Component\\DependencyInjection\\Attribute\\{class}"),
        arguments,
    };
    let parameter =
        |name: &str, type_: &str, attribute: AttributeMetadata, default: Option<Value>| {
            let mut parameter = ParameterMetadata::new(name, Some(type_));
            parameter.attributes.push(attribute);
            match default {
                Some(default) => parameter.with_default(default),
                None => parameter,
            }
        };
    let parameters = vec![
        parameter(
            "foo",
            "Closure",
            attribute("AutowireServiceClosure", php_array!["foo"]),
            None,
        ),
        parameter(
            "baz",
            "Closure",
            attribute("Autowire", php_array!["service" => "baz"]),
            None,
        ),
        parameter(
            "buz",
            "Closure",
            attribute(
                "AutowireCallable",
                php_array!["service" => "foo", "method" => "cloneFoo"],
            ),
            None,
        ),
        parameter(
            "bar",
            "Closure",
            attribute("AutowireCallable", php_array!["service" => "my_callable"]),
            None,
        ),
        parameter(
            "getFoo",
            "string|Closure|null",
            attribute("Autowire", php_array!["env" => "FOO"]),
            Some(Value::Null),
        ),
        parameter(
            "getBar",
            "string|Stringable",
            attribute("Autowire", php_array!["env" => "BAR"]),
            Some(Value::from("bar")),
        ),
        parameter(
            "getDsn",
            "?Stringable",
            attribute("Autowire", php_array!["redis://%env(HOST)%:%env(PORT)%"]),
            Some(Value::Null),
        ),
        parameter(
            "getDsnFromParam",
            "?Stringable",
            attribute("Autowire", php_array!["%dsn_template%"]),
            Some(Value::Null),
        ),
    ];
    registry.add_class(
        ClassMetadata::class(LAZY_CLOSURE_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(parameters))
            .with_constructor(|arguments| {
                let mut object = ServiceObject::new(LAZY_CLOSURE_CONSUMER);
                for (i, name) in (0_i64..).zip(LAZY_CLOSURE_CONSUMER_PROPERTIES) {
                    object = object.with_property(name, constructor_arg(arguments, i));
                }
                Ok(object.into_value())
            }),
    );
}

/// `Tests\\Compiler\\Listener1` (in `autowiring_classes.php`).
pub const LISTENER1: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Listener1";
/// `Tests\\Compiler\\Listener2` (in `autowiring_classes.php`).
pub const LISTENER2: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\Listener2";
/// `Tests\\Compiler\\ListenerResolver` (in `autowiring_classes.php`).
pub const LISTENER_RESOLVER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\ListenerResolver";

/// `Listener1`, `Listener2` (`#[AutowireCallable]` closures of
/// `MyInlineService` methods) and `ListenerResolver`.
fn listeners(registry: &mut ClassRegistry) {
    let closure = |method: &str| {
        let mut parameter = ParameterMetadata::new("closure", Some("Closure"));
        parameter.attributes.push(AttributeMetadata {
            class: "Symfony\\Component\\DependencyInjection\\Attribute\\AutowireCallable"
                .to_owned(),
            arguments: php_array!["service" => MY_INLINE_SERVICE, "method" => method],
        });
        parameter
    };
    registry
        .add_class(
            ClassMetadata::class(LISTENER1)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![closure("someMethod1")]),
                )
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(LISTENER1)
                        .with_property("closure", constructor_arg(arguments, 0))
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(LISTENER2)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    closure("someMethod2"),
                    ParameterMetadata::new("someOtherService", Some("stdClass")),
                ]))
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(LISTENER2)
                        .with_property("closure", constructor_arg(arguments, 0))
                        .with_property("someOtherService", constructor_arg(arguments, 1))
                        .into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(LISTENER_RESOLVER)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new("container", Some("Psr\\Container\\ContainerInterface")),
                ]))
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(LISTENER_RESOLVER)
                        .with_property("container", constructor_arg(arguments, 0))
                        .into_value())
                }),
        );
}

/// `Tests\\Compiler\\AInterface` (in `autowiring_classes.php`).
pub const A_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\AInterface";
/// `Tests\\Compiler\\IInterface` (in `autowiring_classes.php`).
pub const I_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\IInterface";
/// `Tests\\Compiler\\AAndIInterfaceConsumer` (in `autowiring_classes.php`):
/// `__construct(#[Autowire(service: 'foo', lazy: true)] AInterface&IInterface $logger)`.
pub const A_AND_I_INTERFACE_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\AAndIInterfaceConsumer";

/// `Tests\\Compiler\\AAndIInterfaceImplementation` (in `compositetype_classes.php`).
pub const A_AND_I_INTERFACE_IMPLEMENTATION: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\AAndIInterfaceImplementation";
/// `Tests\\Compiler\\NullableIntersectionLazyConsumer` (in
/// `compositetype_classes.php`): `__construct(#[Autowire(lazy: true)]
/// public (AInterface&IInterface)|null $foo)`.
pub const NULLABLE_INTERSECTION_LAZY_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\NullableIntersectionLazyConsumer";

/// `AInterface`, `IInterface`, their consumers and their implementation.
fn intersection_consumers(registry: &mut ClassRegistry) {
    let mut logger =
        ParameterMetadata::new("logger", Some(&format!("{A_INTERFACE}&{I_INTERFACE}")));
    logger.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php_array!["service" => "foo", "lazy" => true],
    });
    let mut nullable_parameter =
        ParameterMetadata::new("foo", Some(&format!("({A_INTERFACE}&{I_INTERFACE})|null")));
    nullable_parameter.attributes.push(AttributeMetadata {
        class: "Symfony\\Component\\DependencyInjection\\Attribute\\Autowire".to_owned(),
        arguments: php_array!["lazy" => true],
    });
    registry
        .add_class(
            ClassMetadata::class(A_AND_I_INTERFACE_IMPLEMENTATION)
                .with_interfaces(&[A_INTERFACE, I_INTERFACE])
                .with_constructor(|_| {
                    Ok(ServiceObject::new(A_AND_I_INTERFACE_IMPLEMENTATION).into_value())
                }),
        )
        .add_class(
            ClassMetadata::class(NULLABLE_INTERSECTION_LAZY_CONSUMER)
                .with_method(
                    MethodMetadata::public("__construct").with_parameters(vec![nullable_parameter]),
                )
                .with_constructor(|arguments| {
                    Ok(ServiceObject::new(NULLABLE_INTERSECTION_LAZY_CONSUMER)
                        .with_property("foo", constructor_arg(arguments, 0))
                        .into_value())
                }),
        )
        .add_class(ClassMetadata::interface(A_INTERFACE))
        .add_class(ClassMetadata::interface(I_INTERFACE))
        .add_class(
            ClassMetadata::class(A_AND_I_INTERFACE_CONSUMER)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![logger]))
                .with_constructor(|_| {
                    Ok(ServiceObject::new(A_AND_I_INTERFACE_CONSUMER).into_value())
                }),
        );
}

/// `Tests\\Compiler\\DInterface`, `EInterface` (extends `DInterface`),
/// `I` (implements `IInterface`) and `F` (extends `I`, implements
/// `EInterface`), in `autowiring_classes.php`.
pub const D_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\DInterface";
pub const E_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\EInterface";
pub const COMPILER_I: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\I";
pub const COMPILER_F: &str = "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\F";

/// `DInterface`, `EInterface`, `I` and `F`.
fn dedup_proxy_classes(registry: &mut ClassRegistry) {
    registry
        .add_class(ClassMetadata::interface(D_INTERFACE))
        .add_class(ClassMetadata::interface(E_INTERFACE).with_interfaces(&[D_INTERFACE]))
        .add_class(
            ClassMetadata::class(COMPILER_I)
                .with_interfaces(&[I_INTERFACE])
                .with_constructor(|_| Ok(ServiceObject::new(COMPILER_I).into_value())),
        )
        .add_class(
            ClassMetadata::class(COMPILER_F)
                .with_parent(COMPILER_I)
                .with_interfaces(&[E_INTERFACE])
                .with_constructor(|_| Ok(ServiceObject::new(COMPILER_F).into_value())),
        );
}

/// `Tests\\Dumper\\LazyProxyArgumentConsumer`.
pub const LAZY_PROXY_ARGUMENT_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\LazyProxyArgumentConsumer";
/// `Tests\\Dumper\\LazyProxyInterfaceArgumentConsumer`.
pub const LAZY_PROXY_INTERFACE_ARGUMENT_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Dumper\\LazyProxyInterfaceArgumentConsumer";
/// `Tests\\Compiler\\LazyProxyTestInterface` (in `autowiring_classes.php`).
pub const LAZY_PROXY_TEST_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\LazyProxyTestInterface";
/// `Tests\\Compiler\\FinalLazyProxyImplementation` (in
/// `autowiring_classes.php`).
pub const FINAL_LAZY_PROXY_IMPLEMENTATION: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\FinalLazyProxyImplementation";

/// The classes of the `LazyProxyArgument` tests.
fn lazy_proxy_argument_classes(registry: &mut ClassRegistry) {
    for (consumer, type_) in [
        (LAZY_PROXY_ARGUMENT_CONSUMER, COMPILER_FOO),
        (
            LAZY_PROXY_INTERFACE_ARGUMENT_CONSUMER,
            LAZY_PROXY_TEST_INTERFACE,
        ),
    ] {
        registry.add_class(
            ClassMetadata::class(consumer)
                .with_method(
                    MethodMetadata::public("__construct")
                        .with_parameters(vec![ParameterMetadata::new("foo", Some(type_))]),
                )
                .with_constructor(move |arguments| {
                    Ok(ServiceObject::new(consumer)
                        .with_property("foo", constructor_arg(arguments, 0))
                        .into_value())
                }),
        );
    }
    let get_self = || MethodMetadata::public("getSelf").with_return_type("self");
    let mut declared = get_self();
    declared.is_abstract = true;
    registry.add_class(ClassMetadata::interface(LAZY_PROXY_TEST_INTERFACE).with_method(declared));
    let mut implementation = ClassMetadata::class(FINAL_LAZY_PROXY_IMPLEMENTATION)
        .with_interfaces(&[LAZY_PROXY_TEST_INTERFACE])
        .with_method(get_self())
        .with_constructor(|_| {
            Ok(ServiceObject::new(FINAL_LAZY_PROXY_IMPLEMENTATION)
                .implements(LAZY_PROXY_TEST_INTERFACE)
                .into_value())
        });
    implementation.is_final = true;
    registry.add_class(implementation);
}

/// `Tests\\Compiler\\AutowireCallableTarget` (in `IntegrationTest.php`).
pub const AUTOWIRE_CALLABLE_TARGET: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\AutowireCallableTarget";
/// `Tests\\Compiler\\AutowireCallableConsumer` (in `IntegrationTest.php`).
pub const AUTOWIRE_CALLABLE_CONSUMER: &str =
    "Symfony\\Component\\DependencyInjection\\Tests\\Compiler\\AutowireCallableConsumer";

/// The classes of `testAutowireCallablesAreLazyByDefault`.
fn autowire_callable_classes(registry: &mut ClassRegistry) {
    registry.add_class(
        ClassMetadata::class(AUTOWIRE_CALLABLE_TARGET)
            .with_method(MethodMetadata::public("__invoke").with_return_type("string"))
            .with_method(MethodMetadata::public("format").with_return_type("string"))
            .with_constructor(|_| {
                Ok(ServiceObject::new(AUTOWIRE_CALLABLE_TARGET)
                    .method("__invoke", |_, _| Ok(Value::from("callable")))
                    .method("format", |_, _| Ok(Value::from("formatted")))
                    .into_value())
            }),
    );
    let parameter = |name: &str, attribute: &str, arguments: PhpArray| {
        let mut parameter = ParameterMetadata::new(name, Some("Closure"));
        parameter.attributes.push(AttributeMetadata {
            class: format!("Symfony\\Component\\DependencyInjection\\Attribute\\{attribute}"),
            arguments,
        });
        parameter
    };
    registry.add_class(
        ClassMetadata::class(AUTOWIRE_CALLABLE_CONSUMER)
            .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                parameter(
                    "callable",
                    "AutowireCallable",
                    php_array!["service" => "callable"],
                ),
                parameter("format", "AutowireMethodOf", php_array!["method"]),
                parameter(
                    "eagerCallable",
                    "AutowireCallable",
                    php_array!["service" => "eager_callable", "lazy" => false],
                ),
            ]))
            .with_constructor(|arguments| {
                Ok(ServiceObject::new(AUTOWIRE_CALLABLE_CONSUMER)
                    .with_property("callable", constructor_arg(arguments, 0))
                    .with_property("format", constructor_arg(arguments, 1))
                    .with_property("eagerCallable", constructor_arg(arguments, 2))
                    .into_value())
            }),
    );
}
