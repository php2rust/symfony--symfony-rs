//! Port of SerializerExtractorTest.php. The extractor is
//! `symfony_serializer::property_info::SerializerExtractor`; the fixtures'
//! serializer attributes (`#[Groups]`, `#[Ignore]`) are declared as PHP
//! recorded them (`tests/data/fixtures.json`).
//!
//! Upstream: symfony/property-info Tests/Extractor/SerializerExtractorTest.php

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "recorded fixture data; a failure fails the test"
)]

use std::sync::{Arc, Once};

use php2rs_compatibility_tools::value::{PhpArray, Value, vectors};
use php2rs_rustfony_property_info::{Context, PropertyListExtractor};
use rstest::{fixture, rstest};
use serde_json::Value as Json;
use symfony_serializer::mapping::factory::ClassMetadataFactory;
use symfony_serializer::mapping::loader::AttributeLoader;
use symfony_serializer::php::attribute::{self, Attribute, ClassAttributes};
use symfony_serializer::property_info::SerializerExtractor;

use crate::common::{declare_fixtures, fixture as fixture_class};

/// The recorded `[name, arguments]` attributes of a reflector.
fn attributes(json: &Json) -> Vec<Attribute> {
    json["attributes"].as_array().map_or_else(Vec::new, |list| {
        list.iter()
            .map(|a| {
                let arguments = match vectors::decode(&a[1]).expect("recorded arguments") {
                    Value::Array(arguments) => arguments,
                    _ => PhpArray::new(),
                };
                Attribute::new(a[0].as_str().expect("an attribute name"), arguments)
            })
            .collect()
    })
}

/// Declares the fixture classes, and the attributes of those that have
/// some, once.
fn declare_attributes() {
    static DECLARED: Once = Once::new();
    declare_fixtures();
    DECLARED.call_once(|| {
        let classes: Vec<Json> =
            serde_json::from_str(include_str!("data/fixtures.json")).expect("valid JSON");
        for class in &classes {
            let named = |key: &str| -> Vec<(String, Vec<Attribute>)> {
                class[key]
                    .as_array()
                    .map_or(&[][..], Vec::as_slice)
                    .iter()
                    .filter(|m| m["class"] == class["name"])
                    .map(|m| (m["name"].as_str().unwrap_or("").to_owned(), attributes(m)))
                    .filter(|(_, a)| !a.is_empty())
                    .collect()
            };
            let declared = ClassAttributes {
                class: attributes(class),
                properties: named("properties"),
                methods: named("methods"),
            };
            if declared != ClassAttributes::default() {
                attribute::declare(class["name"].as_str().unwrap_or(""), declared);
            }
        }
    });
}

#[fixture]
fn extractor() -> SerializerExtractor {
    declare_attributes();
    let class_metadata_factory = ClassMetadataFactory::new(Arc::new(AttributeLoader::default()));
    SerializerExtractor::new(Arc::new(class_metadata_factory))
}

/// `['serializer_groups' => $groups]`.
fn groups(groups: Option<&[&str]>) -> Context {
    Context {
        serializer_groups: Some(groups.map_or(Value::Null, |groups| {
            Value::Array(PhpArray::list(groups.iter().map(|g| Value::from(*g))))
        })),
        ..Context::default()
    }
}

#[rstest]
fn testGetProperties(extractor: SerializerExtractor) {
    assert_eq!(
        Some(vec!["collection".to_owned()]),
        extractor
            .get_properties(&fixture_class("Dummy"), &groups(Some(&["a"])))
            .unwrap()
    );
}

#[rstest]
fn testGetPropertiesWithIgnoredProperties(extractor: SerializerExtractor) {
    assert_eq!(
        Some(vec!["visibleProperty".to_owned()]),
        extractor
            .get_properties(&fixture_class("IgnorePropertyDummy"), &groups(Some(&["a"])))
            .unwrap()
    );
}

#[rstest]
fn testGetPropertiesWithAnyGroup(extractor: SerializerExtractor) {
    assert_eq!(
        Some(vec!["analyses".to_owned(), "feet".to_owned()]),
        extractor
            .get_properties(&fixture_class("AdderRemoverDummy"), &groups(None))
            .unwrap()
    );
}

#[rstest]
fn testGetPropertiesWithNonExistentClassReturnsNull(extractor: SerializerExtractor) {
    assert_eq!(
        None,
        extractor
            .get_properties("NonExistent", &Context::default())
            .unwrap()
    );
}

/// Default groups enabled, `serializer_groups`, the properties.
type GroupRow = (
    bool,
    Option<&'static [&'static str]>,
    &'static [&'static str],
);

fn check_group_rows(extractor: &SerializerExtractor, rows: &[GroupRow]) {
    for (enable_default_groups, serializer_groups, expected) in rows {
        let context = Context {
            enable_default_groups: enable_default_groups.then_some(true),
            ..groups(*serializer_groups)
        };
        assert_eq!(
            Some(expected.iter().map(|&p| p.to_owned()).collect::<Vec<_>>()),
            extractor
                .get_properties(&fixture_class("GroupPropertyDummy"), &context)
                .unwrap(),
            "{enable_default_groups} {serializer_groups:?}"
        );
    }
}

#[rstest]
fn testGetPropertiesWithDefaultGroups(extractor: SerializerExtractor) {
    let rows: [GroupRow; 12] = [
        (
            false,
            None,
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (false, Some(&[]), &[]),
        (
            false,
            Some(&["*"]),
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (false, Some(&["custom"]), &["customGroup"]),
        (false, Some(&["Default"]), &["defaultGroup"]),
        (false, Some(&["GroupPropertyDummy"]), &["classGroup"]),
        (
            true,
            None,
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (
            true,
            Some(&[]),
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (
            true,
            Some(&["*"]),
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (true, Some(&["custom"]), &["customGroup"]),
        (
            true,
            Some(&["Default"]),
            &["noGroup", "defaultGroup", "classGroup"],
        ),
        (
            true,
            Some(&["GroupPropertyDummy"]),
            &["noGroup", "defaultGroup", "classGroup"],
        ),
    ];
    check_group_rows(&extractor, &rows);
}

#[rstest]
fn testGetPropertiesWithDefaultGroupsAndCustomGroups(extractor: SerializerExtractor) {
    let rows: [GroupRow; 2] = [
        (
            true,
            Some(&["Default", "custom"]),
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
        (
            true,
            Some(&["GroupPropertyDummy", "custom"]),
            &["noGroup", "customGroup", "defaultGroup", "classGroup"],
        ),
    ];
    check_group_rows(&extractor, &rows);
}
