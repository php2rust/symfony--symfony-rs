//! CacheItemTest.php at symfony/cache
//! 385f37a95296a9d4bc0204c9c49ee4765d4fe989. Names, data and assertions
//! are PHPUnit's. The tests set the protected `isTaggable` and `key`
//! through reflection; here a `NullAdapter` makes a taggable item, and
//! `CacheItem::with_key()` an item with a key that is not taggable.
//!
//! Upstream: symfony/cache Tests/CacheItemTest.php

use php2rs_compatibility_tools::value::object::{GenericObject, StringableObject};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::exception::{Exception, Kind};
use php2rs_rustfony_cache::{CacheItem, NullAdapter};
use psr_cache::CacheItemPoolInterface;
use symfony_cache_contracts::ItemInterface;

fn provide_invalid_key() -> Vec<Value> {
    let mut nested = PhpArray::new();
    nested.push(Value::Array(PhpArray::new())).unwrap();
    vec![
        Value::from(""),
        Value::from("{"),
        Value::from("}"),
        Value::from("("),
        Value::from(")"),
        Value::from("/"),
        Value::from("\\"),
        Value::from("@"),
        Value::from(":"),
        Value::Bool(true),
        Value::Null,
        Value::Int(1),
        Value::Float(1.1),
        Value::Array(nested),
        Value::new_object(GenericObject::new("Exception", message("foo"))),
    ]
}

/// The properties of `new \Exception($message)` that matter here.
fn message(text: &str) -> PhpArray {
    let mut properties = PhpArray::new();
    properties.insert("message", Value::from(text));
    properties
}

fn invalid_argument(error: &psr_cache::Throwable, prefix: &str) {
    let e = Exception::of(error.as_ref()).expect("a cache exception");
    assert_eq!(e.kind, Kind::InvalidArgument);
    assert!(e.message.contains(prefix), "{}", e.message);
}

fn taggable() -> CacheItem {
    NullAdapter::new().get_item(b"").unwrap()
}

fn list(values: &[Value]) -> Value {
    let mut array = PhpArray::new();
    for v in values {
        array.push(v.clone()).unwrap();
    }
    Value::Array(array)
}

fn stringable(text: &str) -> Value {
    Value::new_object(StringableObject::new("StringableTag", text))
}

#[test]
fn testValidKey() {
    assert_eq!(
        CacheItem::validate_key(&Value::from("foo"))
            .unwrap()
            .as_bytes(),
        b"foo"
    );
}

#[test]
fn testInvalidKey() {
    for key in provide_invalid_key() {
        let error = CacheItem::validate_key(&key).unwrap_err();
        invalid_argument(&error, "Cache key");
    }
}

#[test]
fn testTag() {
    let mut item = taggable();
    item.tag(&Value::from("foo")).unwrap();
    item.tag(&list(&[Value::from("bar"), Value::from("baz")]))
        .unwrap();
    item.tag(&stringable("qux")).unwrap();
    item.tag(&list(&[stringable("quux"), stringable("quuux")]))
        .unwrap();

    let tags: Vec<(String, String)> = item
        .new_tags()
        .iter()
        .map(|(k, v)| {
            (
                String::from_utf8_lossy(&k.bytes()).into_owned(),
                String::from_utf8_lossy(v.to_php_string().unwrap_or_default().as_bytes())
                    .into_owned(),
            )
        })
        .collect();
    let expected =
        ["foo", "bar", "baz", "qux", "quux", "quuux"].map(|t| (t.to_owned(), t.to_owned()));
    assert_eq!(tags, expected);
}

#[test]
fn testInvalidTag() {
    for tag in provide_invalid_key() {
        let mut item = taggable();
        let error = item.tag(&tag).unwrap_err();
        invalid_argument(&error, "Cache tag");
    }
}

#[test]
fn testNonTaggableItem() {
    let mut item = CacheItem::with_key(b"foo");
    let error = item.tag(&Value::Array(PhpArray::new())).unwrap_err();
    let e = Exception::of(error.as_ref()).unwrap();
    assert_eq!(e.kind, Kind::Logic);
    assert_eq!(
        e.message,
        "Cache item \"foo\" comes from a non tag-aware pool: you cannot tag it."
    );
}
