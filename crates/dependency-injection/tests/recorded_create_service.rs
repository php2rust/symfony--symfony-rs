//! Replays `data/create_service.json` (`oracle/recorders/di_create_service.php`,
//! `scripts/record.sh di-create-service`): `ContainerBuilder::get()`
//! creating services from their definitions (constructors, named
//! arguments, factories, properties, method calls and withers,
//! configurators, sharing, inline definitions, circular references,
//! eviction after a failed setup, deprecated classes) and its errors.
//!
//! The recorder's `Fixture` classes are declared here in a
//! [`ClassRegistry`], with Rust constructors, static methods and a
//! function that do what the PHP ones do: log what happens in order and
//! number each object.
//!
//! Upstream: none
#![allow(clippy::unwrap_used, clippy::too_many_lines, clippy::disallowed_names)]

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::value::PhpObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, FunctionMetadata, Implementation, MethodMetadata,
    PropertyMetadata,
};
use php2rs_rustfony_dependency_injection::container_builder::ContainerBuilder;
use php2rs_rustfony_dependency_injection::container_interface::InvalidBehavior;
use php2rs_rustfony_dependency_injection::definition::Definition;
use php2rs_rustfony_dependency_injection::exception::{Error, ErrorKind};
use php2rs_rustfony_dependency_injection::reference::Reference;
use php2rs_rustfony_dependency_injection::service_object::ServiceObject;
use serde_json::{Value as Json, json};

fn data() -> Json {
    serde_json::from_str(include_str!("data/create_service.json")).unwrap()
}

/// `Fixture\Log`: the events and the object counter.
#[derive(Default)]
struct Log {
    events: Vec<String>,
    count: i64,
}

type Shared = Arc<Mutex<Log>>;

fn event(log: &Shared, text: String) {
    log.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .events
        .push(text);
}

/// `++Log::$count`.
fn next(log: &Shared) -> i64 {
    let mut log = log.lock().unwrap_or_else(PoisonError::into_inner);
    log.count += 1;
    log.count
}

/// A scalar's string form.
fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_default(|s| s.to_string_lossy().into_owned())
}

fn n_of(object: &ServiceObject) -> String {
    object.property("n").as_ref().map_or_default(text)
}

fn short(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}

/// `$this->seen[] = [$what, $args, $p]`.
fn see(object: &ServiceObject, what: &str, args: Value, p: Value) {
    let mut seen = match object.property("seen") {
        Some(Value::Array(seen)) => seen,
        _ => PhpArray::new(),
    };
    let _ = seen.push(Value::Array(PhpArray::list([Value::from(what), args, p])));
    object.set_property("seen", Value::Array(seen));
}

/// A `Fixture\Foo` with `properties` (`n`, `args`, `seen`, ...).
fn foo_object(log: &Shared, properties: &PhpArray) -> ServiceObject {
    let mut object = ServiceObject::new("Fixture\\Foo");
    for (k, v) in properties.iter() {
        object = object.with_property(&String::from_utf8_lossy(&k.bytes()), v.clone());
    }
    let (l1, l2, l3) = (log.clone(), log.clone(), log.clone());
    object
        .method("setBar", move |this, args| {
            event(&l1, format!("call Foo#{}->setBar", n_of(this)));
            see(
                this,
                "setBar",
                Value::Array(PhpArray::list(args.iter().cloned())),
                this.property("p").unwrap_or_default(),
            );
            Ok(Value::Null)
        })
        .method("withBar", move |this, args| {
            event(&l2, format!("call Foo#{}->withBar", n_of(this)));
            let properties = this.properties();
            let clone = foo_object(&l2, &properties);
            clone.set_property("n", Value::from(next(&l2)));
            see(
                &clone,
                "withBar",
                Value::Array(PhpArray::list(args.iter().cloned())),
                Value::Null,
            );
            event(
                &l2,
                format!("clone Foo#{} as Foo#{}", n_of(this), n_of(&clone)),
            );
            Ok(clone.into_value())
        })
        .method("fail", move |this, _| {
            event(&l3, format!("call Foo#{}->fail", n_of(this)));
            Err(Error::new(
                ErrorKind::Other("RuntimeException".to_owned()),
                format!("Foo#{} failed.", n_of(this)),
            ))
        })
}

