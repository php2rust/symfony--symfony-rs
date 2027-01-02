//! MoFileLoaderTest.php at symfony/translation v8.2.3. Names and
//! assertions are PHPUnit's. The `.mo` fixtures are binary, which this
//! repository does not hold: the tests read them from the fetched
//! `upstream/` checkout and skip, with a note, when it is not fetched.
//!
//! Upstream: symfony/translation Tests/Loader/MoFileLoaderTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::dumper::{FileDumper, MoFileDumper};
use php2rs_rustfony_translation::{Class, LoaderInterface, MoFileLoader};

use crate::common::{
    assert_file_resource, catalogue, fixture, load_contents, load_error, messages, upstream_fixture,
};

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

/// The messages after `MoFileDumper` and `MoFileLoader`.
fn round_trip(pairs: &[(&str, &str)]) -> PhpArray {
    let catalogue = catalogue(&[("messages", messages(pairs))]);
    let contents = MoFileDumper::new()
        .format_catalogue(&catalogue, b"messages", &PhpArray::new())
        .expect("formatCatalogue()");
    load_contents(&MoFileLoader, &contents)
}

#[test]
fn testLoadZeroMessages() {
    assert_eq!(
        messages(&[("0", "zero"), ("count", "0"), ("normal", "text")]),
        round_trip(&[
            ("", "header"),
            ("0", "zero"),
            ("count", "0"),
            ("empty", ""),
            ("normal", "text"),
        ])
    );
}

#[test]
fn testLoadBackslashes() {
    let (path, newline) = (("path", r"C:\new\table"), ("newline", "a\nb"));
    assert_eq!(messages(&[newline, path]), round_trip(&[path, newline]));
}

#[test]
fn testLiteralPipesInPluralForms() {
    assert_eq!(
        messages(&[("file || view|files || view", "one || view|many || view")]),
        round_trip(&[("file | view\0files | view", "one | view\0many | view")])
    );
}
