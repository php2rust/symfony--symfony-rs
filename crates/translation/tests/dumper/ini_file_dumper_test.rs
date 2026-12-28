//! Port of Symfony\Component\Translation\Tests\Dumper\IniFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/IniFileDumperTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::IniFileLoader;
use php2rs_rustfony_translation::dumper::IniFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};
use crate::common::{load_contents, messages};

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = IniFileDumper::new();

    assert_equals_fixture(
        "resources.ini",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testRoundTripPreservesLiteralValues() {
    let pairs = [
        ("path", r"\\server\share"),
        ("placeholder", r#"Use "${name}" in your template."#),
        ("price", "The total is $5."),
        ("multiline", "Say \"hi\"\nand \"leave\"\r\n"),
    ];
    let catalogue = catalogue_with("en", &pairs);

    let contents = format(
        &IniFileDumper::new(),
        &catalogue,
        "messages",
        &PhpArray::new(),
    );

    assert_eq!(messages(&pairs), load_contents(&IniFileLoader, &contents));
}
