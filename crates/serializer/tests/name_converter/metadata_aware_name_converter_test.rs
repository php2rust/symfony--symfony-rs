//! MetadataAwareNameConverterTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/NameConverter/MetadataAwareNameConverterTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::{
    AttributeLoader, LoaderInterface, YamlFileLoader,
};
use php2rs_rustfony_serializer::name_converter::{
    CamelCaseToSnakeCaseNameConverter, MetadataAwareNameConverter, NameConverterInterface,
};
use php2rs_rustfony_serializer::{ClassOrObject, Context, Result};
use rstest::rstest;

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
#[case::duux("duux", "duxi")]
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
#[case::duux("duux", "duxi")]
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
#[case::duux("duux", "duxi")]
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
#[case::duux("duux", "duxi")]
#[case::int("0", "0")]
fn testDenormalizeWithFallback(#[case] expected: &str, #[case] property_name: &str) {
    assert_eq!(
        expected,
        denormalize(&with_fallback(), property_name, &serialized_name_dummy())
    );
}

/// `attributeAndContextProvider()`.
fn attribute_and_context_provider() -> Vec<(&'static str, &'static str, PhpArray)> {
    vec![
        ("buz", "buz", php_array!["groups" => php_array!["a"]]),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["b"]],
        ),
        ("buz", "buz", php_array!["groups" => "a"]),
        ("buzForExport", "buz", php_array!["groups" => "b"]),
        ("buz", "buz", php_array!["groups" => php_array!["c"]]),
        ("buz", "buz", PhpArray::new()),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["*"]],
        ),
        ("duux", "duxi", php_array!["groups" => php_array!["*"]]),
        ("duux", "duxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "puux", PhpArray::new()),
        ("puux", "puux", php_array!["groups" => php_array!["*"]]),
        ("puux", "puxi", php_array!["groups" => php_array!["i"]]),
        ("puux", "puxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "puux", php_array!["groups" => php_array!["z"]]),
    ]
}

#[test]
fn testNormalizeWithGroups() {
    let class = other_serialized_name_dummy();
    for (property_name, expected, context) in attribute_and_context_provider() {
        assert_eq!(
            expected,
            attributes()
                .normalize(property_name, Some(&class), None, &context)
                .unwrap(),
            "{property_name} {context:?}"
        );
    }
}

#[test]
fn testDenormalizeWithGroups() {
    let class = other_serialized_name_dummy();
    for (expected, property_name, context) in attribute_and_context_provider() {
        assert_eq!(
            expected,
            attributes()
                .denormalize(property_name, Some(&class), None, &context)
                .unwrap(),
            "{property_name} {context:?}"
        );
    }
}

/// `fallbackAttributeAndContextProvider()`.
fn fallback_attribute_and_context_provider() -> Vec<(&'static str, &'static str, PhpArray)> {
    vec![
        ("buz", "BUZ", php_array!["groups" => php_array!["a"]]),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["b"]],
        ),
        ("buz", "BUZ", php_array!["groups" => "a"]),
        ("buzForExport", "buz", php_array!["groups" => "b"]),
        ("buz", "BUZ", php_array!["groups" => php_array!["c"]]),
        ("buz", "BUZ", PhpArray::new()),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["*"]],
        ),
        ("duux", "duxi", php_array!["groups" => php_array!["*"]]),
        ("duux", "duxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "PUUX", PhpArray::new()),
        ("puux", "PUUX", php_array!["groups" => php_array!["*"]]),
        ("puux", "puxi", php_array!["groups" => php_array!["i"]]),
        ("puux", "puxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "PUUX", php_array!["groups" => php_array!["z"]]),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "noGroupRenamedInClassGroup",
            "NOGROUPRENAMEDINCLASSGROUP",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroupRenamedInClassGroup",
            "renamedInClassGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroupRenamedInClassGroup",
            "renamedInClassGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
    ]
}

