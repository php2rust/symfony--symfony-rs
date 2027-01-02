//! Port of Symfony\Component\Translation\Tests\Dumper\MoFileDumperTest.php.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/translation Tests/Dumper/MoFileDumperTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_translation::dumper::MoFileDumper;

use super::{catalogue_with, format};
use crate::common::upstream_fixture;

/// `resources.mo` is binary: read from upstream's checkout.
#[test]
fn testFormatCatalogue() {
    let Some(path) = upstream_fixture("resources.mo") else {
        return;
    };
    let catalogue = catalogue_with("en", &[("foo", "bar")]);

    let dumper = MoFileDumper::new();

    assert_eq!(
        std::fs::read(String::from_utf8(path).unwrap()).unwrap(),
        format(&dumper, &catalogue, "messages", &PhpArray::new())
    );
}

#[test]
fn testEmptyLastTranslationIsNullTerminated() {
    let catalogue = catalogue_with("en", &[("first", "First"), ("last", "")]);

    let output = format(
        &MoFileDumper::new(),
        &catalogue,
        "messages",
        &PhpArray::new(),
    );

    assert!(output.ends_with(b"First\0\0"), "{output:?}");
}

#[test]
fn testMessagesAreSortedBySource() {
    let catalogue = catalogue_with(
        "en",
        &[
            ("b", "lower b"),
            ("9", "nine"),
            ("a", "lower a"),
            ("B", "upper b"),
            ("10", "ten"),
        ],
    );

    let output = format(
        &MoFileDumper::new(),
        &catalogue,
        "messages",
        &PhpArray::new(),
    );

    assert!(
        output.ends_with(
            b"\x0010\x009\x00B\x00a\x00b\x00ten\x00nine\x00upper b\x00lower a\x00lower b\x00"
        ),
        "{output:?}"
    );
}
