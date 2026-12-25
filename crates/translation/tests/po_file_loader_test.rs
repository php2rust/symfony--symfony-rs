//! PoFileLoaderTest.php at symfony/translation v8.1.15. Names and
//! assertions are PHPUnit's; the fixtures are upstream's, copied to
//! tests/fixtures.
//!
//! Upstream: symfony/translation Tests/Loader/PoFileLoaderTest.php

use php_value::{Key, Value};
use symfony_translation::{Class, LoaderInterface, MessageCatalogue, PoFileLoader};

use crate::common::{assert_file_resource, fixture, load_contents, load_error, messages};

fn load(name: &str) -> MessageCatalogue {
    PoFileLoader
        .load(&fixture(name), b"en", b"domain1")
        .expect("load")
}

#[test]
fn testLoad() {
    let catalogue = load("resources.po");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("foo", "bar"), ("bar", "foo")])
    );
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &fixture("resources.po"));
}

#[test]
fn testLoadPlurals() {
    let catalogue = load("plurals.po");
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
    assert_file_resource(&catalogue, &fixture("plurals.po"));
}

#[test]
fn testLoadDoesNothingIfEmpty() {
    let catalogue = load("empty.po");
    assert!(catalogue.all(Some(b"domain1")).is_empty());
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &fixture("empty.po"));
}

#[test]
fn testLoadNonExistingResource() {
    let e = load_error(&PoFileLoader, &fixture("non-existing.po"));
    assert_eq!(*e.class(), Class::NotFoundResource);
}

#[test]
fn testLoadEmptyTranslation() {
    let catalogue = load("empty-translation.po");
    assert_eq!(catalogue.all(Some(b"domain1")), messages(&[("foo", "")]));
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
    assert_file_resource(&catalogue, &fixture("empty-translation.po"));
}

#[test]
fn testEscapedId() {
    let messages = load("escaped-id.po").all(Some(b"domain1"));
    assert_eq!(
        messages.get(&Key::from("escaped \"foo\"")),
        Some(&Value::from("escaped \"bar\""))
    );
}

#[test]
fn testEscapedIdPlurals() {
    let messages = load("escaped-id-plurals.po").all(Some(b"domain1"));
    assert_eq!(
        messages.get(&Key::from("escaped \"foo\"|escaped \"foos\"")),
        Some(&Value::from("escaped \"bar\"|escaped \"bars\""))
    );
}

#[test]
fn testSkipFuzzyTranslations() {
    let messages = load("fuzzy-translations.po").all(Some(b"domain1"));
    assert!(messages.get(&Key::from("foo1")).is_some());
    assert!(messages.get(&Key::from("foo2")).is_none());
    assert!(messages.get(&Key::from("foo3")).is_some());
}

#[test]
fn testSkipFuzzyTranslationsWithoutBlankLines() {
    assert_eq!(
        load("fuzzy-translations-no-blank-lines.po").all(Some(b"domain1")),
        messages(&[("foo2", "bar2"), ("foo3", "bar3")])
    );
}

#[test]
fn testContextsAreDiscarded() {
    assert_eq!(
        load("contexts.po").all(Some(b"domain1")),
        messages(&[("foo1", "bar1"), ("foo2", "bar2"), ("foo3", "bar3")])
    );
}

#[test]
fn testMissingPlurals() {
    let catalogue = load("missing-plurals.po");
    assert_eq!(
        catalogue.all(Some(b"domain1")),
        messages(&[("foo|foos", "-|bar|-|bars")])
    );
    assert_eq!(catalogue.get_locale().as_bytes(), b"en");
}

#[test]
fn testLoadPlainAndIndexedMsgstr() {
    assert_eq!(
        messages(&[("foo", "bar|bars"), ("baz", "qux|-|")]),
        load("plain-and-indexed-msgstr.po").all(Some(b"domain1"))
    );
}

#[test]
fn testLoadZeroMessages() {
    let contents = r#"msgid ""
msgstr "header"

msgid "0"
msgstr "zero"

msgid "count"
msgstr "0"

msgid "empty"
msgstr ""

msgid "normal"
msgstr "text""#;
    assert_eq!(
        messages(&[
            ("0", "zero"),
            ("count", "0"),
            ("empty", ""),
            ("normal", "text")
        ]),
        load_contents(&PoFileLoader, contents.as_bytes())
    );
}
