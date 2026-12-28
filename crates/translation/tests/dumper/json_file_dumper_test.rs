//! Port of Symfony\Component\Translation\Tests\Dumper\JsonFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/JsonFileDumperTest.php

use php2rs_compatibility_tools::value::json::JSON_HEX_QUOT;
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_translation::dumper::JsonFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = JsonFileDumper::new();

    assert_equals_fixture(
        "resources.json",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}

#[test]
fn testDumpWithCustomEncoding() {
    let catalogue = catalogue_with("en", &[("foo", "\"bar\"")]);

    let dumper = JsonFileDumper::new();

    assert_equals_fixture(
        "resources.dump.json",
        &format(
            &dumper,
            &catalogue,
            "messages",
            &php_array!["json_encoding" => JSON_HEX_QUOT],
        ),
    );
}
