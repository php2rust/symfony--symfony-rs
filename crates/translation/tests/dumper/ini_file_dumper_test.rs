//! Port of Symfony\Component\Translation\Tests\Dumper\IniFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/IniFileDumperTest.php

use php_value::PhpArray;
use symfony_translation::dumper::IniFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = IniFileDumper::new();

    assert_equals_fixture(
        "resources.ini",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}
