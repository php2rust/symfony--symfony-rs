//! Port of Symfony\Component\Translation\Tests\Dumper\XliffFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/XliffFileDumperTest.php

use php_value::{Key, PhpArray, Value, php_array};
use symfony_translation::dumper::XliffFileDumper;
use symfony_translation::{INTL_DOMAIN_SUFFIX, MessageCatalogue};

use super::{assert_equals_fixture, catalogue_with, format};
use crate::common::messages;

/// An array of arrays (the notes, attributes).
fn arrays(items: Vec<PhpArray>) -> Value {
    Value::Array(PhpArray::list(items.into_iter().map(Value::Array)))
}

fn metadata(name: &str, value: Value) -> Value {
    let mut metadata = PhpArray::new();
    metadata.insert(Key::from(name), value);
    Value::Array(metadata)
}

fn fr_fr() -> PhpArray {
    php_array!["default_locale" => "fr_FR"]
}

fn fr_fr_xliff2() -> PhpArray {
    php_array!["default_locale" => "fr_FR", "xliff_version" => "2.0"]
}

fn clean_catalogue() -> MessageCatalogue {
    let catalogue = catalogue_with(
        "en_US",
        &[
            ("foo", "bar"),
            ("key", ""),
            ("key.with.cdata", "<source> & <target>"),
        ],
    );
    catalogue.set_metadata(
        b"foo",
        metadata(
            "notes",
            arrays(vec![
                php_array!["priority" => 1_i64, "from" => "bar", "content" => "baz"],
            ]),
        ),
        b"messages",
    );
    catalogue.set_metadata(
        b"key",
        metadata(
            "notes",
            arrays(vec![
                php_array!["content" => "baz"],
                php_array!["content" => "qux"],
            ]),
        ),
        b"messages",
    );
    catalogue
}

#[test]
fn testFormatCatalogue() {
    let catalogue = clean_catalogue();

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-clean.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr()),
    );
}

#[test]
fn testFormatCatalogueXliff2() {
    let catalogue = MessageCatalogue::new("en_US", PhpArray::new());
    catalogue.set_catalogue_metadata(b"key", Value::from("value"), b"messages");
    catalogue.add(
        &messages(&[
            ("foo", "bar"),
            ("key", ""),
            ("key.with.cdata", "<source> & <target>"),
            (
                "translation.key.that.is.longer.than.eighty.characters.should.not.have.name.attribute",
                "value",
            ),
        ]),
        b"messages",
    );
    catalogue.set_metadata(
        b"key",
        metadata(
            "target-attributes",
            Value::Array(php_array!["order" => 1_i64]),
        ),
        b"messages",
    );

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-2.0-clean.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr_xliff2()),
    );
}

#[test]
fn testFormatIcuCatalogueXliff2() {
    let domain = std::format!("messages{INTL_DOMAIN_SUFFIX}");
    let catalogue = MessageCatalogue::new("en_US", PhpArray::new());
    catalogue.add(&messages(&[("foo", "bar")]), domain.as_bytes());

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-2.0+intl-icu.xlf",
        &format(&dumper, &catalogue, &domain, &fr_fr_xliff2()),
    );
}

#[test]
fn testFormatCatalogueWithCustomToolInfo() {
    let options = php_array![
        "default_locale" => "en_US",
        "tool_info" => php_array![
            "tool-id" => "foo",
            "tool-name" => "foo",
            "tool-version" => "0.0",
            "tool-company" => "Foo",
        ],
    ];

    let catalogue = catalogue_with("en_US", &[("foo", "bar")]);

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-tool-info.xlf",
        &format(&dumper, &catalogue, "messages", &options),
    );
}

#[test]
fn testFormatCatalogueWithTargetAttributesMetadata() {
    let catalogue = catalogue_with("en_US", &[("foo", "bar")]);
    catalogue.set_metadata(
        b"foo",
        metadata(
            "target-attributes",
            Value::Array(php_array!["state" => "needs-translation"]),
        ),
        b"messages",
    );

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-target-attributes.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr()),
    );
}

#[test]
fn testFormatCatalogueWithNotesMetadata() {
    let catalogue = catalogue_with("en_US", &[("foo", "bar"), ("baz", "biz")]);
    catalogue.set_metadata(
        b"foo",
        metadata(
            "notes",
            arrays(vec![
                php_array!["category" => "state", "content" => "new"],
                php_array!["category" => "approved", "content" => "true"],
                php_array!["category" => "section", "content" => "user login", "priority" => "1"],
            ]),
        ),
        b"messages",
    );
    catalogue.set_metadata(
        b"baz",
        metadata(
            "notes",
            arrays(vec![
                php_array!["id" => "x", "content" => "x_content"],
                php_array!["appliesTo" => "target", "category" => "quality", "content" => "Fuzzy"],
            ]),
        ),
        b"messages",
    );

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-notes-meta.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr_xliff2()),
    );
}

#[test]
fn testDumpCatalogueWithXliffExtension() {
    let catalogue = clean_catalogue();

    let dumper = XliffFileDumper::new("xliff");

    assert_equals_fixture(
        "resources-clean.xliff",
        &format(&dumper, &catalogue, "messages", &fr_fr()),
    );
}

#[test]
fn testEmptyMetadataNotes() {
    let catalogue = catalogue_with("en_US", &[("empty", "notes"), ("full", "notes")]);
    catalogue.set_metadata(b"empty", metadata("notes", arrays(Vec::new())), b"messages");
    catalogue.set_metadata(
        b"full",
        metadata(
            "notes",
            arrays(vec![php_array![
                "category" => "file-source",
                "priority" => 1_i64,
                "content" => "test/path/to/translation/Example.1.html.twig:27",
            ]]),
        ),
        b"messages",
    );

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-2.0-empty-notes.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr_xliff2()),
    );
}

#[test]
fn testFormatCatalogueXliff2WithSegmentAttributes() {
    let catalogue = catalogue_with("en_US", &[("foo", "bar"), ("key", "")]);
    catalogue.set_metadata(
        b"foo",
        metadata(
            "segment-attributes",
            Value::Array(php_array!["state" => "translated"]),
        ),
        b"messages",
    );
    catalogue.set_metadata(
        b"key",
        metadata(
            "segment-attributes",
            Value::Array(php_array!["state" => "translated", "subState" => "My Value"]),
        ),
        b"messages",
    );

    let dumper = XliffFileDumper::default();

    assert_equals_fixture(
        "resources-2.0-segment-attributes.xlf",
        &format(&dumper, &catalogue, "messages", &fr_fr_xliff2()),
    );
}
