//! `RegisterListenersPass` and `AddEventAliasesPass` against the PHP
//! oracle: `tests/data/di_passes.json`, recorded by
//! `scripts/record.sh event-dispatcher-di`
//! (`oracle/recorders/event_dispatcher_di.php`). Each case is built here
//! as the recorder builds it, by name; the `addListener()` calls, the
//! hot-path / no-preload tags and the `event_dispatcher.*` parameters,
//! or the exception, must be PHP's, types included. A `TypeError` is
//! compared without PHP's "called in" suffix.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_event_dispatcher::dependency_injection::{
    AddEventAliasesPass, RegisterListenersPass,
};
use serde_json::{Map, Value as Json, json};
use symfony_dependency_injection::argument::ServiceClosureArgument;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::compiler::CompilerPassInterface;
use symfony_dependency_injection::{ContainerBuilder, Error, Reference};

const EVENT_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Component\\EventDispatcher\\EventSubscriberInterface";

fn s(value: &str) -> Value {
    Value::from(value)
}

fn pairs(entries: Vec<(Key, Value)>) -> Value {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    Value::Array(array)
}

fn k(key: &str) -> Key {
    Key::from(key)
}

fn list(values: Vec<Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

fn subscriber(class: &str, events: Value) -> ClassMetadata {
    ClassMetadata::class(class)
        .with_interfaces(&[EVENT_SUBSCRIBER_INTERFACE])
        .with_method(
            MethodMetadata::public("getSubscribedEvents")
                .with_static(true)
                .with_return_type("array")
                .with_returns(events),
        )
}

fn string_shapes() -> Value {
    pairs(vec![
        (k("plain"), s("onPlain")),
        (k("pair"), list(vec![s("onPair"), Value::Int(5)])),
        (k("single"), list(vec![s("onSingle")])),
        (k("numeric"), list(vec![s("onNumeric"), s("7")])),
        (k("spaced"), list(vec![s("onSpaced"), s(" 12 ")])),
        (k("bool"), list(vec![s("onBool"), Value::Bool(true)])),
        (k("float"), list(vec![s("onFloat"), Value::Float(2.0)])),
        (
            k("fraction"),
            list(vec![s("onFraction"), Value::Float(1.9)]),
        ),
        (k("exponent"), list(vec![s("onExponent"), s("1e2")])),
        (
            k("list"),
            list(vec![
                list(vec![s("onFirst"), Value::Int(3)]),
                list(vec![s("onSecond")]),
                list(vec![s("onThird"), s("-4")]),
            ]),
        ),
        (Key::Int(0), s("onZero")),
        (k("nomethod"), list(vec![list(vec![])])),
        (k("scalar"), Value::Int(12)),
    ])
}

fn registry() -> Arc<ClassRegistry> {
    let mut r = ClassRegistry::new();
    r.add_class(ClassMetadata::interface(EVENT_SUBSCRIBER_INTERFACE));
    r.add_class(subscriber("StringShapes", string_shapes()));
    r.add_class(subscriber(
        "BadPriority",
        pairs(vec![(k("bad"), list(vec![s("onBad"), s("abc")]))]),
    ));
    r.add_class(subscriber(
        "BadListPriority",
        pairs(vec![(
            k("bad"),
            list(vec![list(vec![s("onBad"), list(vec![])])]),
        )]),
    ));
    r.add_class(subscriber(
        "BadStringListener",
        pairs(vec![(k("bad"), list(vec![s("ok"), s("yz")]))]),
    ));
    r.add_class(subscriber(
        "BadStringListenerInList",
        pairs(vec![(k("bad"), list(vec![list(vec![s("ok")]), s("yz")]))]),
    ));
    r.add_class(subscriber(
        "Aliased",
        pairs(vec![
            (k("A\\Event"), s("onA")),
            (k("b"), s("onB")),
            (k("C\\Event"), s("onC")),
        ]),
    ));
    Arc::new(r)
}

fn tag(entries: Vec<(&str, Value)>) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(key, value);
    }
    array
}

