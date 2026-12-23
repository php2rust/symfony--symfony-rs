//! Replays `data/dumped_container.json`
//! (`oracle/recorders/di_dumped_container.php`, `scripts/record.sh
//! di-dumped-container`): what `PhpDumper` refuses, by
//! `ContainerBuilder::dump()`, and how two containers loaded from one dump
//! run, by `DumpedContainer::load()`: synthetic services and `kernel`, env
//! vars read by each container, `reset()`, and what is set or changed in
//! one container only.
//!
//! Upstream: none

use std::sync::{Arc, Mutex};

use php_value::object::{ArrayObject, EnumCase, StdClass};
use php_value::stream::temp_stream;
use php_value::{Key, PhpArray, Value, php_array};
use serde_json::{Value as Json, json};
use symfony_dependency_injection::argument::{
    AbstractArgument, IteratorArgument, ServiceClosureArgument,
};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::closure::Closure;
use symfony_dependency_injection::container_builder::{
    ContainerBuilder, DumpedContainer, GlobalsEnvVarResolver,
};
use symfony_dependency_injection::container_interface::{
    ContainerInterface, ContainerProtected as _, InvalidBehavior,
};
use symfony_dependency_injection::exception::{Error, Result};
use symfony_dependency_injection::object::downcast;
use symfony_dependency_injection::service_object::ServiceObject;
use symfony_dependency_injection::{Alias, Definition, DefinitionError, Reference};
use symfony_dotenv::Globals;
use symfony_expression_language::Expression;

const FOO: &str = "Fixture\\Foo";

fn data() -> Json {
    serde_json::from_str(include_str!("data/dumped_container.json")).unwrap()
}

/// `new Foo(...$args)`.
fn new_foo(args: PhpArray) -> Value {
    ServiceObject::new(FOO)
        .with_property("args", Value::Array(args))
        .with_property("changed", Value::Bool(false))
        .method("setBar", |_, _| Ok(Value::Null))
        .into_value()
}

fn foo_of(arg: &str) -> Value {
    new_foo(PhpArray::list([Value::from(arg)]))
}

fn builder() -> ContainerBuilder {
    let mut registry = ClassRegistry::new();
    registry.add_class(
        ClassMetadata::class(FOO)
            .with_constructor(|args| Ok(new_foo(args.clone())))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(MethodMetadata::public("setBar"))
            .with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_implementation(|args| Ok(new_foo(args.clone()))),
            )
            .with_method(
                MethodMetadata::public("configure")
                    .with_static(true)
                    .with_implementation(|_| Ok(Value::Null)),
            ),
    );
    let mut builder = ContainerBuilder::new();
    builder.set_class_registry(Arc::new(registry));
    builder
}

fn failure(error: &Error) -> Json {
    json!([error.class(), error.message()])
}

// ----- what dump() refuses -----

fn std_class() -> Value {
    StdClass::object(PhpArray::new())
}

fn foo(builder: &mut ContainerBuilder) -> Definition {
    let definition = builder.register("foo", Some(FOO)).unwrap();
    definition.set_public(true);
    definition
}

fn foo_with(builder: &mut ContainerBuilder, argument: impl Into<Value>) {
    foo(builder).add_argument(argument);
}

fn inline(arguments: PhpArray) -> Definition {
    Definition::new(Some(FOO), arguments)
}

fn with_call() -> Definition {
    let definition = inline(PhpArray::new());
    definition
        .add_method_call("setBar", php_array![1], false)
        .unwrap();
    definition
}

fn in_closure(definition: &Definition) -> Value {
    ServiceClosureArgument::new(definition.to_value()).to_value()
}

fn hearts() -> Value {
    Value::Object(EnumCase::new("Fixture\\Suit", "Hearts", None).object())
}

