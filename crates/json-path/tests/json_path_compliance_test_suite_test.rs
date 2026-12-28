//! Port of upstream's `JsonPathComplianceTestSuiteTest`: the cases of the
//! `JSONPath` compliance test suite (`cts.json`, fetched into
//! `upstream/symfony/json-path/vendor/` by `scripts/fetch-upstream.sh`).
//!
//! Upstream: symfony/json-path Tests/JsonPathComplianceTestSuiteTest.php

use std::path::PathBuf;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_json_path::exception::Class;
use php2rs_rustfony_json_path::{JsonCrawler, JsonCrawlerInterface, Raw};
use symfony_json_streamer::stream::Stream;

const COMPLIANCE_TEST_SUITE_FILE: &str =
    "vendor/jsonpath-standard/jsonpath-compliance-test-suite/cts.json";

#[expect(
    clippy::struct_excessive_bools,
    reason = "the fields of a compliance case"
)]
struct Case {
    name: String,
    selector: String,
    document: String,
    expected_results: Vec<Value>,
    invalid_selector: bool,
    has_document: bool,
}

fn property(object: &Value, name: &str) -> Option<Value> {
    match object {
        Value::Object(object) => object.properties().get(&Key::from(name)).cloned(),
        _ => None,
    }
}

/// `convertToArray($value)`.
fn convert_to_array(value: &Value) -> Value {
    match value {
        Value::Object(object) => Value::Array(
            object
                .properties()
                .iter()
                .map(|(k, v)| (k.clone(), convert_to_array(v)))
                .collect(),
        ),
        Value::Array(array) => Value::Array(
            array
                .iter()
                .map(|(k, v)| (k.clone(), convert_to_array(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The cases, `None` with a note on stderr when the suite is not fetched.
fn cases() -> Option<Vec<Case>> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/symfony/json-path")
        .join(COMPLIANCE_TEST_SUITE_FILE);
    let Ok(json) = std::fs::read(&path) else {
        eprintln!(
            "skipped: {} is not fetched (scripts/fetch-upstream.sh)",
            path.display()
        );
        return None;
    };
    let data = php2rs_compatibility_tools::value::json::decode_object(&json, 512, false).unwrap();
    let Some(Value::Array(tests)) = property(&data, "tests") else {
        panic!("cts.json has tests");
    };

    Some(
        tests
            .values()
            .map(|test| {
                let text = |name: &str| match property(test, name) {
                    Some(Value::String(s)) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
                    _ => String::new(),
                };
                let document = property(test, "document");
                let expected_results = match (property(test, "result"), property(test, "results")) {
                    (Some(result), _) => vec![convert_to_array(&result)],
                    (None, Some(Value::Array(results))) => {
                        results.values().map(convert_to_array).collect()
                    }
                    _ => Vec::new(),
                };
                Case {
                    name: text("name"),
                    selector: text("selector"),
                    has_document: document.is_some(),
                    document: php2rs_compatibility_tools::value::json::encode(
                        &document.unwrap_or(Value::Array(PhpArray::new())),
                        0,
                        512,
                    )
                    .unwrap()
                    .json
                    .unwrap(),
                    expected_results,
                    invalid_selector: matches!(
                        property(test, "invalid_selector"),
                        Some(Value::Bool(true))
                    ),
                }
            })
            .collect(),
    )
}

/// The failures of a case, if any.
fn check(case: &Case, raw: Raw) -> Option<String> {
    let result = JsonCrawler::new(raw).find(case.selector.as_str());

    match result {
        Err(error) if case.invalid_selector => (error.class() != Class::JsonCrawler).then(|| {
            format!(
                "{}: expected a JsonCrawlerException, got {error:?}",
                case.name
            )
        }),
        Err(error) => Some(format!("{}: {error}", case.name)),
        Ok(result) if case.invalid_selector => Some(format!(
            "{}: expected a JsonCrawlerException, got {result:?}",
            case.name
        )),
        Ok(result) => {
            let result = Value::Array(PhpArray::list(result));
            (!case.expected_results.contains(&result)).then(|| {
                format!(
                    "{}: {result:?} is not one of {:?}",
                    case.name, case.expected_results
                )
            })
        }
    }
}

#[test]
fn test_compliance_test_case() {
    let Some(cases) = cases() else { return };
    let failures: Vec<String> = cases
        .iter()
        .filter_map(|case| check(case, Raw::from(case.document.as_str())))
        .collect();

    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn test_compliance_test_case_with_resource() {
    let Some(cases) = cases() else { return };
    let failures: Vec<String> = cases
        .iter()
        // if there's no document, no resource can be created
        .filter(|case| case.has_document)
        .filter_map(|case| {
            check(
                case,
                Raw::from(Stream::from_bytes(case.document.clone().into_bytes())),
            )
        })
        .collect();

    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
