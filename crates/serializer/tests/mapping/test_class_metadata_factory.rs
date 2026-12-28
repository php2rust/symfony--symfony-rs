//! TestClassMetadataFactory.php: the metadata the loaders' tests expect.
//!
//! Upstream: symfony/serializer Tests/Mapping/TestClassMetadataFactory.php

use php2rs_rustfony_serializer::mapping::{AttributeMetadata, ClassMetadata};

pub const ATTRIBUTES: &str = "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes\\";

/// `createClassMetadata($namespace, $withParent, $withInterface)`.
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's parameters")]
pub fn create_class_metadata(
    namespace: &str,
    with_parent: bool,
    with_interface: bool,
) -> ClassMetadata {
    let mut expected = ClassMetadata::new(&format!("{namespace}\\GroupDummy"), None);

    let mut foo_attribute = AttributeMetadata::new("foo");
    foo_attribute.add_group("a");
    expected.add_attribute_metadata(foo_attribute);

    let mut bar = AttributeMetadata::new("bar");
    bar.add_group("b");
    bar.add_group("c");
    bar.add_group("name_converter");
    expected.add_attribute_metadata(bar);

    let mut quux_attribute = AttributeMetadata::new("quux");
    quux_attribute.add_group("d");
    expected.add_attribute_metadata(quux_attribute);

    let mut foo_bar = AttributeMetadata::new("fooBar");
    foo_bar.add_group("a");
    foo_bar.add_group("b");
    foo_bar.add_group("name_converter");
    expected.add_attribute_metadata(foo_bar);

    let mut symfony = AttributeMetadata::new("symfony");
    if with_interface {
        symfony.add_group("a");
        symfony.add_group("name_converter");
    }
    expected.add_attribute_metadata(symfony);

    let mut default = AttributeMetadata::new("default");
    default.add_group("Default");
    expected.add_attribute_metadata(default);

    let mut class_name = AttributeMetadata::new("className");
    class_name.add_group("GroupDummy");
    expected.add_attribute_metadata(class_name);

    if with_parent {
        let mut kevin = AttributeMetadata::new("kevin");
        kevin.add_group("a");
        expected.add_attribute_metadata(kevin);

        let mut coop_tilleuls = AttributeMetadata::new("coopTilleuls");
        coop_tilleuls.add_group("a");
        coop_tilleuls.add_group("b");
        expected.add_attribute_metadata(coop_tilleuls);
    }

    expected
}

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
