//! Port of SharedMetadataFactoryTest.php. The mocks are a factory that
//! counts its calls; `__METHOD__` is the name of the test.
//!
//! Upstream: symfony/validator Tests/Mapping/Factory/SharedMetadataFactoryTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_validator::Error;
use php2rs_rustfony_validator::mapping::MetadataRef;
use php2rs_rustfony_validator::mapping::class_metadata::{ClassMetadata, SharedClassMetadata};
use php2rs_rustfony_validator::mapping::factory::{
    MetadataFactoryInterface, SharedMetadataFactory,
};

use crate::class_def::entity;
use crate::common::TestResult;

/// `createMock(MetadataFactoryInterface::class)`: new metadata of `Entity`
/// at each call, for the argument `expected`.
struct Decorated {
    expected: Value,
    metadata_calls: AtomicUsize,
    has_calls: AtomicUsize,
}

impl Decorated {
    fn new(expected: Value) -> Arc<Self> {
        Arc::new(Self {
            expected,
            metadata_calls: AtomicUsize::new(0),
            has_calls: AtomicUsize::new(0),
        })
    }
}

impl MetadataFactoryInterface for Decorated {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        assert!(value.identical(&self.expected));
        self.metadata_calls.fetch_add(1, Ordering::SeqCst);
        Ok(SharedClassMetadata::new(ClassMetadata::new(&class_name())))
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        assert!(value.identical(&self.expected));
        self.has_calls.fetch_add(1, Ordering::SeqCst);
        true
    }
}

/// `Entity::class`.
fn class_name() -> String {
    entity().info.name
}

fn same(a: &MetadataRef, b: &MetadataRef) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

#[test]
fn testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad() -> TestResult {
    let decorated = Decorated::new(Value::from(class_name()));
    let factory = || {
        SharedMetadataFactory::new(
            decorated.clone(),
            "testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad",
        )
    };

    let metadata = factory().get_metadata_for(&Value::from(class_name()))?;
    assert!(same(
        &metadata,
        &factory().get_metadata_for(&Value::from(class_name()))?
    ));
    assert!(same(
        &metadata,
        &factory().get_metadata_for(&entity().value(&[])?)?
    ));
    assert!(same(
        &metadata,
        &factory().get_metadata_for(&Value::from(format!("\\{}", class_name())))?
    ));
    assert_eq!(decorated.metadata_calls.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn testInstancesCreatedWithDifferentKeysDoNotShare() -> TestResult {
    let class = Value::from(class_name());
    let decorated = Decorated::new(class.clone());
    let key = "testInstancesCreatedWithDifferentKeysDoNotShare";

    let metadata = SharedMetadataFactory::new(decorated.clone(), format!("{key}1"))
        .get_metadata_for(&class)?;
    let other = SharedMetadataFactory::new(decorated.clone(), format!("{key}2"))
        .get_metadata_for(&class)?;

    assert!(!same(&metadata, &other));
    assert_eq!(decorated.metadata_calls.load(Ordering::SeqCst), 2);
    Ok(())
}

#[test]
fn testValuesThatAreNotClassesPassThrough() -> TestResult {
    let decorated = Decorated::new(Value::Int(123));
    let factory =
        || SharedMetadataFactory::new(decorated.clone(), "testValuesThatAreNotClassesPassThrough");

    let metadata = factory().get_metadata_for(&Value::Int(123))?;
    let other = factory().get_metadata_for(&Value::Int(123))?;

    assert!(!same(&metadata, &other));
    assert_eq!(decorated.metadata_calls.load(Ordering::SeqCst), 2);
    Ok(())
}

#[test]
fn testHasMetadataForIsDelegated() {
    let class = Value::from(class_name());
    let decorated = Decorated::new(class.clone());
    let factory = || SharedMetadataFactory::new(decorated.clone(), "testHasMetadataForIsDelegated");

    assert!(factory().has_metadata_for(&class));
    assert!(factory().has_metadata_for(&class));
    assert_eq!(decorated.has_calls.load(Ordering::SeqCst), 2);
}
