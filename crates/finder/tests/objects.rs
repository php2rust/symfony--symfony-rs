//! `Finder` and its files as values, compared with PHP
//! (`oracle/recorders/finder_objects.php`, tests/data/objects.json).
//!
//! Upstream: none
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of the tests read recorded data that is always there"
)]

use std::fs;
use std::path::PathBuf;
use std::sync::LazyLock;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_finder::object::FinderObject;
use php2rs_rustfony_finder::{Finder, SplFileInfo};
use rstest::rstest;
use serde_json::{Value as Json, json};

fn recorded() -> &'static Json {
    php2rs_compatibility_tools::test_support::vectors!("objects.json")
        .unwrap_or_else(|e| panic!("objects.json: {e}"))
}

/// The folder with the files of the recorder.
static FOLDER: LazyLock<PathBuf> = LazyLock::new(|| {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("finder_objects");
    for (name, contents) in recorded()["files"].as_object().unwrap() {
        let file = folder.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, contents.as_str().unwrap()).unwrap();
    }
    folder
});

fn folder() -> &'static str {
    FOLDER.to_str().unwrap()
}

fn value(json: &Json) -> Value {
    match json {
        Json::Bool(is_on) => Value::Bool(*is_on),
        Json::Number(number) => Value::Int(number.as_i64().unwrap()),
        Json::String(text) => text.as_str().into(),
        Json::Array(list) => PhpArray::list(list.iter().map(value)).into(),
        other => panic!("{other} is not in the vectors"),
    }
}

fn json_of(value: &Value) -> Json {
    match value {
        Value::Bool(is_on) => json!(is_on),
        Value::Int(number) => json!(number),
        value => json!(value.to_php_string().unwrap().to_string_lossy()),
    }
}

fn call(object: &Value, name: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let object = object.as_object().unwrap();
    object
        .call_method(name, arguments)
        .unwrap_or_else(|| panic!("no method {name}()"))
}

/// The files of a finder, as the recorder writes them.
fn files(finder: &Value, expected: &Json) -> Json {
    let rows = finder.as_object().unwrap().traverse().unwrap().unwrap();
    let rows = rows.iter().zip(0..).map(|((key, file), index)| {
        let key = key.to_php_string().unwrap().to_string_lossy().into_owned();
        let methods = expected[index]["file"].as_object();
        let methods = methods.into_iter().flat_map(|row| row.keys());
        let row: serde_json::Map<_, _> = methods
            .map(|name| (name.clone(), json_of(&call(file, name, &[]).unwrap())))
            .collect();
        json!({"key": key.strip_prefix(folder()), "file": row})
    });
    rows.collect()
}

/// Does the calls of a case; gives what the recorder writes.
fn answer(case: &Json) -> Result<Json, Thrown> {
    let mut finder = Value::new_object(FinderObject::from(Finder::new()));
    finder = call(&finder, "in", &[folder().into()])?;
    for step in case["calls"].as_array().unwrap() {
        let arguments: Vec<Value> = step.as_array().unwrap()[1..].iter().map(value).collect();
        // As in PHP, the call changes the finder that the caller has.
        call(&finder, step[0].as_str().unwrap(), &arguments)?;
    }
    Ok(json!({
        "files": files(&finder, &case["files"]),
        "count": finder.as_object().unwrap().php_count().unwrap()?,
        "hasResults": json_of(&call(&finder, "hasResults", &[])?),
    }))
}

#[rstest]
#[case::files("files of the folder")]
#[case::folders("folders")]
#[case::files_then_folders("files, then folders")]
#[case::all_files("all files")]
#[case::natural_order("natural order")]
#[case::two_depths("two depths")]
#[case::names("names")]
#[case::hidden_files("hidden files")]
#[case::without_a_folder("without a folder")]
#[case::contents("contents")]
#[case::other_contents("other contents")]
#[case::path("path")]
#[case::other_path("other path")]
#[case::size("size")]
#[case::other_order("other order")]
#[case::no_files("no files")]
#[case::wrong_depth("wrong depth")]
#[case::missing_folder("missing folder")]
fn a_finder_gives_the_files_of_php(#[case] name: &str) {
    let mut cases = recorded()["cases"].as_array().unwrap().iter();
    let case = cases.find(|case| case["name"] == name).unwrap();
    let expected = case.get("error").map_or_else(
        || json!({"files": case["files"], "count": case["count"], "hasResults": case["hasResults"]}),
        |error| json!({"error": error}),
    );
    let answer = answer(case).unwrap_or_else(
        |thrown| json!({"error": [thrown.class.as_str(), thrown.message.to_string_lossy()]}),
    );
    assert_eq!(expected, answer);
}

#[rstest]
#[case::finder("finder", Box::new(FinderObject::from(Finder::new())))]
#[case::file("file", Box::new(SplFileInfo::new("a.txt", "", "a.txt")))]
fn the_values_have_the_types_of_php(#[case] name: &str, #[case] object: Box<dyn PhpObject>) {
    let types = recorded()[name]["instanceof"].as_array().unwrap().iter();
    let missing: Vec<&str> = types
        .map(|class| class.as_str().unwrap())
        .filter(|class| !object.instance_of(class))
        .collect();
    assert_eq!(Vec::<&str>::new(), missing);
}

#[test]
fn a_finder_without_a_folder_throws() {
    let finder = FinderObject::from(Finder::new());
    let thrown = finder.php_count().unwrap().unwrap_err();
    assert_eq!("LogicException", thrown.class);
}

#[test]
fn each_method_of_the_list_exists() {
    let finder = FinderObject::from(Finder::new());
    let missing: Vec<String> = finder
        .methods()
        .into_iter()
        .filter(|name| finder.call_method(name, &[]).is_none())
        .collect();
    assert_eq!(Vec::<String>::new(), missing);
}
