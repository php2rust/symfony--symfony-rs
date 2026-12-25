//! Port of symfony/json-streamer Tests/Read/SplitterTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/SplitterTest.php

use php_value::Value;
use rstest::rstest;
use symfony_json_streamer::Result;
use symfony_json_streamer::read::splitter::{self, Boundaries, Entry, Nested};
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
    let split = list(splitter::split_list(&stream(content), 0, None, None).unwrap()).unwrap();
    assert_eq!(expected, split);
}

fn assert_dict_boundaries(expected: Option<&[(&str, [usize; 2])]>, content: &str) {
    let expected = expected.map(dict_items);
    let split = dict(splitter::split_dict(&stream(content), 0, None, None).unwrap()).unwrap();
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
        let boundaries = splitter::split_collection(&stream(content), 0, None, None).unwrap();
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
#[case::integer_like_duplicate("Got \"1\" dict key twice.", "{\"1\":1,\"1\":2}")]
#[case::end("Expected end, but got \"\"x\"\".", "{\"a\": true} \"x\"")]
fn testSplitDictInvalidThrowException(#[case] expected_message: &str, #[case] content: &str) {
    let error = splitter::split_dict(&stream(content), 0, None, None)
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
    let error = splitter::split_list(&stream(content), 0, None, None)
        .and_then(list)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains(expected_message), "{error}");
}

#[test]
fn testIsList() {
    let resource = stream(" \n[] {\"k\":[10]}");
    assert!(splitter::is_list(&resource, 0, Some(4)).unwrap());
    assert!(!splitter::is_list(&resource, 5, None).unwrap());
    assert!(splitter::is_list(&resource, 10, Some(4)).unwrap());
}

const fn entry(offset: usize, length: usize, depth: usize) -> Entry {
    Entry {
        offset,
        length,
        depth,
    }
}

/// What one item of a split gives: its key, `[offset, length]` and the
/// description of the collections nested in it.
type Described = (Value, [usize; 2], Option<Nested>);

/// `iterator_to_array(Splitter::splitCollection(..., $nested))`.
fn described(
    resource: &Stream,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Vec<Described> {
    let mut items = Vec::new();
    match splitter::split_collection(resource, offset, length, nested)
        .unwrap()
        .unwrap()
    {
        Boundaries::List(mut boundaries) => {
            while let Some(item) = boundaries.next() {
                let key = Value::from(i64::try_from(items.len()).unwrap());
                items.push((key, item.unwrap().into(), boundaries.nested()));
            }
        }
        Boundaries::Dict(mut boundaries) => {
            while let Some(item) = boundaries.next() {
                let (key, offset, length) = item.unwrap();
                items.push((key, [offset, length], boundaries.nested()));
            }
        }
    }
    items
}

#[test]
fn testSplitDescribesNestedCollectionsWhenTracking() {
    // only nested collections of at least 512 bytes are tracked
    let resource = stream(&format!(
        "[1,{{\"a\":[[]],\"b\":[{}1]}},[]]",
        "1,".repeat(300)
    ));
    assert_eq!(
        vec![
            (Value::from(0), [1, 1], Some(Nested::default())),
            (
                Value::from(1),
                [3, 618],
                Some(Nested::new(vec![entry(17, 603, 1)], 1, 3))
            ),
            (Value::from(2), [622, 2], Some(Nested::new(vec![], 0, 1))),
        ],
        described(&resource, 0, None, Some(&Nested::default()))
    );
}

/// The boundaries of a collection, those of its items' collections
/// included.
#[derive(Debug, PartialEq)]
struct Tree(Vec<(Value, [usize; 2], Self)>);

fn split_tree(
    resource: &Stream,
    content: &str,
    offset: usize,
    length: Option<usize>,
    nested: Option<&Nested>,
) -> Tree {
    if !matches!(content.as_bytes()[offset], b'[' | b'{') {
        return Tree(Vec::new());
    }
    Tree(
        described(resource, offset, length, nested)
            .into_iter()
            .map(|(key, [offset, length], inner)| {
                let inner = nested.map(|_| inner.unwrap());
                let tree = split_tree(resource, content, offset, Some(length), inner.as_ref());
                (key, [offset, length], tree)
            })
            .collect(),
    )
}

#[rstest]
#[case::empty("[]")]
#[case::empty_collections("[[], {}, [[]], {\"a\": {}}]")]
#[case::strings(
    "{\"a\": [1, [2, [3, [4]]]], \"b\": {\"c\": {\"d\": \"]}[\"}}, \"e\": [{\"f\": \"\\\"{\"}]}"
)]
#[case::lists_of_lists(
    "[{\"a\": [[1, 2, 3], [4]], \"b\": {\"c\": [5, 6], \"d\": [[7], [8, 9, 10]]}}, [[[]]], {\"\\\\\": \"[{\"}]"
)]
#[case::deep(&format!("{}1, {{\"b\": [2, 3]}}{}", "{\"a\": [".repeat(30), "]}".repeat(30)))]
#[case::deep_and_large(&format!("{}{}{{}}{}", "{\"a\": [".repeat(30), "[1, {\"b\": \"]\"}], ".repeat(100), "]}".repeat(30)))]
#[case::large(&format!("[{}{{}}]", format!("{{\"a\": [{}1]}}, ", "[0], ".repeat(150)).repeat(3)))]
fn testSplitWithNestedCollectionsDescribedGivesTheSameBoundaries(#[case] content: &str) {
    let resource = stream(content);
    assert_eq!(
        split_tree(&resource, content, 0, None, None),
        split_tree(&resource, content, 0, None, Some(&Nested::default()))
    );
}

#[test]
fn testSplitSkipsTheLargestNestedCollectionWhenDescribed() {
    // invalid inside the largest nested collection, which is skipped as it
    // was validated when it was described
    let resource = stream(&format!(
        "{{\"a\": [1, 2], \"b\": [{}_]}}",
        "_,".repeat(300)
    ));
    assert_eq!(
        // the skipped collection is described by the rest of the heavy
        // path, which it shares
        vec![
            (Value::from("a"), [6, 6], Some(Nested::new(vec![], 0, 1))),
            (
                Value::from("b"),
                [19, 603],
                Some(Nested::new(vec![entry(19, 603, 1)], 0, 1))
            ),
        ],
        described(
            &resource,
            0,
            None,
            Some(&Nested::new(vec![entry(19, 603, 1)], 1, 2))
        )
    );
}

#[test]
fn testSplitDictTimeDoesNotDependOnKeyCollisions() {
    let split_seconds = |keys: &[String]| {
        let entries: Vec<String> = keys.iter().map(|key| format!("\"{key}\":0")).collect();
        let resource = stream(&format!("{{{}}}", entries.join(",")));
        let start = std::time::Instant::now();
        let split = dict(splitter::split_dict(&resource, 0, None, None).unwrap()).unwrap();
        let seconds = start.elapsed().as_secs_f64();
        assert_eq!(Some(keys.len()), split.map(|items| items.len()));
        seconds
    };

    // "Ez" and "FY" have the same hash in PHP, and so do all the strings
    // made of as many of them
    let mut keys = vec![String::new()];
    for _ in 0..15 {
        keys = ["Ez", "FY"]
            .iter()
            .flat_map(|end| keys.iter().map(move |key| format!("{key}{end}")))
            .collect();
    }
    let distinct: Vec<String> = (1..=32768).map(|i| format!("{i:030}")).collect();
    let reference = split_seconds(&distinct);
    assert!(split_seconds(&keys) < 5.0 * reference + 0.5);
}
