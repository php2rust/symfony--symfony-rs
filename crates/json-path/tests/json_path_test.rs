//! Port of upstream's `JsonPathTest`.
//!
//! Upstream: symfony/json-path Tests/JsonPathTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_path::{JsonCrawler, JsonCrawlerInterface, JsonPath};
use rstest::rstest;

fn list(values: impl IntoIterator<Item = Value>) -> Vec<Value> {
    values.into_iter().collect()
}

#[test]
fn test_build_path() {
    let path = JsonPath::default().key("users").index(0).key("address");

    assert_eq!("$[\"users\"][0][\"address\"]", path.to_string());
    assert_eq!(
        "$[\"users\"][0][\"address\"]..[\"city\"]",
        path.deep_scan().key("city").to_string()
    );
}

#[test]
fn test_build_with_filter() {
    let path = JsonPath::default().key("users").filter("@.age > 18");

    assert_eq!("$[\"users\"][?(@.age > 18)]", path.to_string());
}

#[test]
fn test_all() {
    assert_eq!(
        "$[\"users\"][*]",
        JsonPath::default().key("users").all().to_string()
    );
}

#[test]
fn test_first() {
    assert_eq!(
        "$[\"users\"][0]",
        JsonPath::default().key("users").first().to_string()
    );
}

#[test]
fn test_last() {
    assert_eq!(
        "$[\"users\"][-1]",
        JsonPath::default().key("users").last().to_string()
    );
}

#[rstest]
#[case::open_end(1, None, None, "$[1:]", &[1, 2, 3, 4])]
#[case::open_end_with_step(0, None, Some(2), "$[0::2]", &[0, 2, 4])]
#[case::open_end_with_negative_step(-1, None, Some(-1), "$[-1::-1]", &[4, 3, 2, 1, 0])]
#[case::open_end_with_zero_step(0, None, Some(0), "$[0::0]", &[])]
#[case::bounded(1, Some(3), None, "$[1:3]", &[1, 2])]
#[case::bounded_with_step(0, Some(4), Some(2), "$[0:4:2]", &[0, 2])]
#[case::zero_end(0, Some(0), None, "$[0:0]", &[])]
fn test_slice(
    #[case] start: i64,
    #[case] end: Option<i64>,
    #[case] step: Option<i64>,
    #[case] expected_path: &str,
    #[case] expected_values: &[i64],
) {
    let path = JsonPath::default().slice(start, end, step);

    assert_eq!(expected_path, path.to_string());
    assert_eq!(
        list(expected_values.iter().map(|v| Value::Int(*v))),
        JsonCrawler::new("[0,1,2,3,4]").find(path).unwrap()
    );
}

#[rstest]
#[case::key_0("simple_key", "$[\"simple_key\"]")]
#[case::key_1("key\"with\"quotes", "$[\"key\\\"with\\\"quotes\"]")]
#[case::key_2("path\\backslash", "$[\"path\\\\backslash\"]")]
#[case::key_3("mixed\\\"case", "$[\"mixed\\\\\\\"case\"]")]
#[case::key_4("unicode_🔑", "$[\"unicode_🔑\"]")]
#[case::key_5("\"quotes_only\"", "$[\"\\\"quotes_only\\\"\"]")]
#[case::key_6(
    "\\\\multiple\\\\backslashes",
    "$[\"\\\\\\\\multiple\\\\\\\\backslashes\"]"
)]
#[case::key_7(
    "control\u{0}\u{1f}\u{1e}char",
    "$[\"control\\u0000\\u001f\\u001echar\"]"
)]
#[case::key_8("key\"with\\\"mixed", "$[\"key\\\"with\\\\\\\"mixed\"]")]
#[case::key_9(
    "\\\"complex\\\"case\\\"",
    "$[\"\\\\\\\"complex\\\\\\\"case\\\\\\\"\"]"
)]
#[case::key_10(
    "json_like\":{\"value\":\"test\"}",
    "$[\"json_like\\\":{\\\"value\\\":\\\"test\\\"}\"]"
)]
#[case::key_11(
    "C:\\Program Files\\\"App Name\"",
    "$[\"C:\\\\Program Files\\\\\\\"App Name\\\"\"]"
)]
#[case::key_12("key_with_é_accents", "$[\"key_with_é_accents\"]")]
#[case::key_13("unicode_→_arrows", "$[\"unicode_→_arrows\"]")]
#[case::key_14("chinese_中文_key", "$[\"chinese_中文_key\"]")]
#[case::key_15("", "$[\"\"]")]
#[case::key_16(" ", "$[\" \"]")]
#[case::key_17("   spaces   ", "$[\"   spaces   \"]")]
#[case::key_18("\u{9}\u{a}\u{d}", "$[\"\\t\\n\\r\"]")]
#[case::key_19("control\u{0}char", "$[\"control\\u0000char\"]")]
#[case::key_20("newline\u{a}key", "$[\"newline\\nkey\"]")]
#[case::key_21("tab\u{9}key", "$[\"tab\\tkey\"]")]
#[case::key_22("carriage\u{d}return", "$[\"carriage\\rreturn\"]")]
#[case::key_23("back\u{8}space", "$[\"back\\bspace\"]")]
#[case::key_24("form\u{c}feed", "$[\"form\\ffeed\"]")]
#[case::key_25("vertical\u{b}tab", "$[\"vertical\\u000btab\"]")]
fn test_escaped_key(#[case] key: &str, #[case] expected_path: &str) {
    let path = JsonPath::default().key(key);

    assert_eq!(expected_path, path.to_string());

    let mut document = PhpArray::new();
    document.insert(key, Value::from("value"));
    let json = php2rs_compatibility_tools::value::json::encode(&Value::Array(document), 0, 512)
        .unwrap()
        .json
        .unwrap();
    assert_eq!(
        list([Value::from("value")]),
        JsonCrawler::new(json).find(path).unwrap()
    );
}
