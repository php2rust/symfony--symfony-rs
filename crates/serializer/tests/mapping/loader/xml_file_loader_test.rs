//! XmlFileLoaderTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Mapping/Loader/XmlFileLoaderTest.php

use php2rs_rustfony_serializer::mapping::loader::{LoaderInterface, XmlFileLoader};
use php2rs_rustfony_serializer::mapping::{
    AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata,
};

use super::context_mapping::{assert_loaded_contexts, assert_name, assert_path};
use crate::declared;
use crate::mapping::test_class_metadata_factory::{ATTRIBUTES, create_xml_class_metadata};

/// `setUp()`: the loader of `serialization.xml`.
fn loader() -> XmlFileLoader {
    let file = declared::upstream_tests().join("Fixtures/serialization.xml");
    XmlFileLoader::new(file.display().to_string()).unwrap()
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

/// `assertEquals($path, $attribute->getSerializedPath())`: the path as a
/// string.
fn serialized_path(class_metadata: &ClassMetadata, attribute: &str) -> Option<String> {
    class_metadata
        .attribute(attribute)
        .unwrap()
        .get_serialized_path()
        .map(ToString::to_string)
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
        Some("[one][two]".to_owned()),
        serialized_path(&class_metadata, "three")
    );
    assert_eq!(
        Some("[three][four]".to_owned()),
        serialized_path(&class_metadata, "seven")
    );
    assert_path("[five][six]", &class_metadata, "eleven", None);
    assert_path("[six][five]", &class_metadata, "eleven", Some("a"));
}

#[test]
fn testSerializedPathInConstructor() {
    let class_metadata = load("SerializedPathInConstructorDummy");
    assert_eq!(
        Some("[one][two]".to_owned()),
        serialized_path(&class_metadata, "three")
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
            Some("second".to_owned()),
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
    assert!(!class_metadata.attribute("notIgnored").unwrap().is_ignored());
}

#[test]
fn testLoadContexts() {
    assert_loaded_contexts(&loader());
}
