//! Upstream: symfony/object-mapper Tests/Metadata/SharedClassMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    ClassMetadataFactoryInterface, SharedClassMetadataFactory,
};

use super::{class_factory, counting_class_factory, pair};
use crate::object_mapper_test::fx;

const KEY: &str = "SharedClassMetadataFactoryTest";

#[test]
fn testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad() -> Result<()> {
    let inner = counting_class_factory();
    let (source, target) = pair();
    let factory = || SharedClassMetadataFactory::new(Arc::clone(&inner) as _, KEY);

    let metadata = factory().create(&source, &target)?;

    assert_eq!(class_factory().create(&source, &target)?, metadata);
    let again = factory().create(&fx("A", &[]), &target)?;
    assert!(Arc::ptr_eq(&metadata, &again));
    assert_eq!(1, inner.calls());
    Ok(())
}

#[test]
fn testInstancesCreatedWithDifferentKeysDoNotShare() -> Result<()> {
    let inner = counting_class_factory();
    let (source, target) = pair();
    let factory =
        |key: &str| SharedClassMetadataFactory::new(Arc::clone(&inner) as _, format!("{KEY}{key}"));

    factory("1").create(&source, &target)?;
    factory("2").create(&source, &target)?;
    factory("2").create(&target, &source)?;

    assert_eq!(3, inner.calls());
    Ok(())
}
