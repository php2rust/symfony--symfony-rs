//! Port of symfony/json-streamer Tests/Read/SplitterTest.php.
//!
//! Upstream: symfony/json-streamer Tests/Read/SplitterTest.php

use php2rs_compatibility_tools::value::json::{decode_assoc, encode};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_json_streamer::Result;
use php2rs_rustfony_json_streamer::read::decoder;
use php2rs_rustfony_json_streamer::read::splitter::{self, Boundaries, Entry, Nested};
use php2rs_rustfony_json_streamer::stream::{Stream, Whence};
use rstest::rstest;

const INVALID_STREAM: &str = "Symfony\\Component\\JsonStreamer\\Exception\\InvalidStreamException";
const UNEXPECTED_VALUE: &str =
    "Symfony\\Component\\JsonStreamer\\Exception\\UnexpectedValueException";

/// `iterator_to_array()` of a splitter's boundaries: the keys (a list's
/// are 0, 1, ...) and `[offset, length]`.
type Split = Vec<(Value, [usize; 2])>;

/// `Splitter::splitList()`, `splitDict()` or `splitCollection()`.
type SplitMethod = fn(&Stream, usize, Option<usize>, Option<&Nested>) -> Result<Option<Boundaries>>;

fn stream(content: &str) -> Stream {
    let stream = Stream::temp();
    stream.write(content.as_bytes());
    stream.rewind();
    stream
}

/// The reading end of `stream_socket_pair()`, `content` written to the
/// other end, which is closed.
fn socket(content: &str) -> Stream {
    Stream::forward(std::io::Cursor::new(content.as_bytes().to_vec()))
}

fn items(boundaries: Option<Boundaries>) -> Result<Option<Split>> {
    boundaries
        .map(|boundaries| {
            boundaries
                .map(|item| item.map(|(key, item)| (key, [item.offset, item.length])))
                .collect()
        })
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
    let split = items(splitter::split_list(&stream(content), 0, None, None).unwrap()).unwrap();
    assert_eq!(expected, split);
}

fn assert_dict_boundaries(expected: Option<&[(&str, [usize; 2])]>, content: &str) {
    let expected = expected.map(dict_items);
    let split = items(splitter::split_dict(&stream(content), 0, None, None).unwrap()).unwrap();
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
    assert_dict_boundaries(Some(&[]), "[]");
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
        assert_eq!(expected, items(boundaries).unwrap(), "{content}");
    }
}

/// `json_encode($value)`.
fn json(value: impl Into<Value>) -> String {
    encode(&value.into(), 0, 512).unwrap().json.unwrap()
}

/// `json_decode($json, true)`.
fn decoded(json: &[u8]) -> Value {
    decode_assoc(json, 512, false).unwrap()
}

