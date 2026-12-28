//! Port of Symfony\Component\Translation\Tests\Dumper\QtFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/QtFileDumperTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_translation::MessageCatalogue;
use php2rs_rustfony_translation::dumper::QtFileDumper;
use rstest::rstest;

use super::{assert_equals_fixture, format};
use crate::common::{catalogue, messages};

fn list(values: &[&str]) -> Value {
    Value::Array(PhpArray::list(values.iter().map(|v| Value::from(*v))))
}

#[test]
fn testFormatCatalogue() {
    let catalogue = MessageCatalogue::new("en", PhpArray::new());
    catalogue.add(
        &messages(&[("foo", "bar"), ("foo_bar", "foobar"), ("bar_foo", "barfoo")]),
        b"resources",
    );
    catalogue.set_metadata(
        b"foo_bar",
        Value::Array(php_array![
            "comments" => list(&["Comment 1", "Comment 2"]),
            "flags" => list(&["fuzzy", "another"]),
            "sources" => list(&["src/file_1", "src/file_2:50"]),
        ]),
        b"resources",
    );
    catalogue.set_metadata(
        b"bar_foo",
        Value::Array(php_array![
            "comments" => "Comment",
            "flags" => "fuzzy",
            "sources" => "src/file_1",
        ]),
        b"resources",
    );

    let dumper = QtFileDumper::new();

    assert_equals_fixture(
        "resources.ts",
        &format(&dumper, &catalogue, "resources", &PhpArray::new()),
    );
}

fn xml(domain: &str, pairs: &[(&str, &str)]) -> String {
    let catalogue = catalogue(&[(domain, messages(pairs))]);
    let xml = format(&QtFileDumper::new(), &catalogue, domain, &PhpArray::new());
    String::from_utf8(xml).unwrap()
}

#[test]
fn testFormatCatalogueWithControlCharacters() {
    let xml = xml("messages", &[("a\x01b", "c\x1fd\re\tf")]);

    assert!(
        xml.contains(r#"<source>a<byte value="x1"/>b</source>"#),
        "{xml}"
    );
    assert!(
        xml.contains("<translation>c<byte value=\"x1f\"/>d&#13;e\tf</translation>"),
        "{xml}"
    );
}

#[rstest]
#[case("<name>sales &amp; support</name>")]
#[case("<source>save&amp;close</source>")]
#[case("<translation>Save &amp; Close</translation>")]
#[case("<source>&amp;lt;b&amp;gt;</source>")]
#[case("<translation>&amp;#169; &amp;nbsp;</translation>")]
fn testFormatCatalogueWithAmpersands(#[case] expected: &str) {
    let xml = xml(
        "sales & support",
        &[
            ("save&close", "Save & Close"),
            ("&lt;b&gt;", "&#169; &nbsp;"),
        ],
    );

    assert!(xml.contains(expected), "{xml}");
}