fn env(builder: &mut ContainerBuilder, name: &str) -> String {
    let placeholder = builder
        .get_parameter_bag_mut()
        .get(&format!("env({name})"))
        .unwrap();
    placeholder
        .to_php_string()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// The container of a recorded case.
#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn configure(c: &mut ContainerBuilder, case: &str) {
    let parameter = |c: &mut ContainerBuilder, value: Value| {
        c.set_parameter("p", Value::Array(php_array!["a" => value]))
            .unwrap();
    };
    match case {
        "nothing" => {
            foo(c);
        }
        "object argument" => foo_with(c, std_class()),
        "closure argument" => foo_with(c, Closure::object(|_| Ok(Value::Int(1)))),
        "object in an array" => foo_with(
            c,
            Value::Array(php_array![
                "a" => php_array!["b" => Value::new_object(ArrayObject::new(PhpArray::new()))],
            ]),
        ),
        "resource argument" => foo_with(c, Value::Resource(temp_stream(b""))),
        "object property" => {
            foo(c).set_property("bar", std_class());
        }
        "object in a method call" => {
            foo(c)
                .add_method_call("setBar", PhpArray::list([std_class()]), false)
                .unwrap();
        }
        "object in an iterator" => foo_with(
            c,
            IteratorArgument::new(PhpArray::list([std_class()])).to_value(),
        ),
        "object in a service closure" => {
            foo_with(c, ServiceClosureArgument::new(std_class()).to_value());
        }
        "object in an inline definition" => {
            foo_with(c, inline(PhpArray::list([std_class()])).to_value());
        }
        "object in a private service in use" => {
            c.register("bar", Some(FOO))
                .unwrap()
                .add_argument(std_class());
            foo_with(c, Reference::new("bar"));
        }
        "object in a removed service" => {
            c.register("bar", Some(FOO))
                .unwrap()
                .add_argument(std_class());
            foo(c);
        }
        "object in a synthetic service" => {
            foo(c).set_synthetic(true).add_argument(std_class());
        }
        "object in a service with an error" => {
            foo(c)
                .add_argument(std_class())
                .add_error(DefinitionError::Text("broken".to_owned()));
        }
        "object in a factory" => {
            foo(c).set_factory(Value::Array(PhpArray::list([
                inline(PhpArray::list([std_class()])).to_value(),
                Value::from("create"),
            ])));
        }
        "object in a configurator" => {
            foo(c).set_configurator(Value::Array(PhpArray::list([
                inline(PhpArray::list([std_class()])).to_value(),
                Value::from("configure"),
            ])));
        }
        "abstract argument" => foo_with(c, AbstractArgument::new("set by a pass").to_value()),
        "enum argument" => foo_with(c, hearts()),
        "method call of an inline argument" => foo_with(c, with_call().to_value()),
        "method call in a service closure" => foo_with(c, in_closure(&with_call())),
        "property in an iterator" => {
            let definition = inline(PhpArray::new());
            definition.set_property("bar", 1);
            foo_with(
                c,
                IteratorArgument::new(PhpArray::list([definition.to_value()])).to_value(),
            );
        }
        "configurator in a service closure" => {
            let definition = inline(PhpArray::new());
            definition.set_configurator(Value::Array(php_array![FOO, "configure"]));
            foo_with(c, in_closure(&definition));
        }
        "method call below a service closure" => foo_with(
            c,
            in_closure(&inline(PhpArray::list([with_call().to_value()]))),
        ),
        "unused env" => {
            env(c, "UNUSED_A");
            env(c, "int:UNUSED_B");
            foo(c);
        }
        "env used by a removed service" => {
            c.register("bar", Some(FOO))
                .unwrap()
                .add_argument("%env(UNUSED_A)%");
            foo(c);
        }
        "object in a parameter" => parameter(c, std_class()),
        "closure in a parameter" => parameter(c, Closure::object(|_| Ok(Value::Int(1)))),
        "reference in a parameter" => parameter(
            c,
            Value::Array(php_array!["b" => Value::from(Reference::new("foo"))]),
        ),
        "definition in a parameter" => c
            .set_parameter(
                "p",
                Value::Array(PhpArray::list([inline(PhpArray::new()).to_value()])),
            )
            .unwrap(),
        "iterator in a parameter" => {
            parameter(c, IteratorArgument::new(PhpArray::new()).to_value());
        }
        "expression in a parameter" => parameter(c, Expression::object("1 + 1")),
        "abstract argument in a parameter" => {
            parameter(c, AbstractArgument::new("set by a pass").to_value());
        }
        "enum in a parameter" => parameter(c, hearts()),
        "env in a parameter name" => {
            let name = env(c, "NAME");
            c.set_parameter(&format!("p.{name}"), 1).unwrap();
        }
        _ => panic!("unknown case {case}"),
    }
}

