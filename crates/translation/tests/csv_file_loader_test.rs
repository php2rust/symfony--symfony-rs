//! CsvFileLoaderTest.php at symfony/translation v8.2.2. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/CsvFileLoaderTest.php

use php2rs_rustfony_translation::{Class, CsvFileLoader, LoaderInterface};

use crate::common::{assert_file_resource, fixture, load_error, messages};

#[test]
fn testLoad() {
    let resource = fixture("resources.csv");
    let catalogue = CsvFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let resource = fixture("empty.csv");
    let catalogue = CsvFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadEdgeCases() {
    let catalogue = CsvFileLoader::new()
        .load(&fixture("csv-edge-cases.csv"), b"en", b"domain1")
        .expect("load");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[
            ("foo", "bar"),
            ("multi\nline", "value"),
            ("with;delimiter", "ok")
        ])
    );
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&CsvFileLoader::new(), &fixture("not-exists.csv"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadNonLocalResource() {
    let e = load_error(&CsvFileLoader::new(), b"http://example.com/resources.csv");
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testLoadWithUtf8Bom() {
    let catalogue = CsvFileLoader::new()
        .load(&fixture("utf8-bom.csv"), b"fr", b"messages")
        .expect("load");

    assert_eq!(
        messages(&[("hello;world", "Bonjour"), ("next", "Suite")]),
        catalogue.all(Some(b"messages"))
    );
}
