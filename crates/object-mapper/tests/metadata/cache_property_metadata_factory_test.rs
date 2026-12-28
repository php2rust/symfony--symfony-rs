//! Upstream: symfony/object-mapper Tests/Metadata/CachePropertyMetadataFactoryTest.php

use std::collections::HashSet;
use std::sync::Arc;

use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    CachePropertyMetadataFactory, PropertyMetadataFactoryInterface,
    PropertyNameCollectionFactoryInterface, ReflectionPropertyNameCollectionFactory,
};
use symfony_cache::array_adapter::ArrayAdapter;

use super::{counting_property_factory, pair, property_factory};

fn cache(
    inner: Arc<dyn PropertyMetadataFactoryInterface>,
    pool: &ArrayAdapter,
) -> CachePropertyMetadataFactory {
    CachePropertyMetadataFactory::new(
        inner,
        Arc::new(pool.clone()),
        Arc::new(ReflectionPropertyNameCollectionFactory::new()),
    )
}

/// `propertyNamesOfThePair()`.
fn property_names_of_the_pair() -> Result<HashSet<String>> {
    let names = ReflectionPropertyNameCollectionFactory::new();
    let (source, target) = pair();
    let mut all: HashSet<String> = names.create(&source)?.iter().cloned().collect();
    all.extend(names.create(&target)?.iter().cloned());
    Ok(all)
}

#[test]
fn testAMissResolvesEveryPropertyOfBothClassesOnceAndStoresASingleItemForThePair() -> Result<()> {
    let inner = counting_property_factory();
    let pool = ArrayAdapter::new();
    let factory = cache(Arc::clone(&inner) as _, &pool);
    let (source, target) = pair();

    let metadata = factory.create(&source, &target, "foo")?;
    factory.create(&source, &target, "baz")?;
    factory.create(&source, &target, "id")?;

    assert_eq!(
        property_factory().create(&source, &target, "foo")?,
        metadata
    );
    assert_eq!(property_names_of_the_pair()?.len(), inner.calls());
    assert_eq!(1, pool.get_values(false).len());
    Ok(())
}

#[test]
fn testAHitDoesNotCallTheInnerFactory() -> Result<()> {
    let pool = ArrayAdapter::new();
    let (source, target) = pair();
    let expected = cache(counting_property_factory(), &pool).create(&source, &target, "foo")?;

    let inner = counting_property_factory();
    let factory = cache(Arc::clone(&inner) as _, &pool);

    assert_eq!(expected, factory.create(&source, &target, "foo")?);
    assert_eq!(
        property_factory().create(&source, &target, "id")?,
        factory.create(&source, &target, "id")?
    );
    assert_eq!(0, inner.calls());
    Ok(())
}

#[test]
fn testAPropertyDeclaredByNeitherClassFallsBackToTheInnerFactoryWithoutGrowingThePool() -> Result<()>
{
    let inner = counting_property_factory();
    let pool = ArrayAdapter::new();
    let factory = cache(Arc::clone(&inner) as _, &pool);
    let (source, target) = pair();

    factory.create(&source, &target, "foo")?;
    let calls = inner.calls();
    let metadata = factory.create(&source, &target, "undeclared")?;
    factory.create(&source, &target, "undeclared")?;

    assert_eq!(
        property_factory().create(&source, &target, "undeclared")?,
        metadata
    );
    assert_eq!(calls + 1, inner.calls());
    assert_eq!(1, pool.get_values(false).len());
    Ok(())
}
