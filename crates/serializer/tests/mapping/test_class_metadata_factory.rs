//! TestClassMetadataFactory.php: the metadata the loaders' tests expect.
//!
//! Upstream: symfony/serializer Tests/Mapping/TestClassMetadataFactory.php

use symfony_serializer::mapping::{AttributeMetadata, ClassMetadata};

pub const ATTRIBUTES: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\";

/// `createXmlCLassMetadata()`.
pub fn create_xml_class_metadata() -> ClassMetadata {
    let mut expected = ClassMetadata::new(&format!("{ATTRIBUTES}GroupDummy"), None);

    let mut foo_attribute = AttributeMetadata::new("foo");
    foo_attribute.add_group("group1");
    foo_attribute.add_group("group2");
    expected.add_attribute_metadata(foo_attribute);

    let mut bar_attribute = AttributeMetadata::new("bar");
    bar_attribute.add_group("group2");
    expected.add_attribute_metadata(bar_attribute);

    expected
}
