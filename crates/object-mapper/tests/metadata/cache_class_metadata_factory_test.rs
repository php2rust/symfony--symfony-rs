//! Upstream: symfony/object-mapper Tests/Metadata/CacheClassMetadataFactoryTest.php

use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    CacheClassMetadataFactory, ClassMetadataFactoryInterface,
};
use symfony_cache::array_adapter::ArrayAdapter;

use super::{class_factory, counting_class_factory, pair};

#[test]
fn testAMissDelegatesOnceAndStoresASingleItemForThePair() -> Result<()> {
    let inner = counting_class_factory();
    let pool = ArrayAdapter::new();
    let factory = CacheClassMetadataFactory::new(Arc::clone(&inner) as _, Arc::new(pool.clone()));
    let (source, target) = pair();

    let metadata = factory.create(&source, &target)?;
    factory.create(&source, &target)?;

    assert_eq!(class_factory().create(&source, &target)?, metadata);
    assert_eq!(1, inner.calls());
    assert_eq!(1, pool.get_values(false).len());
    Ok(())
}

#[test]
fn testAHitDoesNotCallTheInnerFactory() -> Result<()> {
    let pool = Arc::new(ArrayAdapter::new());
    let (source, target) = pair();
    let expected = CacheClassMetadataFactory::new(counting_class_factory(), Arc::clone(&pool) as _)
        .create(&source, &target)?;

    let inner = counting_class_factory();
    let metadata =
        CacheClassMetadataFactory::new(Arc::clone(&inner) as _, pool).create(&source, &target)?;

    assert_eq!(expected, metadata);
    assert_eq!(0, inner.calls());
    Ok(())
}
