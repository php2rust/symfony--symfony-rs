//! YamlFileLoaderTest.php at symfony/translation v8.1.15. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/YamlFileLoaderTest.php

use symfony_translation::{Class, LoaderInterface, YamlFileLoader};

use crate::common::{assert_file_resource, fixture, load_error, messages};

#[test]
fn testLoad() {
    let resource = fixture("resources.yml");
    let catalogue = YamlFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonStringMessages() {
    let catalogue = YamlFileLoader::new()
        .load(&fixture("non-string.yml"), b"en", b"domain1")
        .expect("load");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("root.foo2", ""), ("root.bar", "bar")])
    );
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let resource = fixture("empty.yml");
    let catalogue = YamlFileLoader::new()
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&YamlFileLoader::new(), &fixture("non-existing.yml"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadThrowsAnExceptionIfFileNotLocal() {
    let e = load_error(&YamlFileLoader::new(), b"http://example.com/resources.yml");
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testLoadThrowsAnExceptionIfNotAnArray() {
    let e = load_error(&YamlFileLoader::new(), &fixture("non-valid.yml"));
    assert_eq!(*e.class(), Class::InvalidResource);
}