#[rstest]
#[case::list("[1, -2.5e3, true, false, null, \"x\"]".to_owned())]
#[case::dict("{\"a\": 1, \"b\": [1, {\"c\": \"d\"}], \"e\": {\"f\": []}}".to_owned())]
#[case::whitespaces(" \n\t[ \r\n 1 \n,\t{ \"a\" : [ ] } , \"b\" \n] \n".to_owned())]
#[case::escaped_strings(json(php_array!["a\"b", "c\\", "\\\"", "{[,:]}", "\u{1F600}", "\n"]))]
#[case::escaped_keys(json(php_array!["a\"b" => 1, "c\\d" => 2, "{[,:]}" => 3, "é\n" => 4]))]
#[case::nested("[[[[[{\"a\":[1,2,{\"b\":\"}]\"}]}]]]],{\"c\":\"\\\"\"}]".to_owned())]
#[case::long_values(json(php_array![long(), php_array!["a" => long()], long()]))]
#[case::long_keys(json(php_array![long() => 1, format!("{}2", long()) => php_array![long()]]))]
#[case::escape_at_chunk_edge(json(php_array![format!("{}\\\"", "a".repeat(65_531)), "b"]))]
#[case::nested_escape_at_chunk_edge(json(php_array![php_array![format!("{}\\\"", "a".repeat(65_530)), "}"], "b"]))]
#[case::nested_string_across_chunks(json(php_array![php_array![format!("{}}}],\"[{{", "a".repeat(65_530)), php_array!["c" => "d"]], "b"]))]
#[case::nested_escapes(json(php_array![php_array!["a" => "\\\"}".repeat(30_000)], php_array!["\"]".repeat(30_000)]]))]
#[case::nested_string_ending_at_chunk_edge(json(php_array![php_array!["a".repeat(65_532), "b"], "c"]))]
#[case::nested_string_starting_at_chunk_edge(json(php_array![php_array!["a".repeat(65_530), "b"], "c"]))]
fn testSplitMatchesJsonDecode(#[case] json: String) {
    let expected = decoded(json.as_bytes());
    let prefix = "  \"prefix\", ";
    let resource = stream(&format!("{prefix}{json} , \"suffix\""));

    let method: SplitMethod = if json.trim_start().starts_with('[') {
        splitter::split_list
    } else {
        splitter::split_dict
    };
    for method in [method, splitter::split_collection] {
        let boundaries = method(&resource, prefix.len(), Some(json.len()), None)
            .unwrap()
            .unwrap();
        let mut actual = PhpArray::new();
        for item in boundaries {
            let (key, item) = item.unwrap();
            let content = resource
                .get_contents(Some(item.length), Some(item.offset))
                .unwrap();
            let key = match key {
                Value::Int(index) => Key::Int(index),
                key => Key::from(key.to_php_string().unwrap()),
            };
            actual.insert(key, decoded(&content));
        }
        assert_eq!(expected, Value::Array(actual));
    }
}

/// `str_repeat('a"b\\c{}[],: ', 10_000)`.
fn long() -> String {
    "a\"b\\c{}[],: ".repeat(10_000)
}

#[rstest]
#[case::list(splitter::split_list)]
#[case::collection(splitter::split_collection)]
fn testSplitWhenStreamIsConsumedBetweenChunks(#[case] method: SplitMethod) {
    let json = format!("[{}1]", "1, ".repeat(40_000));
    let resource = stream(&json);

    let mut count = 0;
    for boundary in method(&resource, 0, Some(json.len()), None)
        .unwrap()
        .unwrap()
    {
        boundary.unwrap();
        resource.seek(0, Whence::End);
        resource.read(1);
        count += 1;
    }

    assert_eq!(40_001, count);
}

#[rstest]
#[case::list(splitter::split_list)]
#[case::collection(splitter::split_collection)]
fn testSplitDoesNotReadCollectionBeforeIteration(#[case] method: SplitMethod) {
    let resource = stream("[1,2]");
    let boundaries = method(&resource, 0, None, None).unwrap();

    resource.rewind();
    resource.write(b"[10,2]");

    assert_eq!(
        Some(list_items(&[[1, 2], [4, 1]])),
        items(boundaries).unwrap()
    );
}

#[rstest]
#[case::list(splitter::split_list)]
#[case::collection(splitter::split_collection)]
fn testSplitThrowOnRootChangedBeforeIteration(#[case] method: SplitMethod) {
    let resource = stream("[1,2]");
    let boundaries = method(&resource, 0, None, None).unwrap();

    resource.rewind();
    resource.write(b"{\"a\":1}");

    let error = items(boundaries).unwrap_err();
    assert!(error.is_a(UNEXPECTED_VALUE), "{error}");
    assert!(error.message().contains("JSON is not valid."), "{error}");
}

#[test]
fn testSplitNonSeekableStream() {
    let resource = socket("[1, {\"a\":2}]");
    assert_eq!(
        Some(list_items(&[[1, 1], [4, 7]])),
        items(splitter::split_list(&resource, 0, None, None).unwrap()).unwrap()
    );
}

#[rstest]
#[case::null("null", None)]
#[case::empty_list("[]", Some(Vec::new()))]
#[case::empty_dict("{}", Some(Vec::new()))]
#[case::list("[1, {\"a\":2}]", Some(list_items(&[[1, 1], [4, 7]])))]
#[case::dict("{\"k\":[10]}", Some(dict_items(&[("k", [5, 4])])))]
#[case::whitespace(" \n[true,false]", Some(list_items(&[[3, 4], [8, 5]])))]
fn testSplitCollectionFromNonSeekableStream(#[case] json: &str, #[case] expected: Option<Split>) {
    let boundaries = splitter::split_collection(&socket(json), 0, None, None).unwrap();
    assert_eq!(expected, items(boundaries).unwrap());
}

