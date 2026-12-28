//! `SerializedParsedExpression::getNodes()` on forms that PHP's
//! `serialize()` wrote, replayed from `tests/data/serialized.json`
//! (`oracle/recorders/expression_language_serialized.php`, `scripts/
//! record.sh expression-language-serialized`): the rebuilt nodes print
//! and dump as PHP's do and equal what this port's parser gives; forms
//! that are not nodes give PHP's `TypeError`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_expression_language::SerializedParsedExpression;
use serde_json::Value as Json;

use crate::common::vectors::{b64, language};

fn data() -> Json {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/data/serialized.json"
    ))
    .expect("tests/data/serialized.json");
    serde_json::from_str(&text).expect("JSON")
}

fn rows(name: &str) -> Vec<Json> {
    data()[name].as_array().expect("rows").clone()
}

fn names(json: &Json) -> PhpArray {
    PhpArray::list(
        json.as_array()
            .expect("names")
            .iter()
            .map(|n| Value::from(n.as_str().expect("name"))),
    )
}

#[test]
fn nodes_print_as_php_prints_them() {
    let failures: Vec<String> = rows("cases")
        .iter()
        .filter_map(|row| {
            let expression = row[0].as_str().expect("expression");
            let parsed = SerializedParsedExpression::new(expression, b64(&row[2]));
            let nodes = parsed.nodes().expect("nodes");
            let printed = nodes.to_php_string();
            (printed != row[3].as_str().expect("text"))
                .then(|| format!("{expression}: {printed:?}"))
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn nodes_dump_as_php_dumps_them() {
    let failures: Vec<String> = rows("cases")
        .iter()
        .filter_map(|row| {
            let expression = row[0].as_str().expect("expression");
            let parsed = SerializedParsedExpression::new(expression, b64(&row[2]));
            let dump = parsed.nodes().and_then(|n| n.dump()).expect("dump");
            (dump != row[4].as_str().expect("dump")).then(|| format!("{expression}: {dump:?}"))
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn nodes_equal_the_parsed_nodes() {
    let language = language();
    let failures: Vec<String> = rows("cases")
        .iter()
        .filter_map(|row| {
            let expression = row[0].as_str().expect("expression");
            let parsed = SerializedParsedExpression::new(expression, b64(&row[2]));
            let expected = language
                .parse(expression, &names(&row[1]), 0)
                .expect("parse");
            (parsed.nodes().expect("nodes") != *expected.nodes()).then(|| expression.to_owned())
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn other_forms_give_the_return_type_error() {
    let failures: Vec<String> = rows("invalid")
        .iter()
        .filter_map(|row| {
            let parsed = SerializedParsedExpression::new("1", b64(&row[0]));
            let error = parsed.nodes().expect_err("not a node");
            let actual = format!("{}: {}", error.class().name(), error.message());
            let expected = format!(
                "{}: {}",
                row[1].as_str().expect("class"),
                row[2].as_str().expect("message")
            );
            (actual != expected).then_some(actual)
        })
        .collect();
    assert_eq!(failures, Vec::<String>::new());
}

#[test]
fn displays_the_expression() {
    let parsed = SerializedParsedExpression::new("a + 1", "");
    assert_eq!(parsed.to_string(), "a + 1");
}
