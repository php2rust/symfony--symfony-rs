//! MoFileLoaderTest.php at symfony/translation v8.1.5. Names and
//! assertions are PHPUnit's. The `.mo` fixtures are binary, which this
//! repository does not hold: the tests read them from the fetched
//! `upstream/` checkout and skip, with a note, when it is not fetched.
//!
//! Upstream: symfony/translation Tests/Loader/MoFileLoaderTest.php

use symfony_translation::{Class, LoaderInterface, MoFileLoader};

use crate::common::{assert_file_resource, fixture, load_error, messages, upstream_fixture};

#[test]
fn testLoad() {
    let Some(resource) = upstream_fixture("resources.mo") else {
        return;
    };
    let catalogue = MoFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "bar")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadPlurals() {
    let Some(resource) = upstream_fixture("plurals.mo") else {
        return;
    };
    let catalogue = MoFileLoader
        .load(&resource, b"en", b"domain1")
        .expect("load");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[
            ("foo|foos", "bar|bars"),
            (
                "{0} no foos|one foo|%count% foos",
                "{0} no bars|one bar|%count% bars"
            )
        ])
    );
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&MoFileLoader, &fixture("non-existing.mo"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadInvalidResource() {
    let Some(resource) = upstream_fixture("empty.mo") else {
        return;
    };
    let e = load_error(&MoFileLoader, &resource);
    assert_eq!(*e.class(), Class::InvalidResource);
}

#[test]
fn testLoadEmptyTranslation() {
    let Some(resource) = upstream_fixture("empty-translation.mo") else {
        return;
    };
    let catalogue = MoFileLoader
        .load(&resource, b"en", b"message")
        .expect("load");
    assert!(catalogue.all(Some(b"message")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &resource);
}
