//! Upstream: symfony/serializer Tests/Mapping/Factory/ClassMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_serializer::ClassOrObject;
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::{AttributeLoader, LoaderChain};

use crate::declared;
use crate::mapping::test_class_metadata_factory::create_class_metadata;

fn attributes(name: &str) -> String {
    declared::declare();
    declared::fixture(&format!("Attributes\\{name}"))
}

#[test]
fn testInterface() {
    let class_metadata = ClassMetadataFactory::new(Arc::new(LoaderChain::new(Vec::new())));
    let _: &dyn ClassMetadataFactoryInterface = &class_metadata;
}

#[test]
fn testGetMetadataFor() {
    let factory = ClassMetadataFactory::new(Arc::new(AttributeLoader::default()));
    let class = attributes("GroupDummy");
    let class_metadata = factory
        .get_metadata_for(ClassOrObject::Class(&class))
        .unwrap();

    assert_eq!(
        create_class_metadata(
            "Symfony\\Component\\Serializer\\Tests\\Fixtures\\Attributes",
            true,
            true
        ),
        *class_metadata
    );
}

#[test]
fn testHasMetadataFor() {
    let factory = ClassMetadataFactory::new(Arc::new(AttributeLoader::default()));
    assert!(factory.has_metadata_for(ClassOrObject::Class(&attributes("GroupDummy"))));
    assert!(factory.has_metadata_for(ClassOrObject::Class(&attributes("GroupDummyParent"))));
    assert!(factory.has_metadata_for(ClassOrObject::Class(&attributes("GroupDummyInterface"))));
    assert!(!factory.has_metadata_for(ClassOrObject::Class("Dunglas\\Entity")));
}
