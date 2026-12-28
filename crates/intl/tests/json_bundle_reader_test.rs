//! Upstream: symfony/intl Tests/Data/Bundle/Reader/JsonBundleReaderTest.php
#![allow(clippy::expect_used)]

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_intl::Error;
use php2rs_rustfony_intl::data::bundle::reader::{BundleReader, JsonBundleReader};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/bundle_reader");

fn read(dir: &str, locale: &str) -> Result<Value, Error> {
    JsonBundleReader.read(&format!("{DIR}/{dir}"), locale)
}

/// `RuntimeException` or its subclass `ResourceBundleNotFoundException`.
fn is_runtime(e: &Error) -> bool {
    matches!(e, Error::Runtime(_) | Error::ResourceBundleNotFound(_))
}

#[test]
fn testReadReturnsArray() {
    let Value::Array(data) = read("json", "en").expect("data") else {
        panic!("not an array");
    };
    assert_eq!(
        Some(&Value::String("Bar".into())),
        data.get(&Key::from("Foo"))
    );
    assert!(!data.contains_key(&Key::from("ExistsNot")));
}

#[test]
fn testReadFailsIfNonExistingLocale() {
    let e = read("json", "foo").expect_err("an exception");
    assert!(matches!(e, Error::ResourceBundleNotFound(_)), "{e:?}");
}

#[test]
fn testReadFailsIfNonExistingDirectory() {
    let e = read("foo", "en").expect_err("an exception");
    assert!(is_runtime(&e), "{e:?}");
}

#[test]
fn testReadFailsIfNotAFile() {
    let e = read("NotAFile", "en").expect_err("an exception");
    assert!(is_runtime(&e), "{e:?}");
}

#[test]
fn testReaderDoesNotBreakOutOfGivenPath() {
    let e = read("json", "../invalid_directory/en").expect_err("an exception");
    assert!(matches!(e, Error::ResourceBundleNotFound(_)), "{e:?}");
}

#[test]
fn testReadFailsIfInvalidJson() {
    let e = read("json", "en_Invalid").expect_err("an exception");
    assert!(matches!(e, Error::Runtime(_)), "{e:?}");
}