#[test]
fn testNormalizeWithGroupsAndFallback() {
    let class = other_serialized_name_dummy();
    for (property_name, expected, context) in fallback_attribute_and_context_provider() {
        assert_eq!(
            expected,
            with_fallback()
                .normalize(property_name, Some(&class), None, &context)
                .unwrap(),
            "{property_name} {context:?}"
        );
    }
}

/// `denormalizeFallbackAttributeAndContextProvider()`.
fn denormalize_fallback_attribute_and_context_provider()
-> Vec<(&'static str, &'static str, PhpArray)> {
    vec![
        ("buz", "BUZ", php_array!["groups" => php_array!["a"]]),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["b"]],
        ),
        ("buz", "BUZ", php_array!["groups" => "a"]),
        ("buzForExport", "buz", php_array!["groups" => "b"]),
        ("buz", "BUZ", php_array!["groups" => php_array!["c"]]),
        ("buz", "BUZ", PhpArray::new()),
        (
            "buzForExport",
            "buz",
            php_array!["groups" => php_array!["*"]],
        ),
        ("duux", "duxi", php_array!["groups" => php_array!["*"]]),
        ("duux", "duxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "PUUX", PhpArray::new()),
        ("puux", "PUUX", php_array!["groups" => php_array!["*"]]),
        ("puux", "puxi", php_array!["groups" => php_array!["i"]]),
        ("puux", "puxa", php_array!["groups" => php_array!["a"]]),
        ("puux", "PUUX", php_array!["groups" => php_array!["z"]]),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "customgroup",
            "customGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => PhpArray::new(), "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["*"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "customgroup",
            "customGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "customgroup",
            "customGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy"], "enable_default_groups" => true],
        ),
        (
            "defaultgroup",
            "defaultGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "classgroup",
            "classGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "nogroup",
            "noGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "renamedinclassgroup",
            "renamedInClassGroup",
            php_array!["groups" => php_array!["custom"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroupRenamedInClassGroup",
            "renamedInClassGroup",
            php_array!["groups" => php_array!["Default", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroupRenamedInClassGroup",
            "renamedInClassGroup",
            php_array!["groups" => php_array!["Default"], "enable_default_groups" => true],
        ),
        (
            "defaultGroup",
            "renamedDefaultGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy", "custom"], "enable_default_groups" => true],
        ),
        (
            "classGroup",
            "renamedClassGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy", "custom"], "enable_default_groups" => true],
        ),
        (
            "noGroup",
            "renamedNoGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy", "custom"], "enable_default_groups" => true],
        ),
        (
            "customGroup",
            "renamedCustomGroup",
            php_array!["groups" => php_array!["OtherSerializedNameDummy", "custom"], "enable_default_groups" => true],
        ),
    ]
}

#[test]
fn testDenormalizeWithGroupsAndFallback() {
    let class = other_serialized_name_dummy();
    for (expected, property_name, context) in denormalize_fallback_attribute_and_context_provider()
    {
        assert_eq!(
            expected,
            with_fallback()
                .denormalize(property_name, Some(&class), None, &context)
                .unwrap(),
            "{property_name} {context:?}"
        );
    }
}

#[test]
fn testDenormalizeWithAndWithoutDefaultGroups() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    let denormalize = |context: &PhpArray| {
        converter
            .denormalize("renamedNoGroup", Some(&class), None, context)
            .unwrap()
    };

    assert_eq!(
        "renamedNoGroup",
        denormalize(&php_array!["groups" => php_array!["Default"]])
    );
    assert_eq!(
        "noGroup",
        denormalize(
            &php_array!["groups" => php_array!["Default"], "enable_default_groups" => true]
        )
    );
}

/// The stub fallback that appends the format.
#[derive(Debug)]
struct FormatFallback;

impl NameConverterInterface for FormatFallback {
    fn normalize(
        &self,
        property_name: &str,
        _: Option<&str>,
        format: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(format!("{property_name}_{}", format.unwrap_or_default()))
    }

