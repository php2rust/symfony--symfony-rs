//! Upstream: symfony/object-mapper Tests/Metadata/SharedPropertyNameCollectionFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    PropertyNameCollectionFactoryInterface, ReflectionPropertyNameCollectionFactory,
    SharedPropertyNameCollectionFactory,
};

use super::{counting_names_factory, without_constructor};
use crate::object_mapper_test::fx;

const KEY: &str = "SharedPropertyNameCollectionFactoryTest";

#[test]
fn testInstancesCreatedWithTheSameKeyShareThePropertyNamesTheyLoad() -> Result<()> {
    let inner = counting_names_factory();
    let factory = || SharedPropertyNameCollectionFactory::new(Arc::clone(&inner) as _, KEY);

    let names = factory().create(&fx("A", &[]))?;

    assert_eq!(
        ReflectionPropertyNameCollectionFactory::new().create(&fx("A", &[]))?,
        names
    );
    assert!(Arc::ptr_eq(&names, &factory().create(&fx("A", &[]))?));
    assert_eq!(1, inner.calls());
    Ok(())
}

#[test]
fn testInstancesCreatedWithDifferentKeysDoNotShare() -> Result<()> {
    let inner = counting_names_factory();
    let factory = |key: &str| {
        SharedPropertyNameCollectionFactory::new(Arc::clone(&inner) as _, format!("{KEY}{key}"))
    };

    factory("1").create(&fx("A", &[]))?;
    factory("2").create(&fx("A", &[]))?;
    factory("2").create(&without_constructor("B"))?;

    assert_eq!(3, inner.calls());
    Ok(())
}
