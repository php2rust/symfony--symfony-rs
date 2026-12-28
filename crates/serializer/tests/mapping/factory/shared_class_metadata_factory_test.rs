//! SharedClassMetadataFactoryTest.php at symfony/serializer.
//!
//! Upstream: symfony/serializer Tests/Mapping/Factory/SharedClassMetadataFactoryTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::{
    ClassMetadataFactoryInterface, SharedClassMetadataFactory,
};
use php2rs_rustfony_serializer::{ClassOrObject, Error, Result};

use crate::{declared, fixtures};

/// The mock of the decorated factory: a new `ClassMetadata` for `Dummy`,
/// an exception for another class.
#[derive(Default)]
struct DecoratedMock {
    get_calls: AtomicUsize,
    has_calls: AtomicUsize,
}

impl ClassMetadataFactoryInterface for DecoratedMock {
    fn get_metadata_for(&self, value: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        self.get_calls.fetch_add(1, Ordering::SeqCst);
        match value {
            ClassOrObject::Class(class) if class == declared::fixture("Dummy") => {
                Ok(Arc::new(ClassMetadata::new(class, None)))
            }
            ClassOrObject::Class("Not\\Exist") => Err(Error::invalid_argument("")),
            _ => panic!("an unexpected argument"),
        }
    }

    fn has_metadata_for(&self, value: ClassOrObject<'_>) -> bool {
        assert!(
            matches!(value, ClassOrObject::Class(class) if class == declared::fixture("Dummy"))
        );
        self.has_calls.fetch_add(1, Ordering::SeqCst);
        true
    }
}

fn factory(decorated: &Arc<DecoratedMock>, key: &str) -> SharedClassMetadataFactory {
    declared::declare();
    SharedClassMetadataFactory::new(decorated.clone(), key.to_owned())
}

#[test]
fn testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad() {
    let key = "testInstancesCreatedWithTheSameKeyShareTheMetadataTheyLoad";
    let decorated = Arc::new(DecoratedMock::default());
    let object = fixtures::new_dummy();
    let dummy = declared::fixture("Dummy");

    let metadata = factory(&decorated, key)
        .get_metadata_for(ClassOrObject::Class(&dummy))
        .unwrap();
    let of_object = factory(&decorated, key)
        .get_metadata_for(ClassOrObject::Object(&object))
        .unwrap();
    let of_absolute_name = factory(&decorated, key)
        .get_metadata_for(ClassOrObject::Class(&format!("\\{dummy}")))
        .unwrap();

    assert!(Arc::ptr_eq(&metadata, &of_object));
    assert!(Arc::ptr_eq(&metadata, &of_absolute_name));
    assert_eq!(1, decorated.get_calls.load(Ordering::SeqCst));
}

#[test]
fn testInstancesCreatedWithDifferentKeysDoNotShare() {
    let key = "testInstancesCreatedWithDifferentKeysDoNotShare";
    let decorated = Arc::new(DecoratedMock::default());
    let _ = fixtures::new_dummy();
    let dummy = declared::fixture("Dummy");

    let metadata = |key: String| {
        factory(&decorated, &key)
            .get_metadata_for(ClassOrObject::Class(&dummy))
            .unwrap()
    };

    assert!(!Arc::ptr_eq(
        &metadata(format!("{key}1")),
        &metadata(format!("{key}2"))
    ));
    assert_eq!(2, decorated.get_calls.load(Ordering::SeqCst));
}

#[test]
fn testAClassThatDoesNotExistReachesTheDecoratedFactoryEveryTime() {
    let key = "testAClassThatDoesNotExistReachesTheDecoratedFactoryEveryTime";
    let decorated = Arc::new(DecoratedMock::default());

    for _ in 0..2 {
        assert!(
            factory(&decorated, key)
                .get_metadata_for(ClassOrObject::Class("Not\\Exist"))
                .is_err()
        );
    }
    assert_eq!(2, decorated.get_calls.load(Ordering::SeqCst));
}

#[test]
fn testHasMetadataForIsDelegated() {
    let key = "testHasMetadataForIsDelegated";
    let decorated = Arc::new(DecoratedMock::default());
    let dummy = declared::fixture("Dummy");

    for _ in 0..2 {
        assert!(factory(&decorated, key).has_metadata_for(ClassOrObject::Class(&dummy)));
    }
    assert_eq!(2, decorated.has_calls.load(Ordering::SeqCst));
}