#[test]
fn dump_refuses_what_php_dumper_refuses() {
    let data = data();
    for (case, recorded) in data["refused"].as_object().unwrap() {
        let mut builder = builder();
        if case != "uncompiled" {
            configure(&mut builder, case);
            if let Err(e) = builder.compile(false) {
                assert_eq!(
                    *recorded,
                    json!(["compile", e.class(), e.message()]),
                    "{case}"
                );
                continue;
            }
        }
        let dumped = builder.dump(0);
        let expected = match recorded[0].as_str() {
            // PHP dumps it and fails in `require`: refused by dump() here
            Some("load") => json!([recorded[1], recorded[2]]),
            Some("loaded") => {
                let parameter = dumped.unwrap().load().get_parameter("p").unwrap();
                let Value::Array(parameter) = parameter else {
                    panic!("{case}: an array")
                };
                let value = parameter.get(&Key::from("a")).unwrap();
                assert_eq!(recorded[1], json!(value.debug_type()), "{case}");
                continue;
            }
            _ => recorded.clone(),
        };
        let actual = dumped.map_or_else(|e| failure(&e), |_| Json::Null);
        assert_eq!(expected, actual, "{case}");
    }
}

// ----- how a loaded container runs -----

type Container = Arc<Mutex<ContainerBuilder>>;

fn load(dumped: &DumpedContainer, globals: &Arc<Mutex<Globals>>) -> Container {
    let mut builder = dumped.load();
    builder.set_env_var_resolver(Arc::new(GlobalsEnvVarResolver(globals.clone())));
    let container = Arc::new(Mutex::new(builder));
    container
        .lock()
        .unwrap()
        .set_shared(Arc::downgrade(&container));
    container
}

fn get(container: &Container, id: &str) -> Result<Value> {
    ContainerInterface::get(container.as_ref(), id, InvalidBehavior::Exception)
        .map(Option::unwrap_or_default)
}

fn args(service: &Value) -> PhpArray {
    let Some(Value::Array(args)) = downcast::<ServiceObject>(service).unwrap().property("args")
    else {
        panic!("a Foo")
    };
    args
}

fn arg(service: &Value, index: i64) -> Value {
    args(service).get(&Key::Int(index)).cloned().unwrap()
}

fn texts(args: &PhpArray) -> Json {
    args.values()
        .map(|v| v.to_php_string().unwrap().to_string_lossy().into_owned())
        .collect()
}

fn args_of(container: &Container, id: &str) -> Result<Json> {
    get(container, id).map(|service| texts(&args(&service)))
}

/// `\array_slice($container->get('foo')->args, 0, 2)`.
fn foo_envs(container: &Container) -> Result<Json> {
    get(container, "foo")
        .map(|service| texts(&PhpArray::list(args(&service).values().take(2).cloned())))
}

/// `$container->get('foo')->args[3]->args`.
fn foo_kernel(container: &Container) -> Result<Json> {
    get(container, "foo").map(|service| texts(&args(&arg(&service, 3))))
}

fn foo_changed(container: &Container) -> Result<Json> {
    get(container, "foo").map(|service| {
        json!(
            downcast::<ServiceObject>(&service)
                .unwrap()
                .property("changed")
                .is_some_and(|changed| changed.is_truthy())
        )
    })
}

fn initialized(container: &Container, id: &str) -> Json {
    json!(ContainerInterface::initialized(container.as_ref(), id))
}

