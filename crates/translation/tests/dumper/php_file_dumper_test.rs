//! Port of Symfony\Component\Translation\Tests\Dumper\PhpFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/PhpFileDumperTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::dumper::PhpFileDumper;

use super::{assert_equals_fixture, catalogue_with, format};

#[test]
fn testFormatCatalogue() {
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = PhpFileDumper::new();

    assert_equals_fixture(
        "resources.php",
        &format(&dumper, &catalogue, "messages", &PhpArray::new()),
    );
}
