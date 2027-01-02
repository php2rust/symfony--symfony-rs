//! The mocked `BundleEntryReaderInterface` is [`Series`]: the reads it
//! expects, in order, with what each returns. `testMergeTraversables` is
//! not ported: the readers of this port return arrays, never
//! `Traversable`s.
//!
//! Upstream: symfony/intl Tests/Data/Bundle/Reader/BundleEntryReaderTest.php
#![allow(clippy::expect_used)]

use std::cell::RefCell;
use std::collections::VecDeque;

use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_intl::Error;
use php2rs_rustfony_intl::data::bundle::reader::{BundleEntryReader, BundleReader};
use serde_json::{Value as Json, json};

const RES_DIR: &str = "/res/dir";

fn data() -> Json {
    json!({"Entries": {"Foo": "Bar", "Bar": "Baz"}, "Foo": "Bar", "Version": "2.0"})
}

fn fallback_data() -> Json {
    json!({"Entries": {"Foo": "Foo", "Bam": "Lah"}, "Baz": "Foo", "Version": "1.0"})
}

fn merged_data() -> Json {
    // no recursive merging -> too complicated
    json!({"Entries": {"Foo": "Bar", "Bar": "Baz"}, "Baz": "Foo", "Version": "2.0", "Foo": "Bar"})
}

/// A PHP value from JSON: objects become arrays.
fn php(value: &Json) -> Value {
    decode_assoc(value.to_string().as_bytes(), 512, false).expect("JSON")
}

/// A PHP value as JSON, to compare with `assertSame()`.
fn to_json(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::String(s) => Json::from(s.to_string_lossy().into_owned()),
        Value::Array(a) if a.is_list() && !a.is_empty() => a.values().map(to_json).collect(),
        Value::Array(a) if a.is_empty() => json!([]),
        Value::Array(a) => Json::Object(
            a.iter()
                .map(|(k, v)| (String::from_utf8_lossy(&k.bytes()).into_owned(), to_json(v)))
                .collect(),
        ),
        other => panic!("unexpected value {other:?}"),
    }
}

type Read = ((&'static str, &'static str), Result<Json, Error>);

/// The mocked reader: `createMock()` asserts each read is the next one
/// expected; `createStub()` answers `null` to any other.
#[derive(Clone, Copy)]
struct Series<'a> {
    reads: &'a RefCell<VecDeque<Read>>,
    mock: bool,
}

impl<'a> Series<'a> {
    const fn mock(reads: &'a RefCell<VecDeque<Read>>) -> Self {
        Self { reads, mock: true }
    }

    const fn stub(reads: &'a RefCell<VecDeque<Read>>) -> Self {
        Self { reads, mock: false }
    }

    /// `expects($this->exactly(n))`: every expected read happened.
    fn verify(self) {
        if self.mock {
            assert!(
                self.reads.borrow().is_empty(),
                "reads left: {}",
                self.reads.borrow().len()
            );
        }
    }
}

/// The expected reads.
fn reads(reads: Vec<Read>) -> RefCell<VecDeque<Read>> {
    RefCell::new(reads.into())
}

impl BundleReader for Series<'_> {
    fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error> {
        let next = self.reads.borrow_mut().pop_front();
        let Some(((expected_path, expected_locale), result)) = next else {
            assert!(!self.mock, "unexpected read of {path} {locale}");
            return Ok(Value::Null);
        };
        if (expected_path, expected_locale) != (path, locale) {
            assert!(!self.mock, "expected {expected_locale}, read {locale}");
            return Ok(Value::Null);
        }
        result.map(|json| php(&json))
    }
}

/// `new ResourceBundleNotFoundException()`.
fn not_found() -> Error {
    Error::ResourceBundleNotFound(String::new())
}

fn keys(indices: &[&str]) -> Vec<Key> {
    indices.iter().map(|&i| Key::from(i)).collect()
}

