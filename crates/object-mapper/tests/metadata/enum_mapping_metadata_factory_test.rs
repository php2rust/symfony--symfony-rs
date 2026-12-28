//! Upstream: symfony/object-mapper Tests/Metadata/EnumMappingMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    EnumMappingMetadataFactory, ObjectMapperMetadataFactoryInterface,
    ReflectionObjectMapperMetadataFactory, ReverseClassObjectMapperMetadataFactory,
};
use php2rs_rustfony_object_mapper::transform::map_enum;

use crate::declared::fixture;
use crate::object_mapper_test::fx;

#[test]
fn testEnumConversionKeepsTheOtherArgumentsOfTheMapping() -> Result<()> {
    let source_class = fixture("EnumMapping\\StatusSource");
    let target_class = fixture("EnumMapping\\StatusLabelTarget");
    let factory =
        EnumMappingMetadataFactory::new(Arc::new(ReverseClassObjectMapperMetadataFactory::new(
            Arc::new(ReflectionObjectMapperMetadataFactory::new()),
            vec![(source_class.clone(), vec![target_class.clone()])],
        )));

    let mut context = PhpArray::new();
    context.insert("source", source_class.as_str().into());
    context.insert("target", target_class.as_str().into());
    let mappings = factory.create(
        &fx("EnumMapping\\StatusSource", &[]),
        Some("status"),
        &context,
    )?;

    assert_eq!(1, mappings.len());
    assert_eq!(Some("label"), mappings[0].target.as_deref());
    assert_eq!(Some("status"), mappings[0].source.as_deref());
    assert_eq!(
        Some(target_class.as_str()),
        mappings[0].target_class.as_deref()
    );
    let transform = mappings[0].transform.as_object().expect("an object");
    assert_eq!(map_enum::CLASS, transform.class());
    Ok(())
}
