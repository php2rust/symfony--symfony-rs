//! PhpFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/PhpFileLoaderTest.php

use php2rs_rustfony_translation::{Class, LoaderInterface, PhpFileLoader};

use crate::common::{assert_file_resource, fixture, load_error, messages};

#[test]
fn testLoad() {
    let resource = fixture("resources.php");
    let catalogue = PhpFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&PhpFileLoader, &fixture("non-existing.php"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadThrowsAnExceptionIfFileNotLocal() {
    let e = load_error(&PhpFileLoader, b"http://example.com/resources.php");
    assert_eq!(*e.class(), Class::InvalidResource);
}
