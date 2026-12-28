//! YamlFileLoaderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/YamlFileLoaderTest.php

use php2rs_rustfony_serializer::mapping::loader::{LoaderInterface, YamlFileLoader};
use php2rs_rustfony_serializer::mapping::{
    AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata,
};
use symfony_property_access::PropertyPath;

use super::context_mapping::{assert_loaded_contexts, assert_name, assert_path};
use crate::declared;
use crate::mapping::test_class_metadata_factory::{ATTRIBUTES, create_xml_class_metadata};
use crate::normalizer::support::expect_error;

fn fixture(name: &str) -> String {
    declared::upstream_tests()
        .join("Fixtures")
        .join(name)
        .display()
        .to_string()
}

/// `setUp()`: the loader of `serialization.yml`.
fn loader() -> YamlFileLoader {
    YamlFileLoader::new(fixture("serialization.yml")).unwrap()
}

/// `new ClassMetadata(GroupDummy::class)`.
fn metadata() -> ClassMetadata {
    ClassMetadata::new(&format!("{ATTRIBUTES}GroupDummy"), None)
}

fn load(class: &str) -> ClassMetadata {
    let mut class_metadata = ClassMetadata::new(&format!("{ATTRIBUTES}{class}"), None);
    loader().load_class_metadata(&mut class_metadata).unwrap();
    class_metadata
}

#[test]
fn testInterface() {
    let loader = loader();
    let _: &dyn LoaderInterface = &loader;
}

#[test]
fn testLoadClassMetadataReturnsTrueIfSuccessful() {
    assert!(loader().load_class_metadata(&mut metadata()).unwrap());
}

#[test]
fn testLoadClassMetadataReturnsFalseWhenEmpty() {
    let loader = YamlFileLoader::new(fixture("empty-mapping.yml")).unwrap();
    assert!(!loader.load_class_metadata(&mut metadata()).unwrap());
}

#[test]
fn testLoadClassMetadataReturnsThrowsInvalidMapping() {
    let loader = YamlFileLoader::new(fixture("invalid-mapping.yml")).unwrap();
    expect_error(
        loader.load_class_metadata(&mut metadata()),
        "MappingException",
        None,
    );
}

#[test]
fn testLoadClassMetadata() {
    let mut metadata = metadata();
    loader().load_class_metadata(&mut metadata).unwrap();
    assert_eq!(create_xml_class_metadata(), metadata);
}

#[test]
fn testMaxDepth() {
    let class_metadata = load("MaxDepthDummy");
    assert_eq!(
        Some(2),
        class_metadata.attribute("foo").unwrap().get_max_depth()
    );
    assert_eq!(
        Some(3),
        class_metadata.attribute("bar").unwrap().get_max_depth()
    );
}

#[test]
fn testSerializedName() {
    let class_metadata = load("SerializedNameDummy");
    assert_eq!(
        Some("baz"),
        class_metadata
            .attribute("foo")
            .unwrap()
            .get_serialized_name()
    );
    assert_eq!(
        Some("qux"),
        class_metadata
            .attribute("bar")
            .unwrap()
            .get_serialized_name()
    );
    assert_name("duxi", &class_metadata, "duux", None);
    assert_name("duxa", &class_metadata, "duux", Some("a"));
}

#[test]
fn testSerializedPath() {
    let class_metadata = load("SerializedPathDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
    assert_eq!(
        Some(&PropertyPath::new("[three][four]").unwrap()),
        class_metadata
            .attribute("seven")
            .unwrap()
            .get_serialized_path()
    );
    assert_path("[five][six]", &class_metadata, "eleven", None);
    assert_path("[six][five]", &class_metadata, "eleven", Some("a"));
}

#[test]
fn testSerializedPathInConstructor() {
    let class_metadata = load("SerializedPathInConstructorDummy");
    assert_eq!(
        Some(&PropertyPath::new("[one][two]").unwrap()),
        class_metadata
            .attribute("three")
            .unwrap()
            .get_serialized_path()
    );
    assert_path("[five][six]", &class_metadata, "eleven", None);
    assert_path("[six][five]", &class_metadata, "eleven", Some("a"));
}

#[test]
fn testLoadDiscriminatorMap() {
    let class_metadata = load("AbstractDummy");
    let mut expected = ClassMetadata::new(
        &format!("{ATTRIBUTES}AbstractDummy"),
        Some(ClassDiscriminatorMapping::new(
            "type",
            vec![
                (
                    "first".to_owned(),
                    format!("{ATTRIBUTES}AbstractDummyFirstChild"),
                ),
                (
                    "second".to_owned(),
                    format!("{ATTRIBUTES}AbstractDummySecondChild"),
                ),
            ],
            Some("first".to_owned()),
        )),
    );
    expected.add_attribute_metadata(AttributeMetadata::new("foo"));
    assert_eq!(expected, class_metadata);
}

#[test]
fn testLoadIgnore() {
    let class_metadata = load("IgnoreDummy");
    assert!(class_metadata.attribute("ignored1").unwrap().is_ignored());
    assert!(class_metadata.attribute("ignored2").unwrap().is_ignored());
}

#[test]
fn testLoadInvalidIgnore() {
    let loader = YamlFileLoader::new(fixture("invalid-ignore.yml")).unwrap();
    expect_error(
        loader.load_class_metadata(&mut ClassMetadata::new(
            &format!("{ATTRIBUTES}IgnoreDummy"),
            None,
        )),
        "MappingException",
        Some("The \"ignore\" value must be a boolean"),
    );
}

/// Loads `$file` of the fixtures for `SerializedNameDummy`.
#[track_caller]
fn assert_invalid(file: &str, message: &str) {
    let loader = YamlFileLoader::new(fixture(file)).unwrap();
    expect_error(
        loader.load_class_metadata(&mut ClassMetadata::new(
            &format!("{ATTRIBUTES}SerializedNameDummy"),
            None,
        )),
        "MappingException",
        Some(message),
    );
}

#[test]
fn testLoadInvalidSerializedShape() {
    assert_invalid(
        "invalid-serialized-shape.yml",
        "The \"serialized\" value must be a list",
    );
}

#[test]
fn testLoadInvalidSerializedGroups() {
    assert_invalid(
        "invalid-serialized-groups.yml",
        "The \"groups\" value must be a list",
    );
}

#[test]
fn testLoadInvalidSerializedGroupName() {
    assert_invalid(
        "invalid-serialized-group-name.yml",
        "Group names must be non-empty strings",
    );
}

#[test]
fn testLoadContexts() {
    assert_loaded_contexts(&loader());
}
