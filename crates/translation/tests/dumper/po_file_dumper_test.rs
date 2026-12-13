//! Port of Symfony\Component\Translation\Tests\Dumper\PoFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/PoFileDumperTest.php

use php_value::{PhpArray, Value, php_array};
use symfony_translation::dumper::PoFileDumper;
use symfony_translation::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

use super::{assert_equals_fixture, catalogue_with, format};

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with(
        "en",
        &[
            ("foo", "bar"),
            ("bar", "foo"),
            ("foo_bar", "foobar"),
            ("bar_foo", "barfoo"),
        ],
    );
    catalogue.set_metadata(
        b"foo_bar",
        Value::Array(php_array![
            "comments" => list(&["Comment 1", "Comment 2"]),
            "flags" => list(&["fuzzy", "another"]),
            "sources" => list(&["src/file_1", "src/file_2:50"]),
        ]),
        b"messages",
    );
    catalogue.set_metadata(
        b"bar_foo",
        Value::Array(php_array![
            "comments" => "Comment",
            "flags" => "fuzzy",
            "sources" => "src/file_1",
        ]),
        b"messages",
    );

    let dumper = PoFileDumper::new();

    assert_equals_fixture(
        "resources.po",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testDumpIntlDomainKeepsPipes() {
    let id = "{{subject}} must not be an instance of {{class|quote}}";
    let domain = format!("messages{INTL_DOMAIN_SUFFIX}");
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.set(id.as_bytes(), id.as_bytes(), domain.as_bytes());

    let dumper = PoFileDumper::new();
    let dump = String::from_utf8(format(&dumper, &catalogue, &domain, &PhpArray::new())).unwrap();

    assert!(dump.contains(&std::format!("msgid \"{id}\"")));
    assert!(!dump.contains("msgid_plural"));
}

#[test]
fn testDumpPlurals() {
    let catalogue = catalogue_with(
        "en",
        &[
            ("foo|foos", "bar|bars"),
            (
                "{0} no foos|one foo|%count% foos",
                "{0} no bars|one bar|%count% bars",
            ),
        ],
    );

    let dumper = PoFileDumper::new();

    assert_equals_fixture(
        "plurals.po",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}
