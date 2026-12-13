//! MetadataAwareNameConverterTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/NameConverter/MetadataAwareNameConverterTest.php

use std::sync::Arc;

use php_value::{PhpArray, php_array};
use rstest::rstest;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::{AttributeLoader, LoaderInterface, YamlFileLoader};
use symfony_serializer::name_converter::{MetadataAwareNameConverter, NameConverterInterface};
use symfony_serializer::{Context, Result};

use crate::normalizer::support::expect_error;
use crate::{declared, fixtures};

/// `SerializedNameDummy::class` (`Tests\Fixtures\Attributes`).
fn serialized_name_dummy() -> String {
    declared::fixture("Attributes\\SerializedNameDummy")
}

/// `OtherSerializedNameDummy::class`.
fn other_serialized_name_dummy() -> String {
    declared::fixture("OtherSerializedNameDummy")
}

/// `NestedPathAndName::class`, declared by the test file.
fn nested_path_and_name() -> String {
    declared::class("NameConverter\\NestedPathAndName")
}

fn converter_with(
    loader: impl LoaderInterface + 'static,
    fallback: Option<Arc<dyn NameConverterInterface>>,
) -> MetadataAwareNameConverter {
    declared::declare();
    MetadataAwareNameConverter::new(
        Arc::new(ClassMetadataFactory::new(Arc::new(loader))),
        fallback,
    )
}

/// `new MetadataAwareNameConverter(new ClassMetadataFactory(new AttributeLoader()))`.
fn attributes() -> MetadataAwareNameConverter {
    converter_with(AttributeLoader::default(), None)
}

/// The converter of `Fixtures/serialized-name-mapping.yml`.
fn yaml() -> MetadataAwareNameConverter {
    let path = declared::upstream_tests()
        .join("Fixtures")
        .join("serialized-name-mapping.yml");
    converter_with(
        YamlFileLoader::new(path.display().to_string()).unwrap(),
        None,
    )
}

/// The stub fallback: `strtoupper()` to normalize, `strtolower()` to
/// denormalize.
#[derive(Debug)]
struct CaseFallback;

impl NameConverterInterface for CaseFallback {
    fn normalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(property_name.to_ascii_uppercase())
    }

    fn denormalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(property_name.to_ascii_lowercase())
    }
}

fn with_fallback() -> MetadataAwareNameConverter {
    converter_with(AttributeLoader::default(), Some(Arc::new(CaseFallback)))
}

fn normalize(converter: &MetadataAwareNameConverter, name: &str, class: &str) -> String {
    converter
        .normalize(name, Some(class), None, &PhpArray::new())
        .unwrap()
}

fn denormalize(converter: &MetadataAwareNameConverter, name: &str, class: &str) -> String {
    converter
        .denormalize(name, Some(class), None, &PhpArray::new())
        .unwrap()
}

#[test]
fn testInterface() {
    let converter = attributes();
    let _: &dyn NameConverterInterface = &converter;
}

/// `attributeProvider()`.
#[rstest]
#[case::foo("foo", "baz")]
#[case::bar("bar", "qux")]
#[case::quux("quux", "quux")]
#[case::int("0", "0")]
fn testNormalize(#[case] property_name: &str, #[case] expected: &str) {
    assert_eq!(
        expected,
        normalize(&attributes(), property_name, &serialized_name_dummy())
    );
}

/// `fallbackAttributeProvider()`.
#[rstest]
#[case::foo("foo", "baz")]
#[case::bar("bar", "qux")]
#[case::quux("quux", "QUUX")]
#[case::int("0", "0")]
fn testNormalizeWithFallback(#[case] property_name: &str, #[case] expected: &str) {
    assert_eq!(
        expected,
        normalize(&with_fallback(), property_name, &serialized_name_dummy())
    );
}

/// `attributeProvider()`.
#[rstest]
#[case::foo("foo", "baz")]
#[case::bar("bar", "qux")]
#[case::quux("quux", "quux")]
#[case::int("0", "0")]
fn testDenormalize(#[case] expected: &str, #[case] property_name: &str) {
    assert_eq!(
        expected,
        denormalize(&attributes(), property_name, &serialized_name_dummy())
    );
}

/// `fallbackAttributeProvider()`.
#[rstest]
#[case::foo("foo", "baz")]
#[case::bar("bar", "qux")]
#[case::quux("quux", "QUUX")]
#[case::int("0", "0")]
fn testDenormalizeWithFallback(#[case] expected: &str, #[case] property_name: &str) {
    assert_eq!(
        expected,
        denormalize(&with_fallback(), property_name, &serialized_name_dummy())
    );
}

/// `attributeAndContextProvider()`.
fn attribute_and_context(case: usize) -> (&'static str, &'static str, PhpArray) {
    match case {
        0 => ("buz", "buz", php_array!["groups" => php_array!["a"]]),
        1 => (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["b"]],
        ),
        2 => ("buz", "buz", php_array!["groups" => "a"]),
        3 => ("buzForExport", "buz", php_array!["groups" => "b"]),
        4 => ("buz", "buz", php_array!["groups" => php_array!["c"]]),
        5 => ("buz", "buz", PhpArray::new()),
        _ => (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["*"]],
        ),
    }
}

