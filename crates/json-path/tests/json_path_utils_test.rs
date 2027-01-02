//! Port of upstream's `JsonPathUtilsTest`.
//!
//! Upstream: symfony/json-path Tests/JsonPathUtilsTest.php

use php2rs_rustfony_json_path::JsonPath;
use php2rs_rustfony_json_path::json_path_utils::{
    Reduced, find_smallest_deserializable_string_and_path, parse_comma_separated_values,
};
use php2rs_rustfony_json_path::tokenizer::{JsonPathToken, JsonPathTokenizer, TokenType};
use rstest::rstest;
use symfony_json_streamer::stream::Stream;

const BOOKS: &str = r#"[
    {"category": "reference", "author": "Nigel Rees", "title": "Sayings", "price": 8.95},
    {"category": "fiction", "author": "Evelyn Waugh", "title": "Sword", "price": 12.99}
]"#;

fn json_resource() -> Stream {
    Stream::from_bytes(format!("{{\"store\": {{\"book\": {BOOKS}}}}}").into_bytes())
}

fn reduce(path: &str, resource: &Stream) -> Reduced {
    let tokens = JsonPathTokenizer::tokenize(&JsonPath::new(path)).unwrap();
    find_smallest_deserializable_string_and_path(&tokens, resource).unwrap()
}

fn json(reduced: &Reduced) -> String {
    String::from_utf8(reduced.json.clone()).unwrap()
}

fn name(value: &str) -> JsonPathToken {
    JsonPathToken::new(TokenType::Name, value)
}

fn bracket(value: &str) -> JsonPathToken {
    JsonPathToken::new(TokenType::Bracket, value)
}

fn full_json(resource: &Stream) -> String {
    resource.rewind();
    String::from_utf8(resource.get_contents(None, None).unwrap()).unwrap()
}

#[test]
fn test_reduce_with_array_access() {
    let reduced = reduce("$.store.book[0].title", &json_resource());

    assert_eq!(
        r#"{"category": "reference", "author": "Nigel Rees", "title": "Sayings", "price": 8.95}"#,
        json(&reduced)
    );
    assert_eq!(vec![name("title")], reduced.tokens);
}

#[test]
fn test_reduce_with_basic_property() {
    let reduced = reduce("$.store.book", &json_resource());

    assert_eq!(format!("{{\"book\": {BOOKS}}}"), json(&reduced));
    assert_eq!(vec![name("book")], reduced.tokens);
}

#[test]
fn test_reduce_until_filter() {
    let reduced = reduce(
        r#"$.store[?(@.book.author == "Nigel Rees")]"#,
        &json_resource(),
    );

    assert_eq!(format!("{{\"book\": {BOOKS}}}"), json(&reduced));
    assert_eq!(
        vec![bracket(r#"?(@.book.author == "Nigel Rees")"#)],
        reduced.tokens
    );
}

#[test]
fn test_does_not_reduce_on_recursive_descent() {
    let resource = json_resource();
    let reduced = reduce("$..book", &resource);

    assert_eq!(full_json(&resource), json(&reduced));
    assert_eq!(
        vec![JsonPathToken::new(TokenType::Recursive, ".."), name("book")],
        reduced.tokens
    );
}

#[test]
fn test_does_not_reduce_on_array_slice() {
    let reduced = reduce("$.store.book[1:2]", &json_resource());

    assert_eq!(BOOKS, json(&reduced), "reduce to \"book\", but not further");
    assert_eq!(vec![bracket("1:2")], reduced.tokens);
}

#[test]
fn test_does_not_reduce_on_unknown_property() {
    let resource = json_resource();
    let reduced = reduce("$.unknown", &resource);

    assert_eq!(full_json(&resource), json(&reduced));
    assert_eq!(vec![name("unknown")], reduced.tokens);
}

#[test]
fn test_does_not_reduce_single_property_of_long_stream() {
    // the property is found in the first chunk the stream is read by, but the document is longer
    let document = format!(r#"{{"a":1,"b":"{}"}}"#, "x".repeat(10000));
    let reduced = reduce("$.a", &Stream::from_bytes(document.clone().into_bytes()));

    assert_eq!(document, json(&reduced));
    assert_eq!(vec![name("a")], reduced.tokens);
}

/// The memory bound upstream checks is not: the reader keeps no more than
/// the member it reads.
#[rstest]
#[case::dict(
    format!(
        "{{{},\"a\":{{\"b\":1}}}}",
        (1..=20000).map(|i| format!("\"{i}\":0")).collect::<Vec<_>>().join(",")
    ),
    "$.a.b"
)]
#[case::list(format!("[{}{{\"b\":1}}]", "0,".repeat(20000)), "$[20000].b")]
fn test_reducing_does_not_keep_the_members_before_the_requested_one(
    #[case] document: String,
    #[case] path: &str,
) {
    let reduced = reduce(path, &Stream::from_bytes(document.into_bytes()));

    assert_eq!(r#"{"b":1}"#, json(&reduced));
    assert_eq!(vec![name("b")], reduced.tokens);
}

#[test]
fn test_does_not_reduce_on_unknown_index() {
    let reduced = reduce("$.store.book[123].title", &json_resource());

    assert_eq!(BOOKS, json(&reduced), "reduce to \"book\", but not further");
    assert_eq!(vec![bracket("123"), name("title")], reduced.tokens);
}

#[test]
fn test_reduces_by_at_most16_tokens() {
    let document = format!("{}[1,2]{}", r#"{"a":"#.repeat(20), "}".repeat(20));
    let reduced = reduce(
        &format!("${}[0]", ".a".repeat(20)),
        &Stream::from_bytes(document.into_bytes()),
    );

    assert_eq!(
        format!("{}[1,2]{}", r#"{"a":"#.repeat(4), "}".repeat(4)),
        json(&reduced)
    );
    let mut expected = vec![name("a"); 4];
    expected.push(bracket("0"));
    assert_eq!(expected, reduced.tokens);
}

#[rstest]
#[case::empty_input("", &[])]
#[case::single_value("a", &["a"])]
#[case::trailing_comma("a,", &["a", ""])]
#[case::empty_part("a, ,b", &["a", "", "b"])]
#[case::comma_in_brackets("@['a','b'],1", &["@['a','b']", "1"])]
#[case::comma_in_parentheses(r#"?match(@.a, "b"),1"#, &[r#"?match(@.a, "b")"#, "1"])]
#[case::comma_and_parenthesis_in_quotes(r#""a,(",'b)'"#, &[r#""a,(""#, "'b)'"])]
#[case::escaped_quote(r#""a\",(",b"#, &[r#""a\",(""#, "b"])]
fn test_parse_comma_separated_values(#[case] expr: &str, #[case] expected: &[&str]) {
    assert_eq!(expected, parse_comma_separated_values(expr).as_slice());
}

#[test]
fn test_does_not_reduce_on_wildcard_when_literal_asterisk_key_exists() {
    let document = r#"{"*":{"b":1},"x":{"b":2}}"#;
    let reduced = reduce("$.*.b", &Stream::from_bytes(document.as_bytes().to_vec()));

    assert_eq!(document, json(&reduced));
    assert_eq!(vec![name("*"), name("b")], reduced.tokens);
}