fn has(container: &Container, id: &str) -> Json {
    json!(ContainerInterface::has(container.as_ref(), id))
}

fn set(container: &Container, id: &str, service: Value) -> Result<Json> {
    ContainerInterface::set(container.as_ref(), id, Some(service)).map(|()| Json::Null)
}

/// The container of the recorder's second half, compiled.
fn compiled() -> ContainerBuilder {
    let mut c = builder();
    c.set_parameter("plain", "p").unwrap();
    c.set_parameter("dsn", "dsn:%env(DUMPED_DSN)%").unwrap();
    for id in ["kernel", "request"] {
        c.register(id, Some(FOO))
            .unwrap()
            .set_synthetic(true)
            .set_public(true);
    }
    foo(&mut c).set_arguments(PhpArray::list([
        Value::from("%env(DUMPED_DSN)%"),
        Value::from("%dsn%"),
        Value::from(Reference::new("private")),
        Value::from(Reference::new("kernel")),
    ]));
    c.register("private", Some(FOO)).unwrap();
    c.register("shares_private", Some(FOO))
        .unwrap()
        .set_public(true)
        .add_argument(Reference::new("private"));
    c.register("not_shared", Some(FOO))
        .unwrap()
        .set_public(true)
        .set_shared(false);
    c.set_alias("foo_alias", Alias::new("foo", true)).unwrap();
    c.compile(false).unwrap();
    c
}

#[test]
#[expect(clippy::too_many_lines, reason = "one step per recorded line")]
fn loaded_containers_run_as_phps() {
    let globals = Arc::new(Mutex::new(Globals::default()));
    let dsn = |value: &str| {
        globals
            .lock()
            .unwrap()
            .env
            .insert("DUMPED_DSN", Value::from(value));
    };
    dsn("at the dump");
    let dumped = compiled().dump(1000).unwrap();

    let mut steps = Vec::new();
    let mut step = |name: &str, result: Result<Json>| {
        steps.push(json!([name, result.unwrap_or_else(|e| failure(&e))]));
    };

    dsn("one");
    let one = load(&dumped, &globals);
    step("one is compiled", Ok(json!(one.is_compiled())));
    step("one has request", Ok(has(&one, "request")));
    step("one gets request", args_of(&one, "request"));
    step("one initialized foo", Ok(initialized(&one, "foo")));
    step(
        "one removed private",
        Ok(json!(
            one.get_removed_ids().iter().any(|id| id == "private")
        )),
    );
    step("one gets private", args_of(&one, "private"));
    set(&one, "kernel", foo_of("kernel one")).unwrap();
    set(&one, "request", foo_of("request one")).unwrap();
    step("one gets request when set", args_of(&one, "request"));
    step("one foo envs", foo_envs(&one));
    step("one foo kernel", foo_kernel(&one));
    step(
        "one initialized foo_alias",
        Ok(initialized(&one, "foo_alias")),
    );
    let private = arg(&get(&one, "foo").unwrap(), 2);
    let shared = arg(&get(&one, "shares_private").unwrap(), 0);
    step("one shares private", Ok(json!(private.identical(&shared))));
    let not_shared = get(&one, "not_shared").unwrap();
    step(
        "one not_shared twice",
        Ok(json!(
            not_shared.identical(&get(&one, "not_shared").unwrap())
        )),
    );
    step("one sets foo", set(&one, "foo", foo_of("")));
    step(
        "one sets unknown",
        set(&one, "unknown", foo_of("unknown one")),
    );
    downcast::<ServiceObject>(&get(&one, "foo").unwrap())
        .unwrap()
        .set_property("changed", Value::Bool(true));

    dsn("two");
    let two = load(&dumped, &globals);
    step("two initialized foo", Ok(initialized(&two, "foo")));
    step("two has unknown", Ok(has(&two, "unknown")));
    step("two gets kernel", args_of(&two, "kernel"));
    step(
        "two gets kernel or null",
        ContainerInterface::get(two.as_ref(), "kernel", InvalidBehavior::Null)
            .map(|kernel| kernel.map_or(Json::Null, |kernel| texts(&args(&kernel)))),
    );
    step("two foo without kernel", args_of(&two, "foo"));
    set(&two, "kernel", foo_of("kernel two")).unwrap();
    step("two foo envs", foo_envs(&two));
    step("two foo kernel", foo_kernel(&two));
    step("two foo changed", foo_changed(&two));
    step(
        "two dsn",
        two.get_parameter("dsn")
            .map(|dsn| json!(dsn.to_php_string().unwrap().to_string_lossy())),
    );
    step(
        "two sets a parameter",
        ContainerInterface::set_parameter(two.as_ref(), "plain", Value::from("changed"))
            .map(|()| Json::Null),
    );
    step("one foo envs after two", foo_envs(&one));

    one.reset();
    step(
        "one initialized foo after reset",
        Ok(initialized(&one, "foo")),
    );
    step("one has unknown after reset", Ok(has(&one, "unknown")));
    step("one gets kernel after reset", args_of(&one, "kernel"));
    set(&one, "kernel", foo_of("kernel one again")).unwrap();
    dsn("three");
    step("one foo envs after reset", foo_envs(&one));
    step("one foo kernel after reset", foo_kernel(&one));
    step("one foo changed after reset", foo_changed(&one));
    step(
        "two initialized foo after one reset",
        Ok(initialized(&two, "foo")),
    );

    let recorded = data();
    for (recorded, actual) in recorded["loaded"].as_array().unwrap().iter().zip(&steps) {
        assert_eq!(recorded, actual);
    }
    assert_eq!(recorded["loaded"].as_array().unwrap().len(), steps.len());
}