fn reader(series: Series<'_>) -> BundleEntryReader<Series<'_>> {
    BundleEntryReader::new(series)
}

#[track_caller]
fn assert_missing(result: Result<Value, Error>) {
    match result {
        Err(e) if e.is_missing_resource() => {}
        other => panic!("expected a MissingResourceException, got {other:?}"),
    }
}

#[test]
fn testForwardCallToRead() {
    let expected = reads(vec![((RES_DIR, "root"), Ok(data()))]);
    let series = Series::mock(&expected);
    assert_eq!(
        data(),
        to_json(&reader(series).read(RES_DIR, "root").expect("data"))
    );
    series.verify();
}

#[test]
fn testReadEntireDataFileIfNoIndicesGiven() {
    let expected = reads(vec![
        ((RES_DIR, "en"), Ok(data())),
        ((RES_DIR, "root"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let entry = reader(series)
        .read_entry(RES_DIR, "en", &[], true, true)
        .expect("entry");
    assert_eq!(merged_data(), to_json(&entry));
    series.verify();
}

#[test]
fn testReadExistingEntry() {
    let expected = reads(vec![((RES_DIR, "root"), Ok(data()))]);
    let series = Series::mock(&expected);
    let entry = reader(series).read_entry(RES_DIR, "root", &keys(&["Entries", "Foo"]), true, true);
    assert_eq!(json!("Bar"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testReadNonExistingEntry() {
    let expected = reads(vec![((RES_DIR, "root"), Ok(data()))]);
    let series = Series::mock(&expected);
    assert_missing(reader(series).read_entry(
        RES_DIR,
        "root",
        &keys(&["Entries", "NonExisting"]),
        true,
        true,
    ));
    series.verify();
}

#[test]
fn testFallbackIfEntryDoesNotExist() {
    let expected = reads(vec![
        ((RES_DIR, "en_GB"), Ok(data())),
        ((RES_DIR, "en"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let entry = reader(series).read_entry(RES_DIR, "en_GB", &keys(&["Entries", "Bam"]), true, true);
    assert_eq!(json!("Lah"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testDontFallbackIfEntryDoesNotExistAndFallbackDisabled() {
    let expected = reads(vec![((RES_DIR, "en_GB"), Ok(data()))]);
    let series = Series::mock(&expected);
    assert_missing(reader(series).read_entry(
        RES_DIR,
        "en_GB",
        &keys(&["Entries", "Bam"]),
        false,
        true,
    ));
    series.verify();
}

#[test]
fn testFallbackIfLocaleDoesNotExist() {
    let expected = reads(vec![
        ((RES_DIR, "en_GB"), Err(not_found())),
        ((RES_DIR, "en"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let entry = reader(series).read_entry(RES_DIR, "en_GB", &keys(&["Entries", "Bam"]), true, true);
    assert_eq!(json!("Lah"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testDontFallbackIfLocaleDoesNotExistAndFallbackDisabled() {
    let expected = reads(vec![((RES_DIR, "en_GB"), Err(not_found()))]);
    let series = Series::mock(&expected);
    assert_missing(reader(series).read_entry(
        RES_DIR,
        "en_GB",
        &keys(&["Entries", "Bam"]),
        false,
        true,
    ));
    series.verify();
}

/// `provideMergeableValues()`: `[$childData, $parentData, $result]`.
fn mergeable_values() -> Vec<(Json, Json, Json)> {
    vec![
        (json!("foo"), Json::Null, json!("foo")),
        (Json::Null, json!("foo"), json!("foo")),
        (json!(["foo", "bar"]), Json::Null, json!(["foo", "bar"])),
        (json!(["foo", "bar"]), json!([]), json!(["foo", "bar"])),
        (Json::Null, json!(["baz"]), json!(["baz"])),
        (json!([]), json!(["baz"]), json!(["baz"])),
        (json!(["foo", "bar"]), json!(["baz"]), json!(["foo", "bar"])),
        (
            json!({"1": "foo"}),
            json!(["bar", "baz"]),
            json!(["bar", "foo"]),
        ),
    ]
}

/// `null === $childData || \is_array($childData)`.
fn null_or_array(value: &Json) -> bool {
    value.is_null() || value.is_array() || value.is_object()
}

#[test]
fn testMergeDataWithFallbackData() {
    for (child_data, parent_data, result) in mergeable_values() {
        let both = null_or_array(&child_data);
        let expected = reads(if both {
            vec![
                ((RES_DIR, "en"), Ok(child_data)),
                ((RES_DIR, "root"), Ok(parent_data)),
            ]
        } else {
            vec![((RES_DIR, "en"), Ok(child_data))]
        });
        let series = Series::mock(&expected);
        let entry = reader(series)
            .read_entry(RES_DIR, "en", &[], true, true)
            .expect("entry");
        assert_eq!(result, to_json(&entry));
        series.verify();
    }
}

#[test]
fn testDontMergeDataIfFallbackDisabled() {
    for (child_data, _, _) in mergeable_values() {
        let expected = reads(vec![((RES_DIR, "en_GB"), Ok(child_data.clone()))]);
        let series = Series::mock(&expected);
        let entry = reader(series)
            .read_entry(RES_DIR, "en_GB", &[], false, true)
            .expect("entry");
        assert_eq!(child_data, to_json(&entry));
        series.verify();
    }
}

#[test]
fn testMergeExistingEntryWithExistingFallbackEntry() {
    for (child_data, parent_data, result) in mergeable_values() {
        let both = null_or_array(&child_data);
        let expected = reads(if both {
            vec![
                ((RES_DIR, "en"), Ok(json!({"Foo": {"Bar": child_data}}))),
                ((RES_DIR, "root"), Ok(json!({"Foo": {"Bar": parent_data}}))),
            ]
        } else {
            vec![((RES_DIR, "en"), Ok(json!({"Foo": {"Bar": child_data}})))]
        });
        let series = Series::mock(&expected);
        let entry = reader(series)
            .read_entry(RES_DIR, "en", &keys(&["Foo", "Bar"]), true, true)
            .expect("entry");
        assert_eq!(result, to_json(&entry));
        series.verify();
    }
}

#[test]
fn testMergeNonExistingEntryWithExistingFallbackEntry() {
    for (_, parent_data, _) in mergeable_values() {
        let expected = reads(vec![
            ((RES_DIR, "en_GB"), Ok(json!({"Foo": "Baz"}))),
            ((RES_DIR, "en"), Ok(json!({"Foo": {"Bar": parent_data}}))),
        ]);
        let series = Series::stub(&expected);
        let entry = reader(series).read_entry(RES_DIR, "en_GB", &keys(&["Foo", "Bar"]), true, true);
        assert_eq!(parent_data, to_json(&entry.expect("entry")));
    }
}

#[test]
fn testMergeExistingEntryWithNonExistingFallbackEntry() {
    for (child_data, _, _) in mergeable_values() {
        let both = null_or_array(&child_data);
        let expected = reads(if both {
            vec![
                ((RES_DIR, "en_GB"), Ok(json!({"Foo": {"Bar": child_data}}))),
                ((RES_DIR, "en"), Ok(json!({"Foo": "Bar"}))),
            ]
        } else {
            vec![((RES_DIR, "en_GB"), Ok(json!({"Foo": {"Bar": child_data}})))]
        });
        let series = if both {
            Series::stub(&expected)
        } else {
            Series::mock(&expected)
        };
        let entry = reader(series).read_entry(RES_DIR, "en_GB", &keys(&["Foo", "Bar"]), true, true);
        assert_eq!(child_data, to_json(&entry.expect("entry")));
        series.verify();
    }
}

#[test]
fn testFailIfEntryFoundNeitherInParentNorChild() {
    let expected = reads(vec![
        ((RES_DIR, "en_GB"), Ok(json!({"Foo": "Baz"}))),
        ((RES_DIR, "en"), Ok(json!({"Foo": "Bar"}))),
    ]);
    let series = Series::stub(&expected);
    assert_missing(reader(series).read_entry(RES_DIR, "en_GB", &keys(&["Foo", "Bar"]), true, true));
}

#[test]
fn testFollowLocaleAliases() {
    for (child_data, parent_data, result) in mergeable_values() {
        let both = null_or_array(&child_data);
        let expected = reads(if both {
            vec![
                ((RES_DIR, "ro_MD"), Ok(json!({"Foo": {"Bar": child_data}}))),
                // Read fallback locale of aliased locale ("ro_MD" -> "ro")
                ((RES_DIR, "ro"), Ok(json!({"Foo": {"Bar": parent_data}}))),
            ]
        } else {
            vec![((RES_DIR, "ro_MD"), Ok(json!({"Foo": {"Bar": child_data}})))]
        });
        let series = if both {
            Series::stub(&expected)
        } else {
            Series::mock(&expected)
        };
        let mut reader = reader(series);
        let mut aliases = PhpArray::new();
        aliases.insert("mo", Value::String("ro_MD".into()));
        reader.set_locale_aliases(aliases);
        let entry = reader
            .read_entry(RES_DIR, "mo", &keys(&["Foo", "Bar"]), true, true)
            .expect("entry");
        assert_eq!(result, to_json(&entry));
        series.verify();
    }
}

#[test]
fn testFollowLocaleParents() {
    let expected = reads(vec![
        ((RES_DIR, "nb"), Err(not_found())),
        ((RES_DIR, "no"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let mut reader = reader(series);
    let mut parents = PhpArray::new();
    parents.insert("nb", Value::String("no".into()));
    reader.set_locale_parents(&parents);
    let entry = reader.read_entry(RES_DIR, "nb", &keys(&["Entries", "Bam"]), true, true);
    assert_eq!(json!("Lah"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testDontFollowRootLocaleParents() {
    let expected = reads(vec![
        ((RES_DIR, "zh_Hant"), Err(not_found())),
        ((RES_DIR, "zh"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let mut reader = reader(series);
    let mut parents = PhpArray::new();
    parents.insert("zh_Hant", Value::String("root".into()));
    reader.set_locale_parents(&parents);
    let entry = reader.read_entry(RES_DIR, "zh_Hant", &keys(&["Entries", "Bam"]), true, true);
    assert_eq!(json!("Lah"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testDontFallbackToDefaultLocaleIfDisabled() {
    let expected = reads(vec![
        ((RES_DIR, "fr_CA"), Ok(data())),
        ((RES_DIR, "fr"), Ok(data())),
    ]);
    let series = Series::mock(&expected);
    let indices = keys(&["Entries", "Bam"]);
    assert_missing(reader(series).read_entry(RES_DIR, "fr_CA", &indices, true, false));
    series.verify();
}

#[test]
fn testFollowLocaleParentsIfDefaultFallbackDisabled() {
    let expected = reads(vec![
        ((RES_DIR, "hi_Latn"), Ok(data())),
        ((RES_DIR, "en_IN"), Ok(data())),
        ((RES_DIR, "en"), Ok(fallback_data())),
    ]);
    let series = Series::mock(&expected);
    let mut reader = reader(series);
    let mut parents = PhpArray::new();
    parents.insert("hi_Latn", Value::String("en_IN".into()));
    reader.set_locale_parents(&parents);
    let indices = keys(&["Entries", "Bam"]);
    let entry = reader.read_entry(RES_DIR, "hi_Latn", &indices, true, false);
    assert_eq!(json!("Lah"), to_json(&entry.expect("entry")));
    series.verify();
}

#[test]
fn testFollowParentOfHyphenatedLocaleIfDefaultFallbackDisabled() {
    let expected = reads(vec![
        ((RES_DIR, "pt-BR"), Err(not_found())),
        ((RES_DIR, "pt"), Ok(data())),
    ]);
    let mut reader = reader(Series::stub(&expected));
    let entry = reader.read_entry(RES_DIR, "pt-BR", &keys(&["Entries", "Bar"]), true, false);
    assert_eq!(json!("Baz"), to_json(&entry.expect("entry")));
}
