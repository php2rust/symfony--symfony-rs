//! Upstream: symfony/object-mapper Tests/Metadata/CachePropertyNameCollectionFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    CachePropertyNameCollectionFactory, PropertyNameCollectionFactoryInterface,
    ReflectionPropertyNameCollectionFactory,
};
use symfony_cache::array_adapter::ArrayAdapter;

use super::counting_names_factory;
use crate::object_mapper_test::fx;

#[test]
fn testAMissDelegatesOnceAndStoresASingleItemForTheClass() -> Result<()> {
    let inner = counting_names_factory();
    let pool = ArrayAdapter::new();
    let factory =
        CachePropertyNameCollectionFactory::new(Arc::clone(&inner) as _, Arc::new(pool.clone()));

    let names = factory.create(&fx("A", &[]))?;
    factory.create(&fx("A", &[]))?;

    assert_eq!(
        ReflectionPropertyNameCollectionFactory::new().create(&fx("A", &[]))?,
        names
    );
    assert_eq!(1, inner.calls());
    assert_eq!(1, pool.get_values(false).len());
    Ok(())
}

#[test]
fn testAHitDoesNotCallTheInnerFactory() -> Result<()> {
    let pool = Arc::new(ArrayAdapter::new());
    let expected =
        CachePropertyNameCollectionFactory::new(counting_names_factory(), Arc::clone(&pool) as _)
            .create(&fx("A", &[]))?;

    let inner = counting_names_factory();
    let names = CachePropertyNameCollectionFactory::new(Arc::clone(&inner) as _, pool)
        .create(&fx("A", &[]))?;

    assert_eq!(expected, names);
    assert_eq!(0, inner.calls());
    Ok(())
}
