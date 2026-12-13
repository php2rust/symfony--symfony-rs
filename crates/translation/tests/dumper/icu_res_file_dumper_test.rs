//! Port of Symfony\Component\Translation\Tests\Dumper\IcuResFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/IcuResFileDumperTest.php

use php_value::PhpArray;
use symfony_translation::dumper::IcuResFileDumper;

use super::{catalogue_with, format};
use crate::common::upstream_fixture;

/// `resourcebundle/res/en.res` is binary: read from upstream's checkout.
#[test]
fn testFormatCatalogue() {
    let Some(path) = upstream_fixture("resourcebundle/res/en.res") else {
        return;
    };
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = IcuResFileDumper::new();

    assert_eq!(
        std::fs::read(String::from_utf8(path).unwrap()).unwrap(),
        format(&dumper, &catalogue, "messages", &PhpArray::new())
    );
}