/// A dumped container's code cannot change: what a caller does to the
/// definitions of the builder or of one loaded container, inline ones
/// included, reaches no other.
#[test]
fn definitions_are_not_shared() {
    let mut c = builder();
    let inline_definition = inline(php_array!["kept"]);
    foo(&mut c).add_argument(
        IteratorArgument::new(PhpArray::list([
            inline_definition.to_value(),
            inline_definition.to_value(),
        ]))
        .to_value(),
    );
    c.set_alias("foo_alias", Alias::new("foo", true)).unwrap();
    c.compile(false).unwrap();
    let dumped = c.dump(0).unwrap();

    let inlined = |container: &ContainerBuilder| {
        let arguments = container.get_definition("foo").unwrap().arguments();
        let iterator = IteratorArgument::from_value(arguments.get(&Key::Int(0)).unwrap()).unwrap();
        iterator
            .values()
            .values()
            .map(|v| Definition::from_value(v).unwrap())
            .collect::<Vec<_>>()
    };
    let change = |container: &ContainerBuilder| {
        container.get_definition("foo").unwrap().set_shared(false);
        container.get_alias("foo_alias").unwrap().set_public(false);
        for definition in inlined(container) {
            definition.set_arguments(php_array!["changed"]);
        }
    };
    change(&c);
    change(&dumped.load());

    let loaded = dumped.load();
    assert!(loaded.get_definition("foo").unwrap().is_shared());
    assert!(loaded.get_alias("foo_alias").unwrap().is_public());
    let inlined = inlined(&loaded);
    assert_eq!(2, inlined.len());
    assert!(
        inlined[0].to_value().identical(&inlined[1].to_value()),
        "one definition used twice stays one"
    );
    let argument = inlined[0].arguments().get(&Key::Int(0)).cloned().unwrap();
    assert!(argument.identical(&Value::from("kept")));
}

/// `new $class($buildParameters)`.
#[test]
fn a_loaded_container_has_the_build_parameters() {
    let dumped = compiled().dump(1000).unwrap();
    let (one, two) = (dumped.load(), dumped.load());

    assert!(
        one.get_parameter("container.build_time")
            .unwrap()
            .identical(&Value::Int(1000))
    );
    for name in ["container.build_hash", "container.build_id"] {
        assert!(
            one.get_parameter(name)
                .unwrap()
                .identical(&two.get_parameter(name).unwrap())
        );
    }
}
