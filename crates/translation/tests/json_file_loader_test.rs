//! JsonFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/JsonFileLoaderTest.php

use php2rs_rustfony_translation::{Class, JsonFileLoader, LoaderInterface};
use rstest::rstest;

use crate::common::{assert_file_resource, assert_unable_to_load, fixture, load_error, messages};

#[test]
fn testLoad() {
    let resource = fixture("resources.json");
    let catalogue = JsonFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let resource = fixture("empty.json");
    let catalogue = JsonFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&JsonFileLoader, &fixture("non-existing.json"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testParseException() {
    let e = load_error(&JsonFileLoader, &fixture("malformed.json"));
    assert_eq!(*e.class(), Class::InvalidResource);
    assert_eq!(
        e.get_message(),
        b"Error parsing JSON: Syntax error, malformed JSON"
    );
}

#[rstest]
#[case::zero("0")]
#[case::integer("42")]
#[case::boolean_true("true")]
#[case::boolean_false("false")]
#[case::null("null")]
#[case::string("\"foo\"")]
fn testLoadScalarJsonResource(#[case] contents: &str) {
    assert_unable_to_load(&JsonFileLoader, contents);
}
