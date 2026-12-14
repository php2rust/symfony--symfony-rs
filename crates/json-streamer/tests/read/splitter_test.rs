//! Port of symfony/json-streamer Tests/Read/SplitterTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/SplitterTest.php

use php_value::Value;
use rstest::rstest;
use symfony_json_streamer::Result;
use symfony_json_streamer::read::splitter::{self, Boundaries};
use symfony_json_streamer::stream::Stream;

const INVALID_STREAM: &str = "Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException";

/// `iterator_to_array()` of a splitter's boundaries: the keys (a list's
/// are 0, 1, ...) and `[offset, length]`.
type Split = Vec<(Value, [usize; 2])>;

fn stream(content: &str) -> Stream {
    let stream = Stream::temp();
    stream.write(content.as_bytes());
    stream.rewind();
    stream
}

fn list(boundaries: Option<splitter::ListBoundaries>) -> Result<Option<Split>> {
    boundaries
        .map(|b| {
            b.enumerate()
                .map(|(i, item)| item.map(|b| (Value::from(i64::try_from(i).unwrap()), b.into())))
                .collect()
        })
        .transpose()
}

fn dict(boundaries: Option<splitter::DictBoundaries>) -> Result<Option<Split>> {
    boundaries
        .map(|b| b.map(|item| item.map(|(k, o, l)| (k, [o, l]))).collect())
        .transpose()
}

fn list_items(expected: &[[usize; 2]]) -> Split {
    expected
        .iter()
        .enumerate()
        .map(|(i, b)| (Value::from(i64::try_from(i).unwrap()), *b))
        .collect()
}

fn dict_items(expected: &[(&str, [usize; 2])]) -> Split {
    expected
        .iter()
        .map(|(k, b)| (Value::from(*k), *b))
        .collect()
}

fn assert_list_boundaries(expected: Option<&[[usize; 2]]>, content: &str) {
    let expected = expected.map(list_items);
    let split = list(splitter::split_list(&stream(content), 0, None).unwrap()).unwrap();
    assert_eq!(expected, split);
}

fn assert_dict_boundaries(expected: Option<&[(&str, [usize; 2])]>, content: &str) {
    let expected = expected.map(dict_items);
    let split = dict(splitter::split_dict(&stream(content), 0, None).unwrap()).unwrap();
    assert_eq!(expected, split);
}

#[test]
fn testSplitNull() {
    assert_list_boundaries(None, "null");
    assert_dict_boundaries(None, "null");
}

#[test]
fn testSplitList() {
    assert_list_boundaries(Some(&[]), "[]");
    assert_list_boundaries(Some(&[[1, 3]]), "[100]");
    assert_list_boundaries(Some(&[[1, 3], [5, 3]]), "[100,200]");
    assert_list_boundaries(Some(&[[1, 1], [3, 5]]), "[1,[2,3]]");
    assert_list_boundaries(Some(&[[1, 1], [3, 7]]), "[1,{\"2\":3}]");
}

#[test]
fn testSplitDict() {
    assert_dict_boundaries(Some(&[]), "{}");
    assert_dict_boundaries(Some(&[("k", [5, 2])]), "{\"k\":10}");
    assert_dict_boundaries(Some(&[("k", [5, 4])]), "{\"k\":[10]}");
}

#[test]
fn testSplitCollection() {
    let cases: [(&str, Option<Split>); 6] = [
        ("null", None),
        ("{}", Some(Vec::new())),
        ("[]", Some(Vec::new())),
        ("{\"k\":[10]}", Some(dict_items(&[("k", [5, 4])]))),
        ("[100,200]", Some(list_items(&[[1, 3], [5, 3]]))),
        ("[1,[2,3]]", Some(list_items(&[[1, 1], [3, 5]]))),
    ];
    for (content, expected) in cases {
        let boundaries = splitter::split_collection(&stream(content), 0, None).unwrap();
        let split = match boundaries {
            None => None,
            Some(Boundaries::List(b)) => list(Some(b)).unwrap(),
            Some(Boundaries::Dict(b)) => dict(Some(b)).unwrap(),
        };
        assert_eq!(expected, split, "{content}");
    }
}

#[rstest]
#[case::unterminated("Unterminated JSON.", "{\"foo\":1")]
#[case::dict_start("Unexpected \"{\" token.", "{{}")]
#[case::dict_end("Unexpected \"}\" token.", "}")]
#[case::dict_end_twice("Unexpected \"}\" token.", "{}}")]
#[case::comma("Unexpected \",\" token.", ",")]
#[case::comma_after_key("Unexpected \",\" token.", "{\"foo\",}")]
#[case::column("Unexpected \":\" token.", ":")]
#[case::column_without_key("Unexpected \":\" token.", "{:")]
#[case::value_without_column("Unexpected \"0\" token.", "{\"foo\" 0}")]
#[case::scalar("Expected scalar value, but got \"_\".", "{\"foo\":_")]
#[case::key("Expected dict key, but got \"100\".", "{100")]
#[case::key_twice("Got \"foo\" dict key twice.", "{\"foo\":1,\"foo\"")]
#[case::end("Expected end, but got \"\"x\"\".", "{\"a\": true} \"x\"")]
fn testSplitDictInvalidThrowException(#[case] expected_message: &str, #[case] content: &str) {
    let error = splitter::split_dict(&stream(content), 0, None)
        .and_then(dict)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains(expected_message), "{error}");
}

#[rstest]
#[case::unterminated("Unterminated JSON.", "[100")]
#[case::list_start("Unexpected \"[\" token.", "[][")]
#[case::list_end("Unexpected \"]\" token.", "]")]
#[case::list_end_twice("Unexpected \"]\" token.", "[]]")]
#[case::comma("Unexpected \",\" token.", ",")]
#[case::comma_twice("Unexpected \",\" token.", "[100,,]")]
#[case::column("Unexpected \":\" token.", ":")]
#[case::column_in_list("Unexpected \":\" token.", "[100:")]
#[case::value_without_comma("Unexpected \"0\" token.", "[1 0]")]
#[case::scalar("Expected scalar value, but got \"_\".", "[_")]
#[case::end("Expected end, but got \"100\".", "{\"a\": true} 100")]
fn testSplitListInvalidThrowException(#[case] expected_message: &str, #[case] content: &str) {
    let error = splitter::split_list(&stream(content), 0, None)
        .and_then(list)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains(expected_message), "{error}");
}
