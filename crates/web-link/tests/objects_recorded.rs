//! `Link` and `GenericLinkProvider`, called by name, as
//! `oracle/recorders/web_link_objects.php` recorded them.
//!
//! Upstream: none

use std::collections::HashMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};
use php2rs_rustfony_web_link::generic_link_provider::GenericLinkProvider;
use php2rs_rustfony_web_link::link::{self, Link};
use rstest::rstest;
use serde_json::{Value as Json, json};

/// An argument of the recorder.
fn build(part: &Json, objects: &HashMap<&str, Value>) -> Value {
    match part {
        Json::Object(part) => {
            if let Some(name) = part.get("ref") {
                return objects[name.as_str().unwrap()].clone();
            }
            let values = part["array"].as_array().unwrap().iter();
            PhpArray::list(values.map(|value| build(value, objects))).into()
        }
        Json::Null => Value::Null,
        Json::Bool(given) => (*given).into(),
        Json::Number(given) => given.as_i64().unwrap().into(),
        Json::String(given) => given.as_str().into(),
        Json::Array(_) => unreachable!("an array is {{\"array\": ...}}"),
    }
}

fn entries(entries: impl Iterator<Item = (Value, Value)>) -> Json {
    let entries = entries.map(|(key, value)| json!([shown(&key), shown(&value)]));
    json!({"entries": entries.collect::<Vec<_>>()})
}

/// A result as the recorder writes it.
fn shown(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(given) => json!(given),
        Value::Int(given) => json!(given),
        Value::String(given) => json!(given.to_string_lossy()),
        Value::Array(given) => {
            let key = |key: &Key| match key {
                Key::Int(key) => (*key).into(),
                Key::Str(_) => Value::from(String::from_utf8_lossy(&key.bytes()).into_owned()),
            };
            entries(given.iter().map(|(name, value)| (key(name), value.clone())))
        }
        Value::Object(object) => {
            let name = match object.downcast_ref::<Link>() {
                Some(link) => json!(link.get_href()),
                None => json!(GenericLinkProvider::of(value).unwrap().get_links().len()),
            };
            json!({object.class(): name})
        }
        Value::Float(_) | Value::Resource(_) => unreachable!("neither is recorded"),
    }
}

fn result(given: &Result<Value, Thrown>) -> Json {
    match given {
        Ok(value) => json!({"gives": shown(value)}),
        Err(thrown) => {
            json!({"throws": [thrown.class, thrown.message.to_string_lossy()]})
        }
    }
}

#[rstest]
fn the_objects_answer_by_name_as_in_php() {
    let recorded: Json = serde_json::from_str(include_str!("data/objects.json")).unwrap();
    let mut objects = HashMap::new();
    let mut differences = Vec::new();
    for step in recorded["steps"].as_array().unwrap() {
        let arguments = step[3].as_array().unwrap().iter();
        let arguments: Vec<Value> = arguments.map(|part| build(part, &objects)).collect();
        let (object, method) = (step[1].as_str().unwrap(), step[2].as_str().unwrap());
        let (given, answer) = match method {
            "new" => {
                let made = Ok(make(object, &arguments));
                let answer = result(&made);
                (made, answer)
            }
            method => {
                let object = objects[object].as_object().unwrap();
                let given = object.call_method(method, &arguments).unwrap();
                let answer = result(&given);
                (given, answer)
            }
        };
        if answer != step[4] {
            differences.push((step, answer));
        }
        if let (Some(name), Ok(given)) = (step[0].as_str(), given) {
            objects.insert(name, given);
        }
    }
    assert_eq!(differences, Vec::new());
}

/// `new $class(...$arguments)`.
fn make(class: &str, arguments: &[Value]) -> Value {
    if class == link::CLASS {
        Link::construct(arguments)
    } else {
        GenericLinkProvider::construct(arguments)
    }
}
