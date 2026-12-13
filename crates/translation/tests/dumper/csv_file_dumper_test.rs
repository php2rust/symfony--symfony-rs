//! Port of Symfony\Component\Translation\Tests\Dumper\CsvFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/CsvFileDumperTest.php

use php_value::PhpArray;
use symfony_translation::dumper::CsvFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};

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