#[rstest]
#[case::boolean("true")]
#[case::number("1")]
#[case::string("\"x\"")]
#[case::null_followed_by_scalar("null true")]
#[case::null_followed_by_collection("null {}")]
#[case::null_prefix("nullx")]
fn testSplitCollectionRejectsInvalidNonSeekableRootBeforeIteration(#[case] json: &str) {
    let Err(error) = splitter::split_collection(&socket(json), 0, None, None) else {
        panic!("an error is expected");
    };
    assert!(error.is_a(INVALID_STREAM), "{error}");
}

#[test]
fn testRejectsLengthBeyondEndOfStream() {
    let error = splitter::split_list(&stream("[1, 2"), 0, Some(100), None)
        .and_then(items)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains("Unterminated JSON."), "{error}");
}

#[rstest]
#[case::list_below_max(format!("{}1{}", "[".repeat(511), "]".repeat(511)), true)]
#[case::list_at_max(format!("{}1{}", "[".repeat(512), "]".repeat(512)), false)]
#[case::dict_at_max(format!("{}1{}", "{\"a\":".repeat(512), "}".repeat(512)), false)]
fn testMaxDepth(#[case] json: String, #[case] valid: bool) {
    let resource = stream(&json);
    let split = if json.starts_with('[') {
        splitter::split_list(&resource, 0, None, None)
    } else {
        splitter::split_dict(&resource, 0, None, None)
    }
    .and_then(items);
    if valid {
        split.unwrap();
        return;
    }
    let error = split.unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(
        error
            .message()
            .contains("Maximum stack depth of 512 exceeded."),
        "{error}"
    );
}

/// Upstream's data sets without nst/json-test-suite, which is not
/// installed.
#[rstest]
#[case::string_unpaired_high_surrogate("[\"\\uD800\"]", false)]
#[case::string_unpaired_low_surrogate("[\"\\uDC00\"]", false)]
#[case::key_unpaired_high_surrogate("{\"\\uD800\":1}", false)]
#[case::key_unpaired_low_surrogate("{\"\\uDC00\":1}", false)]
#[case::json_test_suite_missing("{}", true)]
fn testRfc8259Compliance(#[case] json: &str, #[case] valid: bool) {
    let resource = stream(json);
    let split = if json.starts_with('[') {
        splitter::split_list(&resource, 0, None, None)
    } else {
        splitter::split_dict(&resource, 0, None, None)
    };
    let parsed = split.and_then(items).is_ok_and(|split| {
        split.unwrap().iter().all(|(_, [offset, length])| {
            let content = resource.get_contents(Some(*length), Some(*offset)).unwrap();
            decoder::decode_string(&content).is_ok()
        })
    });
    assert_eq!(valid, parsed, "{json}");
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
#[case::scalar("Unterminated JSON.", "{\"foo\":_")]
#[case::key("Expected dict key, but got \"100\".", "{100")]
#[case::key_twice("Got \"foo\" dict key twice.", "{\"foo\":1,\"foo\"")]
#[case::escaped_duplicate("Got \"\\u0061\" dict key twice.", "{\"a\":1,\"\\u0061\":2}")]
#[case::control_character("Expected dict key, but got", "{\"\x01\":1}")]
#[case::nested_dict_end("Unexpected \"}\" token.", "{\"a\":[},\"b\":1}")]
#[case::end("Expected end, but got \"\"x\"\".", "{\"a\": true} \"x\"")]
fn testSplitDictInvalidThrowException(#[case] expected_message: &str, #[case] content: &str) {
    let error = splitter::split_dict(&stream(content), 0, None, None)
        .and_then(items)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(error.message().contains(expected_message), "{error}");
}

/// The data set of `testSplitDictInvalidThrowException` whose key is not
/// UTF-8.
#[test]
fn split_dict_rejects_a_key_that_is_not_utf8() {
    let error = splitter::split_dict(&Stream::from_bytes(*b"{\"\xff\":1}"), 0, None, None)
        .and_then(items)
        .unwrap_err();
    assert!(error.is_a(INVALID_STREAM), "{error}");
    assert!(
        error.message().contains("Expected dict key, but got"),
        "{error}"
    );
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
#[case::nested_dict_end("Unexpected \"}\" token.", "[[1}]")]
#[case::value_without_comma("Unexpected \"\"b\"\" token.", "[\"a\" \"b\"]")]
#[case::scalar("Unterminated JSON.", "[_")]
#[case::end("Expected end, but got \"100\".", "[true] 100")]
fn testSplitListInvalidThrowException(#[case] expected_message: &str, #[case] content: &str) {
    let error = splitter::split_list(&stream(content), 0, None, None)
        .and_then(items)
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

const fn entry(offset: usize, length: usize) -> Entry {
    Entry { offset, length }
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
    splitter::split_collection(resource, offset, length, nested)
        .unwrap()
        .unwrap()
        .map(|item| {
            let (key, item) = item.unwrap();
            (key, [item.offset, item.length], item.nested)
        })
        .collect()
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
                Some(Nested::new(vec![entry(17, 603)], 1))
            ),
            (Value::from(2), [622, 2], Some(Nested::new(vec![], 0))),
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
#[case::nested_strings_across_chunks(&format!(
    "{}{}{}",
    "{\"a\": [".repeat(20),
    json(PhpArray::list(std::iter::repeat_n(Value::from("\"]}[{\\"), 7000))),
    "]}".repeat(20)
))]
fn testSplitWithNestedCollectionsDescribedGivesTheSameBoundaries(#[case] content: &str) {
    let resource = stream(content);
    assert_eq!(
        split_tree(&resource, content, 0, None, None),
        split_tree(&resource, content, 0, None, Some(&Nested::default()))
    );
}