/// `new Foo(...$args)`.
fn new_foo(log: &Shared, args: &PhpArray) -> Value {
    let n = next(log);
    event(log, format!("new Foo#{n}"));
    let mut properties = PhpArray::new();
    properties.insert(Key::from("n"), Value::from(n));
    properties.insert(Key::from("args"), Value::Array(args.clone()));
    properties.insert(Key::from("seen"), Value::Array(PhpArray::new()));
    foo_object(log, &properties).into_value()
}

/// An object of `class` with only its number, logged as `new Short#n`.
fn numbered(log: &Shared, class: &str) -> ServiceObject {
    let n = next(log);
    event(log, format!("new {}#{n}", short(class)));
    ServiceObject::new(class).with_property("n", Value::from(n))
}

fn as_object(value: &Value) -> Option<&ServiceObject> {
    php2rs_rustfony_dependency_injection::object::downcast::<ServiceObject>(value)
}

/// The recorder's classes and function, logging into `log`.
fn fixtures(log: &Shared) -> Arc<ClassRegistry> {
    let mut registry = ClassRegistry::new();
    let l = log.clone();
    let foo_create = log.clone();
    registry.add_class(
        ClassMetadata::class("Fixture\\Foo")
            .with_constructor(move |args| Ok(new_foo(&l, args)))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_implementation(move |args| {
                        event(&foo_create, "static Foo::create".to_owned());
                        Ok(new_foo(&foo_create, args))
                    }),
            )
            .with_method(MethodMetadata::public("setBar"))
            .with_method(MethodMetadata::public("withBar"))
            .with_method(MethodMetadata::public("fail")),
    );

    let l = log.clone();
    registry.add_class(
        ClassMetadata::class("Fixture\\Named")
            .with_constructor(move |args| {
                let n = next(&l);
                event(&l, format!("new Named#{n}"));
                let mut named = PhpArray::new();
                for (i, (name, default)) in
                    [("a", "A"), ("b", "B"), ("c", "C")].into_iter().enumerate()
                {
                    let value = args
                        .get(&Key::Int(i64::try_from(i).unwrap_or_default()))
                        .or_else(|| args.get(&Key::from(name)))
                        .cloned()
                        .unwrap_or_else(|| Value::from(default));
                    named.insert(Key::from(name), value);
                }
                Ok(ServiceObject::new("Fixture\\Named")
                    .with_property("n", Value::from(n))
                    .with_property("args", Value::Array(named))
                    .into_value())
            })
            .with_method(MethodMetadata::public("__construct")),
    );

    registry.add_class(
        ClassMetadata::class("Fixture\\NoConstructor").with_property(PropertyMetadata {
            name: "kind".to_owned(),
            type_: Some("string".to_owned()),
            default: Some(Value::from("none")),
            ..PropertyMetadata::default()
        }),
    );

    let l = log.clone();
    registry.add_class(
        ClassMetadata::class("Fixture\\FooFactory")
            .with_constructor(move |_| {
                let make = l.clone();
                Ok(numbered(&l, "Fixture\\FooFactory")
                    .method("make", move |this, args| {
                        event(&make, format!("call FooFactory#{}->make", n_of(this)));
                        Ok(new_foo(&make, &PhpArray::list(args.iter().cloned())))
                    })
                    .into_value())
            })
            .with_method(MethodMetadata::public("__construct"))
            .with_method(MethodMetadata::public("make")),
    );

    let l = log.clone();
    let configure_static = log.clone();
    registry.add_class(
        ClassMetadata::class("Fixture\\Configurator")
            .with_constructor(move |_| {
                let configure = l.clone();
                Ok(numbered(&l, "Fixture\\Configurator")
                    .method("configure", move |_, args| {
                        let service = args.first().and_then(as_object);
                        if let Some(service) = service {
                            event(
                                &configure,
                                format!("configure {}#{}", short(service.class()), n_of(service)),
                            );
                            see(
                                service,
                                "configured",
                                Value::Array(PhpArray::new()),
                                Value::Null,
                            );
                        }
                        Ok(Value::Null)
                    })
                    .into_value())
            })
            .with_method(MethodMetadata::public("__construct"))
            .with_method(MethodMetadata::public("configure"))
            .with_method(
                MethodMetadata::public("configureStatic")
                    .with_static(true)
                    .with_implementation(move |args| {
                        if let Some(service) = args.get(&Key::Int(0)).and_then(as_object) {
                            event(
                                &configure_static,
                                format!(
                                    "configureStatic {}#{}",
                                    short(service.class()),
                                    n_of(service)
                                ),
                            );
                        }
                        Ok(Value::Null)
                    }),
            ),
    );

    let l = log.clone();
    let old_create = log.clone();
    registry.add_class(
        ClassMetadata::class("Fixture\\Old")
            .with_doc_comment("/**\n * @deprecated since 1.0\n */")
            .with_constructor(move |_| Ok(numbered(&l, "Fixture\\Old").into_value()))
            .with_method(MethodMetadata::public("__construct"))
            .with_method(
                MethodMetadata::public("create")
                    .with_static(true)
                    .with_implementation(move |_| Ok(new_foo(&old_create, &PhpArray::new()))),
            ),
    );

    let l = log.clone();
    registry.add_function(FunctionMetadata {
        name: "Fixture\\make_foo".to_owned(),
        implementation: Some(Implementation::new(move |args| {
            event(&l, "function make_foo".to_owned());
            Ok(new_foo(&l, args))
        })),
        ..FunctionMetadata::default()
    });

    Arc::new(registry)
}

