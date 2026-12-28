//! ClassMetadataTest.php at symfony/serializer.
//!
//! `testInterface` (no `ClassMetadataInterface` trait) stays pending.
//!
//! Upstream: symfony/serializer Tests/Mapping/ClassMetadataTest.php

use php2rs_rustfony_serializer::mapping::serialization::{
    serialize_class_metadata, unserialize_class_metadata,
};
use php2rs_rustfony_serializer::mapping::{
    AttributeMetadata, ClassDiscriminatorMapping, ClassMetadata, ClassMetadataInterface,
};

use super::groups;

#[test]
fn testInterface() {
    let class_metadata = ClassMetadata::new("name", None);
    let _: &dyn ClassMetadataInterface = &class_metadata;
}

#[test]
fn testAttributeMetadata() {
    let mut class_metadata = ClassMetadata::new("c", None);

    let a1 = AttributeMetadata::new("a1");
    let a2 = AttributeMetadata::new("a2");

    class_metadata.add_attribute_metadata(a1.clone());
    class_metadata.add_attribute_metadata(a2.clone());

    assert_eq!(class_metadata.get_attributes_metadata(), [a1, a2]);
}

#[test]
fn testMerge() {
    let mut class_metadata_1 = ClassMetadata::new("c1", None);
    let mut class_metadata_2 = ClassMetadata::new("c2", None);

    let mut ac1 = AttributeMetadata::new("a1");
    ac1.add_group("a");
    ac1.add_group("b");
    let mut ac2 = AttributeMetadata::new("a1");
    ac2.add_group("b");
    ac2.add_group("c");

    class_metadata_1.add_attribute_metadata(ac1);
    class_metadata_2.add_attribute_metadata(ac2);

    class_metadata_1.merge(&class_metadata_2);

    // PHP shares `$ac1` with the class metadata; here it is read back.
    let ac1 = class_metadata_1.attribute("a1").unwrap();
    assert_eq!(ac1.get_groups(), groups(&["a", "b", "c"]));
    assert_eq!(
        class_metadata_1.get_attributes_metadata(),
        std::slice::from_ref(ac1)
    );
}

#[test]
fn testSerialize() {
    let mut class_metadata = ClassMetadata::new("a", None);

    let a1 = AttributeMetadata::new("b1");
    let a2 = AttributeMetadata::new("b2");

    class_metadata.add_attribute_metadata(a1);
    class_metadata.add_attribute_metadata(a2);

    let serialized = serialize_class_metadata(&class_metadata);
    assert_eq!(
        class_metadata,
        unserialize_class_metadata(serialized.as_bytes()).unwrap()
    );
}

/// The bytes PHP 8.4's `serialize()` writes for this metadata (recorded
/// with `php:8.4.27-cli-bookworm`; `~` stands for the NUL bytes of the
/// private property names).
#[test]
fn serialized_form_is_php_s() {
    let mut attribute = AttributeMetadata::new("attribute");
    attribute.add_group("a");
    attribute.set_max_depth(Some(3));
    attribute.set_serialized_name(Some("s".to_owned()));
    let mut class_metadata = ClassMetadata::new(
        "a",
        Some(ClassDiscriminatorMapping::new(
            "type",
            vec![("t".to_owned(), "stdClass".to_owned())],
            Some("t".to_owned()),
        )),
    );
    class_metadata.add_attribute_metadata(attribute);

    let expected = concat!(
        r#"O:50:"Symfony\Component\Serializer\Mapping\ClassMetadata":3:{s:4:"name";s:1:"a";"#,
        r#"s:18:"attributesMetadata";a:1:{s:9:"attribute";"#,
        r#"O:54:"Symfony\Component\Serializer\Mapping\AttributeMetadata":8:{s:4:"name";s:9:"attribute";"#,
        r#"s:6:"groups";a:1:{i:0;s:1:"a";}s:8:"maxDepth";i:3;s:15:"serializedNames";a:1:{s:1:"*";s:1:"s";}"#,
        r#"s:15:"serializedPaths";a:0:{}s:6:"ignore";b:0;s:21:"normalizationContexts";a:0:{}"#,
        r#"s:23:"denormalizationContexts";a:0:{}}}s:25:"classDiscriminatorMapping";"#,
        r#"O:62:"Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping":3:{"#,
        r#"s:76:"~Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping~typeProperty";s:4:"type";"#,
        r#"s:76:"~Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping~typesMapping";a:1:{s:1:"t";s:8:"stdClass";}"#,
        r#"s:75:"~Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping~defaultType";s:1:"t";}}"#,
    );
    let serialized = serialize_class_metadata(&class_metadata);
    assert_eq!(
        expected,
        String::from_utf8_lossy(serialized.as_bytes()).replace('\0', "~")
    );
    assert_eq!(
        class_metadata,
        unserialize_class_metadata(serialized.as_bytes()).unwrap()
    );
}

#[test]
fn testMergeLeavesTheMergedMetadataUntouched() {
    let metadata = |class: &str, group: &str| {
        let mut attribute = AttributeMetadata::new("a1");
        attribute.add_group(group);
        let mut metadata = ClassMetadata::new(class, None);
        metadata.add_attribute_metadata(attribute);
        metadata
    };
    let groups_of =
        |metadata: &ClassMetadata| metadata.attribute("a1").unwrap().get_groups().to_vec();
    let parent = metadata("parent", "a");
    let interface = metadata("interface", "b");

    let mut child = ClassMetadata::new("child", None);
    child.merge(&parent);
    child.merge(&interface);

    let mut sibling = ClassMetadata::new("sibling", None);
    sibling.merge(&parent);

    assert_eq!(groups(&["a", "b"]), groups_of(&child));
    assert_eq!(groups(&["a"]), groups_of(&parent));
    assert_eq!(groups(&["a"]), groups_of(&sibling));
}