    fn denormalize(
        &self,
        _: &str,
        _: Option<&str>,
        _: Option<&str>,
        _: &Context,
    ) -> Result<String> {
        Ok(String::new())
    }
}

#[test]
fn testNormalizeCallsTheFallbackEachTime() {
    let converter = converter_with(AttributeLoader::default(), Some(Arc::new(FormatFallback)));
    let class = serialized_name_dummy();
    let normalize = |name: &str, format: &str| {
        converter
            .normalize(name, Some(&class), Some(format), &PhpArray::new())
            .unwrap()
    };

    assert_eq!("baz", normalize("foo", "json"));
    assert_eq!("baz", normalize("foo", "xml"));
    assert_eq!("quux_json", normalize("quux", "json"));
    assert_eq!("quux_xml", normalize("quux", "xml"));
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
fn testNormalizeWithGroupsAndFalseCacheKey() {
    let converter = attributes();
    let class = other_serialized_name_dummy();
    for (expected, group) in [("puxi", "i"), ("puxa", "a")] {
        let context = php_array!["groups" => php_array![group], "cache_key" => false];
        assert_eq!(
            expected,
            converter
                .normalize("puux", Some(&class), None, &context)
                .unwrap()
        );
    }
}

#[test]
fn testDenormalizeUngroupedSerializedNameWithStarGroup() {
    // without the default groups, a property that has a serialized name but no group is not
    // resolved for the groups ['*']
    assert_eq!(
        "renamedNoGroup",
        attributes()
            .denormalize(
                "renamedNoGroup",
                Some(&other_serialized_name_dummy()),
                None,
                &php_array!["groups" => php_array!["*"]]
            )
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
        converter.denormalize(
            "five",
            Some(&nested_path_and_name()),
            None,
            &PhpArray::new(),
        ),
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

/// The names of `NestedPathAndNameSameGroup` in the group `a` give this
/// exception.
#[track_caller]
fn assert_same_group_error(result: Result<String>) {
    expect_error(
        result,
        "LogicException",
        Some(&format!(
            "Found SerializedName and SerializedPath attributes on property \"bar\" of class \"{}\".",
            declared::class("NameConverter\\NestedPathAndNameSameGroup")
        )),
    );
}

#[test]
fn testDenormalizeWithNestedPathAndNameSameGroup() {
    let class = declared::class("NameConverter\\NestedPathAndNameSameGroup");
    assert_same_group_error(attributes().denormalize(
        "eight",
        Some(&class),
        None,
        &php_array!["groups" => "a"],
    ));
}

#[test]
fn testDenormalizeWithNestedPathAndNameDifferentGroups() {
    let class = declared::class("NameConverter\\NestedPathAndNameDifferentGroups");
    assert_eq!(
        "baz",
        attributes()
            .denormalize("eleven", Some(&class), None, &php_array!["groups" => "a"])
            .unwrap()
    );
}

#[test]
fn testNormalizeWithNestedPathAndNameSameGroup() {
    let class = declared::class("NameConverter\\NestedPathAndNameSameGroup");
    assert_same_group_error(attributes().normalize(
        "bar",
        Some(&class),
        None,
        &php_array!["groups" => "a"],
    ));
}

#[test]
fn testNormalizeWithNestedPathAndNameDifferentGroups() {
    let class = declared::class("NameConverter\\NestedPathAndNameDifferentGroups");
    assert_eq!(
        "eleven",
        attributes()
            .normalize("baz", Some(&class), None, &php_array!["groups" => "a"])
            .unwrap()
    );
}

#[test]
fn testNormalizeCacheSizeLimit() {
    let key = "testNormalizeCacheSizeLimit";
    let converter = attributes().with_shared_cache_key(Some(key.to_owned()));
    let class = other_serialized_name_dummy();
    for i in 0..2000 {
        assert_eq!(
            format!("unknown{i}"),
            normalize(&converter, &format!("unknown{i}"), &class)
        );
    }
    assert_eq!("quux", normalize(&converter, "qux", &class));

    for cache in [
        converter.normalize_cache_lens(),
        MetadataAwareNameConverter::shared_normalize_cache_lens(key),
    ] {
        assert_eq!(1, cache.len());
        assert!(cache[0] <= 1001);
    }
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

/// A metadata factory that fails the test when it is asked for a class.
#[derive(Default)]
struct UnusedFactory {
    calls: AtomicUsize,
}

impl ClassMetadataFactoryInterface for UnusedFactory {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(Arc::new(ClassMetadata::new(value.class(), None)))
    }

    fn has_metadata_for(&self, _: ClassOrObject<'_>) -> bool {
        self.calls.fetch_add(1, Ordering::SeqCst);
        false
    }
}

/// The converter gives `yaml_foo` for `foo`, and back.
#[track_caller]
fn assert_yaml_names(converter: &MetadataAwareNameConverter) {
    let class = fixtures::SCALAR_DUMMY;
    assert_eq!("yaml_foo", normalize(converter, "foo", class));
    assert_eq!("foo", denormalize(converter, "yaml_foo", class));
}

/// The converter knows no names.
#[track_caller]
fn assert_no_names(converter: &MetadataAwareNameConverter) {
    let class = fixtures::SCALAR_DUMMY;
    assert_eq!("foo", normalize(converter, "foo", class));
    assert_eq!("yaml_foo", denormalize(converter, "yaml_foo", class));
}

#[test]
fn testConvertersCreatedWithTheSameSharedCacheKeyShareTheNamesTheyResolve() {
    fixtures::new_scalar_dummy();
    let key = "testConvertersCreatedWithTheSameSharedCacheKeyShareTheNamesTheyResolve";
    assert_yaml_names(&yaml().with_shared_cache_key(Some(key.to_owned())));

    let metadata_factory = Arc::new(UnusedFactory::default());
    let converter = MetadataAwareNameConverter::new(metadata_factory.clone(), None)
        .with_shared_cache_key(Some(key.to_owned()));

    assert_yaml_names(&converter);
    assert_eq!(0, metadata_factory.calls.load(Ordering::SeqCst));
}

#[test]
fn testConvertersCreatedWithDifferentSharedCacheKeysDoNotShare() {
    fixtures::new_scalar_dummy();
    let key = "testConvertersCreatedWithDifferentSharedCacheKeysDoNotShare";
    normalize(
        &yaml().with_shared_cache_key(Some(format!("{key}1"))),
        "foo",
        fixtures::SCALAR_DUMMY,
    );

    assert_no_names(&attributes().with_shared_cache_key(Some(format!("{key}2"))));
}

#[test]
fn testConvertersCreatedWithoutSharedCacheKeyDoNotShare() {
    fixtures::new_scalar_dummy();
    normalize(&yaml(), "foo", fixtures::SCALAR_DUMMY);

    assert_no_names(&attributes());
}

#[test]
fn testCloningAConverterCreatedWithASharedCacheKey() {
    fixtures::new_scalar_dummy();
    let key = "testCloningAConverterCreatedWithASharedCacheKey";
    let converter = yaml().with_shared_cache_key(Some(key.to_owned()));
    normalize(&converter, "foo", fixtures::SCALAR_DUMMY);
    let clone = converter.clone();

    assert_yaml_names(&clone);
    assert_yaml_names(&converter);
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

#[test]
fn testNormalizeDoesNotCacheLongNames() {
    let converter = converter_with(
        AttributeLoader::default(),
        Some(Arc::new(CamelCaseToSnakeCaseNameConverter::default())),
    );
    let name = "a".repeat(100_000);

    assert_eq!(
        format!("{name}_foo"),
        normalize(
            &converter,
            &format!("{name}Foo"),
            &other_serialized_name_dummy()
        )
    );
    assert!(converter.normalize_cache_is_empty());
}