/// The container of a case, and its `AddEventAliasesPass`, if any.
#[expect(clippy::too_many_lines, reason = "one arm per recorded case")]
fn build(name: &str) -> (ContainerBuilder, Option<AddEventAliasesPass>) {
    let mut c = ContainerBuilder::new();
    c.set_class_registry(registry());
    let mut aliases_pass = None;
    let subscriber_tag = PhpArray::new;
    match name {
        "listener_methods" => {
            c.register("event_dispatcher", None).unwrap();
            let l = c.register("l", None).unwrap();
            for event in [
                s("kernel.view_2x-foo"),
                s("1abc.D\u{e9}f"),
                s("a__b"),
                s("_x"),
                s("\u{c0}BC"),
                s("foo..bar"),
                s("Foo.BAR"),
                s(""),
                s("0"),
                Value::Int(42),
                s("x-1y"),
            ] {
                l.add_tag("kernel.event_listener", tag(vec![("event", event)]));
            }
        }
        "listener_attributes" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("other", None).unwrap();
            c.set_alias("other_alias", "other").unwrap();
            c.register("l", None)
                .unwrap()
                .add_tag(
                    "kernel.event_listener",
                    tag(vec![
                        ("event", s("e1")),
                        ("method", s("m1")),
                        ("priority", s("3")),
                    ]),
                )
                .add_tag(
                    "kernel.event_listener",
                    tag(vec![("event", s("e2")), ("priority", Value::Null)]),
                )
                .add_tag(
                    "kernel.event_listener",
                    tag(vec![
                        ("event", s("e3")),
                        ("method", Value::Null),
                        ("priority", Value::Float(1.5)),
                    ]),
                )
                .add_tag(
                    "kernel.event_listener",
                    tag(vec![("event", s("e4")), ("dispatcher", s("other_alias"))]),
                )
                .add_tag(
                    "kernel.event_listener",
                    tag(vec![("event", s("e5")), ("dispatcher", Value::Null)]),
                );
        }
        "subscriber_shapes" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("s", Some("StringShapes"))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "subscriber_BadPriority"
        | "subscriber_BadListPriority"
        | "subscriber_BadStringListener"
        | "subscriber_BadStringListenerInList" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("s", Some(&name["subscriber_".len()..]))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "subscriber_dispatchers" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("d1", None).unwrap();
            c.register("d2", None).unwrap();
            c.register("s", Some("StringShapes"))
                .unwrap()
                .add_tag(
                    "kernel.event_subscriber",
                    tag(vec![("dispatcher", s("d2"))]),
                )
                .add_tag(
                    "kernel.event_subscriber",
                    tag(vec![("dispatcher", s("d1"))]),
                )
                .add_tag(
                    "kernel.event_subscriber",
                    tag(vec![("dispatcher", s("d2"))]),
                )
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "subscriber_aliases" => {
            c.register("event_dispatcher", None).unwrap();
            c.set_parameter(
                "event_dispatcher.event_aliases",
                pairs(vec![
                    (k("A\\Event"), s("b")),
                    (k("C\\Event"), Value::Int(7)),
                ]),
            )
            .unwrap();
            c.register("s", Some("Aliased"))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "missing_dispatcher" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("l", None).unwrap().add_tag(
                "kernel.event_listener",
                tag(vec![("event", s("e")), ("dispatcher", s("nope"))]),
            );
        }
        "alias_dispatcher" => {
            c.register("real", None).unwrap();
            c.set_alias("event_dispatcher", "real").unwrap();
            c.register("l", None)
                .unwrap()
                .add_tag("kernel.event_listener", tag(vec![("event", s("e"))]));
        }
        "no_dispatcher" => {
            c.register("l", None)
                .unwrap()
                .add_tag("kernel.event_listener", tag(vec![("event", s("e"))]));
        }
        "subscriber_missing_class" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("s", Some("Missing\\Subscriber"))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "subscriber_no_class" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("s", None)
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "subscriber_is_interface" => {
            c.register("event_dispatcher", None).unwrap();
            c.register("s", Some(EVENT_SUBSCRIBER_INTERFACE))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
        }
        "hot_path_lists" => {
            c.register("event_dispatcher", None).unwrap();
            c.set_parameter(
                "event_dispatcher.hot_path_events",
                pairs(vec![(k("x"), s("a")), (Key::Int(0), s("b"))]),
            )
            .unwrap();
            c.set_parameter("event_dispatcher.no_preload_events", list(vec![s("cold")]))
                .unwrap();
            c.register("hot", None)
                .unwrap()
                .add_tag("kernel.event_listener", tag(vec![("event", s("c"))]));
            c.register("cold", None)
                .unwrap()
                .add_tag("kernel.event_listener", tag(vec![("event", s("cold"))]))
                .add_tag("kernel.event_listener", tag(vec![("event", s("1"))]));
            c.register("mixed", None)
                .unwrap()
                .add_tag("kernel.event_listener", tag(vec![("event", s("cold"))]))
                .add_tag("kernel.event_listener", tag(vec![("event", s("warm"))]));
            c.register("s", Some("StringShapes"))
                .unwrap()
                .add_tag("kernel.event_subscriber", subscriber_tag());
            let Value::Array(event_aliases) =
                pairs(vec![(k("E"), s("e")), (Key::Int(3), s("three"))])
            else {
                unreachable!()
            };
            let Value::Array(hot) = list(vec![s("b"), s("c"), Value::Int(1), s("1")]) else {
                unreachable!()
            };
            let Value::Array(cold) = list(vec![s("cold"), Value::Int(1), s("plain")]) else {
                unreachable!()
            };
            aliases_pass = Some(AddEventAliasesPass::new(event_aliases, hot, cold));
        }
        "aliases_merge" => {
            c.set_parameter(
                "event_dispatcher.event_aliases",
                pairs(vec![
                    (k("A"), s("a")),
                    (Key::Int(0), s("zero")),
                    (k("B"), s("b")),
                ]),
            )
            .unwrap();
            let Value::Array(event_aliases) =
                pairs(vec![(k("B"), s("bee")), (Key::Int(5), s("five"))])
            else {
                unreachable!()
            };
            aliases_pass = Some(AddEventAliasesPass::new(
                event_aliases,
                PhpArray::new(),
                PhpArray::new(),
            ));
        }
        "aliases_not_array" => {
            c.set_parameter("event_dispatcher.hot_path_events", s("x"))
                .unwrap();
            let Value::Array(hot) = list(vec![s("a")]) else {
                unreachable!()
            };
            aliases_pass = Some(AddEventAliasesPass::new(
                PhpArray::new(),
                hot,
                PhpArray::new(),
            ));
        }
        "hot_path_not_array" => {
            c.register("event_dispatcher", None).unwrap();
            c.set_parameter("event_dispatcher.hot_path_events", s("x"))
                .unwrap();
        }
        other => panic!("unknown case {other}"),
    }
    (c, aliases_pass)
}

fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::String(s) => json!(s.to_string_lossy()),
        Value::Array(a) => {
            assert!(a.is_list());
            Json::Array(a.values().map(to_json).collect())
        }
        other => panic!("unexpected {other:?}"),
    }
}

fn key_json(key: &Key) -> Json {
    match key {
        Key::Int(i) => json!(i),
        Key::Str(s) => json!(s.to_string_lossy()),
    }
}

fn run(
    container: &mut ContainerBuilder,
    aliases_pass: Option<AddEventAliasesPass>,
) -> Result<Json, Error> {
    if let Some(mut pass) = aliases_pass {
        pass.process(container)?;
    }
    RegisterListenersPass::new().process(container)?;

    let mut calls = Map::new();
    let mut tags = Map::new();
    for (id, definition) in container.get_definitions().iter() {
        for call in definition.method_calls().values() {
            let call = call.as_array().unwrap();
            if call.get(&Key::Int(0)) != Some(&s("addListener")) {
                continue;
            }
            let arguments = call.get(&Key::Int(1)).and_then(Value::as_array).unwrap();
            let listener = arguments
                .get(&Key::Int(1))
                .and_then(Value::as_array)
                .unwrap();
            let closure =
                ServiceClosureArgument::from_value(listener.get(&Key::Int(0)).unwrap()).unwrap();
            let target = closure.value();
            let reference = Reference::from_value(&target).unwrap();
            let entry = json!([
                to_json(arguments.get(&Key::Int(0)).unwrap()),
                reference.to_string(),
                to_json(listener.get(&Key::Int(1)).unwrap()),
                to_json(arguments.get(&Key::Int(2)).unwrap()),
            ]);
            calls
                .entry(id.to_string())
                .or_insert_with(|| json!([]))
                .as_array_mut()
                .unwrap()
                .push(entry);
        }
        for tag in ["container.hot_path", "container.no_preload"] {
            if definition.has_tag(tag) {
                tags.entry(id.to_string())
                    .or_insert_with(|| json!([]))
                    .as_array_mut()
                    .unwrap()
                    .push(json!(tag));
            }
        }
    }
    let mut parameters = Map::new();
    for p in ["event_aliases", "hot_path_events", "no_preload_events"] {
        let name = format!("event_dispatcher.{p}");
        if container.has_parameter(&name) {
            let Value::Array(value) = container.get_parameter(&name)? else {
                panic!("{name} is not an array");
            };
            let pairs: Vec<Json> = value
                .iter()
                .map(|(k, v)| json!([key_json(k), to_json(v)]))
                .collect();
            parameters.insert(p.to_string(), Json::Array(pairs));
        }
    }
    Ok(json!({"calls": calls, "tags": tags, "parameters": parameters}))
}

#[test]
fn registerListenersPassMatchesPhp() {
    let data = include_str!("data/di_passes.json");
    let cases: Vec<Json> = serde_json::from_str(data).unwrap();
    assert_eq!(19, cases.len());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let (mut container, aliases_pass) = build(name);
        match (run(&mut container, aliases_pass), case.get("error")) {
            (Ok(actual), None) => {
                for part in ["calls", "tags", "parameters"] {
                    assert_eq!(case[part], actual[part], "{name}: {part}");
                }
            }
            (Err(error), Some(expected)) => {
                let expected = expected.as_str().unwrap();
                let expected = expected.split(", called in ").next().unwrap_or(expected);
                let actual = format!("{}: {}", error.kind().class(), error.message());
                assert_eq!(expected, actual, "{name}");
            }
            (Ok(actual), Some(expected)) => panic!("{name}: expected {expected}, got {actual}"),
            (Err(error), None) => panic!("{name}: unexpected {error:?}"),
        }
    }
}
