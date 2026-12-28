//! Port of upstream's `JsonPathAssertionsTraitTest`.
//!
//! Upstream: symfony/json-path Tests/Test/JsonPathAssertionsTraitTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_json_path::test::{
    assert_json_path_contains, assert_json_path_count, assert_json_path_equals,
    assert_json_path_not_contains, assert_json_path_not_equals, assert_json_path_not_same,
    assert_json_path_same,
};

const SIMPLE_COLLECTION_CRAWLER_DATA: &str = r#"{"a": [3, 5, 1, 2, 4, 6]}"#;

fn list(values: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(PhpArray::list(values))
}

/// `assertMatchesRegularExpression($pattern, $message)`.
fn assert_matches(pattern: &str, message: &str) {
    let regex = php2rs_compatibility_tools::regex::Pcre::new(pattern.as_bytes()).unwrap();
    assert!(
        regex.is_match(message.as_bytes()).unwrap(),
        "{message:?} does not match {pattern}"
    );
}

fn int(i: i64) -> Value {
    Value::Int(i)
}

#[test]
fn test_assert_json_path_equals_ok() {
    assert_json_path_equals(
        &list([int(1)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_equals_ok_with_type_coercion() {
    assert_json_path_equals(
        &list([Value::from("1")]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_equals_ko() {
    let exception = assert_json_path_equals(
        &list([int(2)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap_err();

    assert_matches(
        r#"/Failed asserting that .+ equals JSON path "\$\.a\[2]" result./s"#,
        exception.message(),
    );
}

#[test]
fn test_assert_json_path_not_equals_ok() {
    assert_json_path_not_equals(
        &list([int(2)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_not_equals_ko() {
    let exception = assert_json_path_not_equals(
        &list([int(1)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap_err();

    assert_matches(
        r#"/Failed asserting that .+ does not equal JSON path "\$\.a\[2]" result./s"#,
        exception.message(),
    );
}

#[test]
fn test_assert_json_path_count_ok() {
    assert_json_path_count(6, "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, "").unwrap();
}

#[test]
fn test_assert_json_path_count_ok_with_filter() {
    assert_json_path_count(
        2,
        "$.book[?(@.price > 25)]",
        r#"{
    "book": [
        { "price":  10 },
        { "price":  20 },
        { "price":  30 },
        { "price":  40 }
    ]
}"#,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_count_ko() {
    let exception =
        assert_json_path_count(5, "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, "").unwrap_err();

    assert_eq!(
        "Failed asserting that 5 matches expected count of JSON path \"$.a[*]\".",
        exception.message()
    );
}

#[test]
fn test_assert_json_path_same_ok() {
    assert_json_path_same(
        &list([int(1)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_same_ko() {
    let exception = assert_json_path_same(
        &list([int(2)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap_err();

    assert_matches(
        r#"/Failed asserting that .+ is identical to JSON path "\$\.a\[2]" result\./s"#,
        exception.message(),
    );
}

#[test]
fn test_assert_json_path_has_no_type_coercion() {
    let exception = assert_json_path_same(
        &list([Value::from("1")]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap_err();

    assert_matches(
        r#"/Failed asserting that .+ is identical to JSON path "\$\.a\[2]" result\./s"#,
        exception.message(),
    );
}

#[test]
fn test_assert_json_path_not_same_ok() {
    assert_json_path_not_same(
        &list([int(2)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_not_same_ko() {
    let exception = assert_json_path_not_same(
        &list([int(1)]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap_err();

    assert_matches(
        r#"/Failed asserting that .+ is not identical to JSON path "\$\.a\[2]" result\./s"#,
        exception.message(),
    );
}

#[test]
fn test_assert_json_path_not_same_has_no_type_coercion() {
    assert_json_path_not_same(
        &list([Value::from("1")]),
        "$.a[2]",
        SIMPLE_COLLECTION_CRAWLER_DATA,
        "",
    )
    .unwrap();
}

#[test]
fn test_assert_json_path_contains_ok() {
    assert_json_path_contains(&int(1), "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, true, "").unwrap();
}

#[test]
fn test_assert_json_path_contains_ko() {
    let exception =
        assert_json_path_contains(&int(0), "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, true, "")
            .unwrap_err();

    assert_eq!(
        "Failed asserting that 0 is found in elements at JSON path \"$.a[*]\".",
        exception.message()
    );
}

#[test]
fn test_assert_json_path_not_contains_ok() {
    assert_json_path_not_contains(&int(0), "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, true, "")
        .unwrap();
}

#[test]
fn test_assert_json_path_not_contains_ko() {
    let exception =
        assert_json_path_not_contains(&int(1), "$.a[*]", SIMPLE_COLLECTION_CRAWLER_DATA, true, "")
            .unwrap_err();

    assert_eq!(
        "Failed asserting that 1 is not found in elements at JSON path \"$.a[*]\".",
        exception.message()
    );
}
