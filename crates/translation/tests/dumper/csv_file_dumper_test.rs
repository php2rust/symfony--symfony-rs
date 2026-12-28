//! Port of Symfony\Component\Translation\Tests\Dumper\CsvFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/CsvFileDumperTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::CsvFileLoader;
use php2rs_rustfony_translation::dumper::CsvFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};
use crate::common::{load_contents, messages};

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with(
        "en",
        &[("foo", "bar"), ("bar", "foo\nfoo"), ("foo;foo", "bar")],
    );

    let dumper = CsvFileDumper::new();

    assert_equals_fixture(
        "valid.csv",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testRoundTripWithBackslashesAndEnclosures() {
    let pairs = [
        (r#"key\"suffix"#, r#"value\"suffix"#),
        ("path", r"C:\temp\"),
        ("quoted", r#""quoted"; value"#),
    ];
    let catalogue = catalogue_with("en", &pairs);

    let contents = format(
        &CsvFileDumper::new(),
        &catalogue,
        "messages",
        &PhpArray::new(),
    );

    assert_eq!(
        messages(&pairs),
        load_contents(&CsvFileLoader::default(), &contents)
    );
}
