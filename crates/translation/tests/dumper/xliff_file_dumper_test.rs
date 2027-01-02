//! Port of Symfony\Component\Translation\Tests\Dumper\XliffFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/XliffFileDumperTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_translation::dumper::{FileDumper, XliffFileDumper};
use php2rs_rustfony_translation::{
    Class, INTL_DOMAIN_SUFFIX, LoaderInterface, MessageCatalogue, XliffFileLoader,
};
use rstest::rstest;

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

fn en(xliff2: bool) -> PhpArray {
    if xliff2 {
        php_array!["default_locale" => "en", "xliff_version" => "2.0"]
    } else {
        php_array!["default_locale" => "en"]
    }
}

/// `$dumper->formatCatalogue($catalogue, 'messages', $options)`.
fn dump(catalogue: &MessageCatalogue, xliff2: bool) -> String {
    String::from_utf8(format(
        &XliffFileDumper::default(),
        catalogue,
        "messages",
        &en(xliff2),
    ))
    .unwrap()
}

fn assert_contains(output: &str, parts: &[&str]) {
    for part in parts {
        assert!(output.contains(part), "{part} in {output}");
    }
}

fn catalogue_with_sources() -> MessageCatalogue {
    let catalogue = catalogue_with(
        "fr",
        &[("navbar.home", "Accueil"), ("navbar.about", "À propos")],
    );
    for (key, source) in [("navbar.home", "Home"), ("navbar.about", "About")] {
        catalogue.set_metadata(
            key.as_bytes(),
            metadata("source", Value::from(source)),
            b"messages",
        );
    }
    catalogue
}

const SOURCES_AND_TARGETS: [&str; 4] = [
    "<source>Home</source>",
    "<source>About</source>",
    "<target>Accueil</target>",
    "<target>À propos</target>",
];

#[test]
fn testFormatCatalogueWithSourceMetadata() {
    let output = dump(&catalogue_with_sources(), false);

    assert_contains(&output, &SOURCES_AND_TARGETS);
    assert_contains(
        &output,
        &["resname=\"navbar.home\"", "resname=\"navbar.about\""],
    );
}

#[test]
fn testFormatCatalogueXliff2WithSourceMetadata() {
    let output = dump(&catalogue_with_sources(), true);

    assert_contains(&output, &SOURCES_AND_TARGETS);
    assert_contains(&output, &["name=\"navbar.home\"", "name=\"navbar.about\""]);
}

#[test]
fn testFormatCatalogueWithoutSourceMetadataFallsBackToKey() {
    let output = dump(&catalogue_with("fr", &[("navbar.home", "Accueil")]), false);

    assert_contains(
        &output,
        &["<source>navbar.home</source>", "resname=\"navbar.home\""],
    );
}

#[test]
fn testFormatCatalogueXliff2KeepsTheKeyWhenItIsTooLongForTheNameAttribute() {
    let key = "a".repeat(101);
    let catalogue = catalogue_with("fr", &[(&key, "Accueil")]);
    catalogue.set_metadata(
        key.as_bytes(),
        metadata("source", Value::from("Home")),
        b"messages",
    );

    let output = dump(&catalogue, true);

    assert!(!output.contains("name="), "{output}");
    assert_contains(&output, &[&std::format!("<source>{key}</source>")]);

    let reloaded = XliffFileLoader::default()
        .load(output.as_bytes(), b"fr", b"messages")
        .unwrap();
    let keys: Vec<Key> = reloaded.all(Some(b"messages")).keys().cloned().collect();
    assert_eq!(vec![Key::from(key.as_str())], keys);
}

#[test]
fn testFormatCatalogueIgnoresNonStringSourceMetadata() {
    let catalogue = catalogue_with("fr", &[("navbar.home", "Accueil")]);
    catalogue.set_metadata(
        b"navbar.home",
        metadata("source", Value::Array(php_array!["not", "a", "string"])),
        b"messages",
    );

    assert_contains(&dump(&catalogue, false), &["<source>navbar.home</source>"]);
}

#[test]
fn testSourceSurvivesALoadDumpRoundTrip() {
    let xliff = r#"<?xml version="1.0" encoding="utf-8"?>
<xliff xmlns="urn:oasis:names:tc:xliff:document:1.2" version="1.2">
  <file source-language="en" target-language="fr" datatype="plaintext" original="file.ext">
    <body>
      <trans-unit id="1" resname="navbar.home">
        <source>Home</source>
        <target>Accueil</target>
      </trans-unit>
    </body>
  </file>
</xliff>"#;

    let catalogue = XliffFileLoader::default()
        .load(xliff.as_bytes(), b"fr", b"messages")
        .unwrap();
    assert_eq!(
        messages(&[("navbar.home", "Accueil")]),
        catalogue.all(Some(b"messages"))
    );

    assert_contains(
        &dump(&catalogue, false),
        &["resname=\"navbar.home\"", "<source>Home</source>"],
    );
}

#[rstest]
#[case("1.2", "order\0status", "Status")]
#[case("2.0", "order\0status", "Status")]
#[case("1.2", "order", "Order\0status")]
#[case("2.0", "order", "Order\0status")]
fn testRejectsTruncatedCatalogueEntries(
    #[case] version: &str,
    #[case] key: &str,
    #[case] value: &str,
) {
    let catalogue = catalogue_with("en", &[(key, value)]);

    let error = XliffFileDumper::default()
        .format_catalogue(
            &catalogue,
            b"messages",
            &php_array!["xliff_version" => version],
        )
        .unwrap_err();

    assert_eq!(Class::InvalidArgument, *error.class());
}

#[test]
fn testFormatCatalogueXliff2IgnoresXliff1Attributes() {
    let catalogue = catalogue_with("en_US", &[("foo", "bar")]);
    catalogue.set_metadata(
        b"foo",
        Value::Array(php_array![
            "notes" => php_array![
                php_array!["priority" => 1, "from" => "developer", "content" => "baz"],
            ],
            "target-attributes" => php_array![
                "state" => "translated", "state-qualifier" => "exact-match", "order" => "1",
            ],
        ]),
        b"messages",
    );

    assert_equals_fixture(
        "resources-2.0-xliff1-attributes.xlf",
        &format(
            &XliffFileDumper::default(),
            &catalogue,
            "messages",
            &fr_fr_xliff2(),
        ),
    );
}
