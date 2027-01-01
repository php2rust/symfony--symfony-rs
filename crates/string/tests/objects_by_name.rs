//! The methods of a `UnicodeString` object called by name on PHP values,
//! checked against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). The file has the calls too: first the text, then each
//! call with its method, its arguments and its result, or the class and the
//! message of what it throws. `%upper` stands for a callback.
//!
//! Upstream: none

#![allow(
    clippy::unwrap_used,
    reason = "test helpers; a panic is a test failure"
)]

use php2rs_compatibility_tools::value::object::Closure;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_string::{StringObject, UnicodeString};
use rstest::rstest;

/// The calls of the recorder's case `name`.
fn recorded(name: &str) -> Vec<Value> {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("data/objects_by_name.json")).unwrap();
    let mut cases = cases.as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    let Outcome::Value(Value::Array(calls)) = outcome(&case["outcome"]).unwrap() else {
        panic!("{name}: not a list of calls")
    };
    calls.values().cloned().collect()
}

/// A string object as its class and its text.
fn shown(value: &Value) -> Value {
    match value {
        Value::Object(object) => php_array![object.class(), object.to_php_string().unwrap()].into(),
        Value::Array(array) => {
            let shown = array.iter().map(|(key, value)| (key.clone(), shown(value)));
            shown.collect::<PhpArray>().into()
        }
        _ => value.clone(),
    }
}

/// `fn (array $m) => strtoupper($m[0])`.
fn upper() -> Value {
    Value::new_object(Closure::new(|arguments| {
        let Some(Value::Array(groups)) = arguments.first() else {
            panic!("no groups")
        };
        let text = groups.get(&Key::from(0)).unwrap().to_php_string().unwrap();
        text.to_string_lossy().to_uppercase().into()
    }))
}

#[rstest]
#[case::case("case")]
#[case::parts("parts")]
#[case::spaces("spaces")]
#[case::questions("questions")]
#[case::other_classes("other_classes")]
#[case::callback("callback")]
#[case::refused("refused")]
fn a_string_object_does_what_php_does(#[case] name: &str) {
    let mut recorded = recorded(name).into_iter();
    let text = recorded.next().unwrap().to_php_string().unwrap();
    let mut string = StringObject::value(UnicodeString::new(&text.to_string_lossy()));
    let recorded: Vec<Value> = recorded.collect();

    let mut answers = Vec::new();
    for call in &recorded {
        let Value::Array(call) = call else {
            panic!("no call")
        };
        let part = |index: i64| call.get(&Key::from(index)).unwrap();
        let method = part(0).to_php_string().unwrap();
        let method = method.to_string_lossy();
        let Value::Array(arguments) = part(1) else {
            panic!("no arguments")
        };
        let arguments = arguments.values().map(|argument| match argument {
            Value::String(text) if text.as_bytes() == b"%upper" => upper(),
            _ => argument.clone(),
        });
        let arguments: Vec<Value> = arguments.collect();
        let object = string.as_object().unwrap().clone();
        let result = match object.call_method(&method, &arguments) {
            Some(Ok(value)) => {
                if value.as_object().is_some() {
                    string = value.clone();
                }
                shown(&value)
            }
            Some(Err(thrown)) => php_array![thrown.class, thrown.message].into(),
            None => {
                let message = format!("Call to undefined method {}::{method}()", object.class());
                php_array!["Error", message].into()
            }
        };
        answers.push(Value::from(php_array![
            part(0).clone(),
            part(1).clone(),
            result
        ]));
    }

    assert_eq!(answers, recorded);
}
