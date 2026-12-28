//! IniFileLoaderTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/IniFileLoaderTest.php

use php2rs_rustfony_translation::{Class, IniFileLoader, LoaderInterface};
use rstest::rstest;

use crate::common::{assert_file_resource, assert_unable_to_load, fixture, load_error, messages};

#[test]
fn testLoad() {
    let resource = fixture("resources.ini");
    let catalogue = IniFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let resource = fixture("empty.ini");
    let catalogue = IniFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&IniFileLoader, &fixture("non-existing.ini"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[rstest]
#[case("[invalid\nfoo=bar")]
#[case("foo=\"unterminated")]
fn testLoadInvalidResource(#[case] contents: &str) {
    assert_unable_to_load(&IniFileLoader, contents);
}