#[rstest]
fn testNormalizeWithGroups(#[values(0, 1, 2, 3, 4, 5, 6)] case: usize) {
    let (property_name, expected, context) = attribute_and_context(case);
    assert_eq!(
        expected,
        attributes()
            .normalize(
                property_name,
                Some(&other_serialized_name_dummy()),
                None,
                &context
            )
            .unwrap()
    );
}

#[rstest]
fn testDenormalizeWithGroups(#[values(0, 1, 2, 3, 4, 5, 6)] case: usize) {
    let (expected, property_name, context) = attribute_and_context(case);
    assert_eq!(
        expected,
        attributes()
            .denormalize(
                property_name,
                Some(&other_serialized_name_dummy()),
                None,
                &context
            )
            .unwrap()
    );
}

#[test]
fn testDenormalizeSerializedNameOfGroupedAttributeWithoutContextGroups() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    assert_eq!("quux", normalize(&converter, "qux", &class));
    assert_eq!("qux", denormalize(&converter, "quux", &class));
}

#[test]
fn testDenormalizeWithGroupsAndFalseCacheKey() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    let context = |group: &str| php_array!["groups" => php_array![group], "cache_key" => false];
    assert_eq!(
        "buz",
        converter
            .denormalize("buz", Some(&class), None, &context("a"))
            .unwrap()
    );
    assert_eq!(
        "buzForExport",
        converter
            .denormalize("buz", Some(&class), None, &context("b"))
            .unwrap()
    );
}

#[test]
fn testDenormalizeWithCacheContext() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    let groups = |group: &str| php_array!["groups" => php_array![group]];
    assert_eq!(
        "buz",
        converter
            .denormalize("buz", Some(&class), None, &groups("a"))
            .unwrap()
    );
    assert_eq!(
        "buzForExport",
        converter
            .denormalize("buz", Some(&class), None, &groups("b"))
            .unwrap()
    );
    assert_eq!("buz", denormalize(&converter, "buz", &class));
}

fn nested_path_and_name_message() -> String {
    format!(
        "Found SerializedName and SerializedPath attributes on property \"foo\" of class \"{}\".",
        nested_path_and_name()
    )
}

#[test]
fn testDenormalizeWithNestedPathAndName() {
    let converter = attributes();
    expect_error(
        converter.denormalize("foo", Some(&nested_path_and_name()), None, &PhpArray::new()),
        "LogicException",
        Some(&nested_path_and_name_message()),
    );
}

#[test]
fn testNormalizeWithNestedPathAndName() {
    let converter = attributes();
    expect_error(
        converter.normalize("foo", Some(&nested_path_and_name()), None, &PhpArray::new()),
        "LogicException",
        Some(&nested_path_and_name_message()),
    );
}

#[test]
fn testNormalizeCacheSizeLimit() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    for i in 0..2000 {
        assert_eq!(
            format!("unknown{i}"),
            normalize(&converter, &format!("unknown{i}"), &class)
        );
    }
    assert_eq!("quux", normalize(&converter, "qux", &class));

    assert!(converter.normalize_cache_len(&class) <= 1001);
}

#[test]
fn testNormalizeAndDenormalizeAfterAConverterWithoutMapping() {
    fixtures::new_dummy();
    let dummy = declared::fixture("Dummy");
    let attributes = attributes();
    let yaml = yaml();

    assert_eq!("foo", normalize(&attributes, "foo", &dummy));
    assert_eq!("yaml_foo", denormalize(&attributes, "yaml_foo", &dummy));

    assert_eq!("yaml_foo", normalize(&yaml, "foo", &dummy));
    assert_eq!("foo", denormalize(&yaml, "yaml_foo", &dummy));
}

#[test]
fn testNormalizeAndDenormalizeAfterAConverterWithMapping() {
    fixtures::new_scalar_dummy();
    let yaml = yaml();
    let attributes = attributes();

    assert_eq!("yaml_foo", normalize(&yaml, "foo", fixtures::SCALAR_DUMMY));
    assert_eq!(
        "foo",
        denormalize(&yaml, "yaml_foo", fixtures::SCALAR_DUMMY)
    );

    assert_eq!("foo", normalize(&attributes, "foo", fixtures::SCALAR_DUMMY));
    assert_eq!(
        "yaml_foo",
        denormalize(&attributes, "yaml_foo", fixtures::SCALAR_DUMMY)
    );
}

#[test]
fn testDenormalizeDoesNotCacheUnknownNames() {
    fixtures::new_dummy();
    let dummy = declared::fixture("Dummy");
    let converter = yaml();
    for i in 0..2000 {
        assert_eq!(
            format!("unknown{i}"),
            denormalize(&converter, &format!("unknown{i}"), &dummy)
        );
    }
    assert_eq!("foo", denormalize(&converter, "yaml_foo", &dummy));
    assert_eq!("foo", denormalize(&converter, "yaml_foo", &dummy));

    assert_eq!(1, converter.denormalize_cache_entry_count());
}

#[test]
fn testNormalizeDoesNotCacheStdClassProperties() {
    let converter = yaml();
    for i in 0..2000 {
        assert_eq!(
            format!("property{i}"),
            normalize(&converter, &format!("property{i}"), "stdClass")
        );
    }

    assert!(converter.normalize_cache_is_empty());
}