fn list(values: impl IntoIterator<Item = Value>) -> PhpArray {
    PhpArray::list(values)
}

fn reference(id: &str) -> Value {
    Reference::new(id).into()
}

fn register(c: &mut ContainerBuilder, id: &str, class: &str) -> Definition {
    c.register(id, Some(class)).unwrap()
}

/// The recorder's scenario `name`.
fn build(name: &str, c: &mut ContainerBuilder) {
    let foo = "Fixture\\Foo";
    match name {
        "constructor" => {
            c.set_parameter("p", "P").unwrap();
            register(c, "bar", "stdClass");
            register(c, "foo", foo).set_arguments(list([
                Value::from(1),
                Value::from("%p%"),
                reference("bar"),
                Value::from("%%escaped"),
            ]));
        }
        "non_shared" => {
            register(c, "foo", foo).set_shared(false);
        }
        "named" => {
            let mut named = PhpArray::new();
            named.insert(Key::from("$c"), Value::from(3));
            named.insert(Key::from("$a"), Value::from(1));
            register(c, "named", "Fixture\\Named").set_arguments(named);
            let mut mixed = PhpArray::list([Value::from(1)]);
            mixed.insert(Key::from("$c"), Value::from(3));
            register(c, "positional_then_named", "Fixture\\Named").set_arguments(mixed);
        }
        "class_parameter" => {
            c.set_parameter("class", foo).unwrap();
            register(c, "foo", "%class%").set_arguments(list([Value::from("x")]));
        }
        "no_constructor" => {
            register(c, "none", "Fixture\\NoConstructor")
                .set_arguments(list([Value::from("ignored")]));
            register(c, "std", "stdClass");
        }
        "unknown_class" => {
            register(c, "nope", "Fixture\\Nope");
        }
        "properties_calls_configurator" => {
            register(c, "configurator", "Fixture\\Configurator");
            let d = register(c, "foo", foo);
            d.set_property("p", "P1");
            d.set_property("q", reference("configurator"));
            d.add_method_call(
                "setBar",
                list([Value::from("%%x"), reference("configurator")]),
                false,
            )
            .unwrap();
            d.add_method_call("setBar", list([Value::from(2)]), false)
                .unwrap();
            d.set_configurator(list([reference("configurator"), Value::from("configure")]));
        }
        "static_configurator" => {
            register(c, "foo", foo).set_configurator(list([
                Value::from("Fixture\\Configurator"),
                Value::from("configureStatic"),
            ]));
        }
        "inline_configurator" => {
            register(c, "foo", foo).set_configurator(list([
                Definition::new(Some("Fixture\\Configurator"), PhpArray::new()).into(),
                Value::from("configure"),
            ]));
        }
        "not_callable_configurator" => {
            register(c, "foo", foo)
                .set_configurator(list([reference("configurator"), Value::from("nope")]));
            register(c, "configurator", "Fixture\\Configurator");
        }
        "wither" => {
            let d = register(c, "foo", foo);
            d.add_method_call("setBar", list([Value::from(1)]), false)
                .unwrap();
            d.add_method_call("withBar", list([Value::from(2)]), true)
                .unwrap();
            d.add_method_call("setBar", list([Value::from(3)]), false)
                .unwrap();
            d.add_method_call("withBar", list([Value::from(4)]), true)
                .unwrap();
        }
        "factory_static" => {
            let d = register(c, "foo", foo);
            d.set_factory(list([Value::from(foo), Value::from("create")]));
            d.set_arguments(list([Value::from(1), Value::from(2)]));
        }
        "factory_service" => {
            register(c, "factory", "Fixture\\FooFactory");
            for (id, arg) in [("foo", "a"), ("foo2", "b")] {
                let d = register(c, id, foo);
                d.set_factory(list([reference("factory"), Value::from("make")]));
                d.set_arguments(list([Value::from(arg)]));
            }
        }
        "factory_inline" => {
            register(c, "foo", foo).set_factory(list([
                Definition::new(Some("Fixture\\FooFactory"), PhpArray::new()).into(),
                Value::from("make"),
            ]));
        }
        "factory_function" => {
            let d = register(c, "foo", foo);
            d.set_factory("Fixture\\make_foo");
            d.set_arguments(list([Value::from("f")]));
        }
        "factory_named" => {
            register(c, "named", "Fixture\\Named").set_factory(list([
                Value::from("Fixture\\FooFactory"),
                Value::from("nope"),
            ]));
        }
        "factory_invalid" => {
            register(c, "foo", foo).set_factory(list([reference("missing"), Value::from("make")]));
        }
        "method_call_fails" => {
            let d = register(c, "foo", foo);
            d.add_method_call("setBar", list([Value::from(1)]), false)
                .unwrap();
            d.add_method_call("fail", PhpArray::new(), false).unwrap();
        }
        "method_call_undefined" => {
            register(c, "foo", foo)
                .add_method_call("nope", PhpArray::new(), false)
                .unwrap();
        }
        "wither_fails" => {
            let d = register(c, "foo", foo);
            d.add_method_call("withBar", list([Value::from(1)]), true)
                .unwrap();
            d.add_method_call("fail", PhpArray::new(), false).unwrap();
        }
        "conditional_call" => {
            register(c, "bar", "stdClass");
            let d = register(c, "foo", foo);
            for (id, behavior) in [
                ("missing", InvalidBehavior::Ignore),
                ("bar", InvalidBehavior::IgnoreUninitialized),
                ("missing", InvalidBehavior::Null),
            ] {
                d.add_method_call(
                    "setBar",
                    list([Reference::with_behavior(id, behavior).into()]),
                    false,
                )
                .unwrap();
            }
        }
        "inline_shared" => {
            let inline: Value = Definition::new(Some(foo), PhpArray::new()).into();
            register(c, "foo", foo).set_arguments(list([
                inline.clone(),
                inline,
                Definition::new(Some(foo), PhpArray::new()).into(),
            ]));
        }
        "setter_cycle" => {
            register(c, "a", foo)
                .add_method_call("setBar", list([reference("b")]), false)
                .unwrap();
            register(c, "b", foo)
                .add_method_call("setBar", list([reference("a")]), false)
                .unwrap();
        }
        "constructor_cycle" => {
            register(c, "a", foo).set_arguments(list([reference("b")]));
            register(c, "b", foo).set_arguments(list([reference("a")]));
        }
        "self_reference" => {
            register(c, "a", foo).set_arguments(list([reference("a")]));
        }
        "deprecated_class" => {
            register(c, "old", "Fixture\\Old");
            register(c, "old_deprecated", "Fixture\\Old")
                .set_deprecated("acme", "1.0", "The \"%service_id%\" service is deprecated.")
                .unwrap();
            register(c, "from_old", foo)
                .set_factory(list([Value::from("Fixture\\Old"), Value::from("create")]));
        }
        "synthetic" => {
            c.register("s", None).unwrap().set_synthetic(true);
        }
        "alias" => {
            register(c, "foo", foo);
            c.set_alias("alias", "foo").unwrap();
        }
        "argument_array" => {
            register(c, "bar", "stdClass");
            let mut argument = PhpArray::new();
            argument.insert(Key::from("k"), reference("bar"));
            argument.insert(Key::from("l"), Value::Array(list([reference("bar")])));
            register(c, "foo", foo).set_arguments(list([Value::Array(argument)]));
        }
        other => panic!("unknown scenario {other}"),
    }
}

