//! ClassMetadataTest.php at symfony/serializer.
//!
//! `testInterface` (no `ClassMetadataInterface` trait) and `testSerialize`
//! (PHP `serialize()` of the metadata, for the metadata cache, which is
//! not ported) stay pending.
//!
//! Upstream: symfony/serializer Tests/Mapping/ClassMetadataTest.php

use symfony_serializer::mapping::{AttributeMetadata, ClassMetadata};

use super::groups;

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
