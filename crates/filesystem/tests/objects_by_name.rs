//! The methods of a `Filesystem` called by name on PHP values, checked
//! against `tests/data/objects_by_name.json`, recorded by
//! `oracle/recorders/objects_by_name.php` (`scripts/record.sh
//! objects-by-name`). The file has the calls too: each with its method, its
//! arguments and its result, or the class, the message and the path of what
//! it throws. `%d` stands for an empty directory.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::object::ArrayObject;
use php2rs_compatibility_tools::value::vectors::{Outcome, outcome};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value, php_array};
use php2rs_rustfony_filesystem::{Filesystem, by_name};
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

/// `value` with `to` in the place of `from` in its texts.
fn place(value: &Value, from: &str, to: &str) -> Value {
    let pairs = |array: &PhpArray| {
        let pairs = array.iter();
        pairs
            .map(|(key, value)| (key.clone(), place(value, from, to)))
            .collect::<PhpArray>()
    };
    match value {
        Value::String(text) => text.to_string_lossy().replace(from, to).into(),
        Value::Array(array) => pairs(array).into(),
        Value::Object(object) => match object.call_method("getArrayCopy", &[]) {
            Some(Ok(Value::Array(array))) => Value::new_object(ArrayObject::new(pairs(&array))),
            _ => value.clone(),
        },
        _ => value.clone(),
    }
}

fn result(answer: Result<Value, Thrown>) -> Value {
    answer.unwrap_or_else(|thrown| {
        let path = thrown.properties.get(&Key::from("path"));
        let path = path.cloned().unwrap_or_default();
        php_array![thrown.class, thrown.message, path].into()
    })
}

#[rstest]
#[case::remove("remove")]
#[case::remove_an_iterator("remove_an_iterator")]
#[case::content("content")]
#[case::copy_and_rename("copy_and_rename")]
#[cfg_attr(unix, case::links("links"))]
#[case::mirror("mirror")]
#[cfg_attr(unix, case::modes_and_times("modes_and_times"))]
#[cfg_attr(unix, case::paths("paths"))]
#[cfg_attr(unix, case::refused("refused"))]
fn a_filesystem_does_what_php_does(#[case] name: &str) {
    let filesystem = Filesystem::new();
    let dir = std::env::temp_dir().join(format!("files-by-name-{}-{name}", std::process::id()));
    let dir = dir.to_str().unwrap();
    filesystem.remove(&[dir.as_bytes()]).unwrap();
    filesystem.mkdir(dir.as_bytes(), 0o777).unwrap();
    let expected = recorded(name);
    let actual: Vec<Value> = expected
        .iter()
        .map(|call| {
            let call = call.as_array().unwrap();
            let part = |position: i64| call.get(&Key::Int(position)).unwrap().clone();
            let method = part(0)
                .to_php_string()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let arguments = place(&part(1), "%d", dir);
            let arguments: Vec<Value> = arguments.as_array().unwrap().values().cloned().collect();
            let answer = by_name::call(filesystem, &method, &arguments).unwrap();
            php_array![part(0), part(1), place(&result(answer), dir, "%d")].into()
        })
        .collect();
    filesystem.remove(&[dir.as_bytes()]).unwrap();
    assert_eq!(actual, expected);
}

#[rstest]
fn a_method_that_the_class_does_not_have() {
    assert!(by_name::call(Filesystem::new(), "delete", &[]).is_none());
}