fn key_json(key: &Key) -> Json {
    match key {
        Key::Int(i) => json!(i),
        Key::Str(s) => json!(s.to_string_lossy()),
    }
}

/// The recorder's `describe($value, $depth)`.
fn describe(value: &Value, depth: usize) -> Json {
    match value {
        Value::Object(object) => {
            let class = object.class();
            if depth > 0 {
                return match object.properties().get(&Key::from("n")) {
                    Some(n) => json!(format!("{}#{}", short(class), text(n))),
                    None => json!(short(class)),
                };
            }
            let props: Vec<Json> = object
                .properties()
                .iter()
                .map(|(k, v)| json!([String::from_utf8_lossy(&k.bytes()), describe(v, depth + 1)]))
                .collect();
            json!({"class": class, "props": props})
        }
        Value::Array(array) => {
            let out: Vec<Json> = array
                .iter()
                .map(|(k, v)| json!([key_json(k), describe(v, depth + 1)]))
                .collect();
            json!({"array": out})
        }
        Value::Null | Value::Resource(_) => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!(s.to_string_lossy()),
    }
}

fn run(name: &str) -> Json {
    let log: Shared = Arc::default();
    let ((gets, initialized), deprecations) = symfony_deprecation_contracts::collect(|| {
        let mut container = ContainerBuilder::new();
        container.set_class_registry(fixtures(&log));
        build(name, &mut container);
        let ids: Vec<String> = data()
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .unwrap()["gets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|g| g["id"].as_str().unwrap().to_owned())
            .collect();
        let gets: Vec<Json> = ids
            .iter()
            .map(|id| match container.get(id, InvalidBehavior::Exception) {
                Ok(value) => json!({"id": id, "value": describe(&value.unwrap_or_default(), 0)}),
                Err(e) => json!({"id": id, "error": format!("{}: {}", e.class(), e.message())}),
            })
            .collect();
        let initialized: Vec<String> = container
            .get_definitions()
            .keys()
            .filter(|id| *id != "service_container" && container.initialized(id))
            .map(ToString::to_string)
            .collect();
        (gets, initialized)
    });
    let deprecations: Vec<String> = deprecations
        .iter()
        .map(|d| String::from_utf8_lossy(&d.message).into_owned())
        .collect();
    let events = log
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .events
        .clone();
    json!({"name": name, "gets": gets, "log": events, "deprecations": deprecations, "initialized": initialized})
}

#[test]
fn replay_create_service() {
    let mut failures = Vec::new();
    for scenario in data().as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let got = run(name);
        if &got != scenario {
            failures.push(format!("{name}:\n  expected {scenario}\n  got      {got}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
