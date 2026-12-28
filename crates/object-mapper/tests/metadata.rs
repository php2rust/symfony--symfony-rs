//! The tests of the metadata factories.
//!
//! Upstream: none

mod cache_class_metadata_factory_test;
mod cache_property_metadata_factory_test;
mod cache_property_name_collection_factory_test;
mod enum_mapping_metadata_factory_test;
mod metadata_export_test;
mod reflection_class_metadata_factory_test;
mod reflection_property_metadata_factory_test;
mod reflection_property_name_collection_factory_test;
mod shared_class_metadata_factory_test;
mod shared_property_metadata_factory_test;
mod shared_property_name_collection_factory_test;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::Object;
use php2rs_rustfony_object_mapper::exception::Result;
use php2rs_rustfony_object_mapper::metadata::{
    ClassMetadata, ClassMetadataFactoryInterface, PropertyMetadata,
    PropertyMetadataFactoryInterface, PropertyNameCollectionFactoryInterface,
    ReflectionClassMetadataFactory, ReflectionObjectMapperMetadataFactory,
    ReflectionPropertyMetadataFactory, ReflectionPropertyNameCollectionFactory,
};
use php2rs_rustfony_object_mapper::php;

use crate::declared::{declare, fixture, new};

/// `(new \ReflectionClass($class))->newInstanceWithoutConstructor()` of a
/// fixture.
fn without_constructor(class: &str) -> Object {
    declare();
    php::new_instance_without_constructor(&fixture(class)).expect("an instance")
}

/// `createPair()`.
fn pair() -> (Object, Object) {
    (new(&fixture("A"), &[]), without_constructor("B"))
}

/// `new ReflectionClassMetadataFactory(new ReflectionObjectMapperMetadataFactory())`.
fn class_factory() -> ReflectionClassMetadataFactory {
    ReflectionClassMetadataFactory::new(Arc::new(ReflectionObjectMapperMetadataFactory::new()))
}

/// `createReflectionFactory()`.
fn property_factory() -> ReflectionPropertyMetadataFactory {
    ReflectionPropertyMetadataFactory::new(
        Arc::new(ReflectionObjectMapperMetadataFactory::new()),
        Arc::new(class_factory()),
    )
}

/// `createCountingFactory()`: counts the calls of the factory it holds.
struct Counting<T> {
    calls: AtomicUsize,
    inner: T,
}

impl<T> Counting<T> {
    fn new(inner: T) -> Arc<Self> {
        Arc::new(Self {
            calls: AtomicUsize::new(0),
            inner,
        })
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }

    fn count(&self) -> &T {
        self.calls.fetch_add(1, Ordering::Relaxed);
        &self.inner
    }
}

fn counting_class_factory() -> Arc<Counting<ReflectionClassMetadataFactory>> {
    Counting::new(class_factory())
}

fn counting_property_factory() -> Arc<Counting<ReflectionPropertyMetadataFactory>> {
    Counting::new(property_factory())
}

fn counting_names_factory() -> Arc<Counting<ReflectionPropertyNameCollectionFactory>> {
    Counting::new(ReflectionPropertyNameCollectionFactory::new())
}

impl<T: ClassMetadataFactoryInterface> ClassMetadataFactoryInterface for Counting<T> {
    fn create(&self, source: &Object, target: &Object) -> Result<Arc<ClassMetadata>> {
        self.count().create(source, target)
    }
}

impl<T: PropertyMetadataFactoryInterface> PropertyMetadataFactoryInterface for Counting<T> {
    fn create(
        &self,
        source: &Object,
        target: &Object,
        property: &str,
    ) -> Result<Arc<PropertyMetadata>> {
        self.count().create(source, target, property)
    }
}

impl<T: PropertyNameCollectionFactoryInterface> PropertyNameCollectionFactoryInterface
    for Counting<T>
{
    fn create(&self, object: &Object) -> Result<Arc<Vec<String>>> {
        self.count().create(object)
    }
}
