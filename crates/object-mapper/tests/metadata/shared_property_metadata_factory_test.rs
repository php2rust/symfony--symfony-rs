//! Upstream: symfony/object-mapper Tests/Metadata/SharedPropertyMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    PropertyMetadataFactoryInterface, SharedPropertyMetadataFactory,
};

use super::{counting_property_factory, pair, property_factory};
use crate::object_mapper_test::fx;

const KEY: &str = "SharedPropertyMetadataFactoryTest";

#[test]
fn testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad() -> Result<()> {
    let inner = counting_property_factory();
    let (source, target) = pair();
    let factory = || SharedPropertyMetadataFactory::new(Arc::clone(&inner) as _, KEY);

    let metadata = factory().create(&source, &target, "foo")?;

    assert_eq!(
        property_factory().create(&source, &target, "foo")?,
        metadata
    );
    let again = factory().create(&fx("A", &[]), &target, "foo")?;
    assert!(Arc::ptr_eq(&metadata, &again));
    assert_eq!(1, inner.calls());
    Ok(())
}

#[test]
fn testInstancesCreatedWithDifferentKeysDoNotShare() -> Result<()> {
    let inner = counting_property_factory();
    let (source, target) = pair();
    let factory = |key: &str| {
        SharedPropertyMetadataFactory::new(Arc::clone(&inner) as _, format!("{KEY}{key}"))
    };

    factory("1").create(&source, &target, "foo")?;
    factory("2").create(&source, &target, "foo")?;
    factory("2").create(&source, &target, "baz")?;

    assert_eq!(3, inner.calls());
    Ok(())
}