#[test]
fn testSplitSkipsTheLargestNestedCollectionWhenDescribed() {
    // unbalanced inside the largest nested collection, which is skipped as
    // its structure was validated when it was described
    let resource = stream(&format!("{{\"a\": [1, 2], \"b\": [{}]}}", "}".repeat(600)));
    assert_eq!(
        // the skipped collection is described by the rest of the heavy
        // path, which it shares
        vec![
            (Value::from("a"), [6, 6], Some(Nested::new(vec![], 0))),
            (
                Value::from("b"),
                [19, 602],
                Some(Nested::new(vec![entry(19, 602)], 0))
            ),
        ],
        described(
            &resource,
            0,
            None,
            Some(&Nested::new(vec![entry(19, 602)], 1))
        )
    );
}

#[rstest]
#[case("{}")]
#[case("{\"0\": 1}")]
#[case("{\"0\": 1, \"1\": [2], \"2\": {\"0\": 3}}")]
#[case("{\"1\": 1}")]
#[case("{\"0\": 1, \"2\": 2}")]
#[case("{\"a\": 1}")]
#[case("{\"\\u0030\": 1}")]
#[case("{\"00\": 1}")]
#[case("{\"-0\": 1}")]
#[case("{\"0\": 1, \"0\": 2}")]
#[case("{\"0\": 1, \"1\": 2, \"0\": 3}")]
#[case("{\"1\": 1, \"0\": 2, \"1\": 3}")]
fn testHasListKeysMatchesJsonDecode(#[case] json: &str) {
    let expected = decoded(json.as_bytes()).as_array().unwrap().is_list();
    let has_list_keys =
        splitter::has_list_keys(&stream(json), 0, Some(json.len()), &Nested::default());
    assert_eq!(expected, has_list_keys.unwrap(), "{json}");
}

#[test]
fn testSplitDictTimeDoesNotDependOnKeyCollisions() {
    let split_seconds = |keys: &[String]| {
        let entries: Vec<String> = keys.iter().map(|key| format!("\"{key}\":0")).collect();
        let resource = stream(&format!("{{{}}}", entries.join(",")));
        let start = std::time::Instant::now();
        let split = items(splitter::split_dict(&resource, 0, None, None).unwrap()).unwrap();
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
