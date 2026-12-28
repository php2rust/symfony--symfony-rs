//! CacheMetadataFactoryTest.php at symfony/serializer. The PHPUnit mock of
//! `ClassMetadataFactoryInterface` is [`DecoratedMock`]: it answers the
//! configured metadata and counts its calls (`expects($this->once())`).
//!
//! Upstream: symfony/serializer Tests/Mapping/Factory/CacheMetadataFactoryTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_rustfony_serializer::mapping::ClassMetadata;
use php2rs_rustfony_serializer::mapping::factory::{
    CacheClassMetadataFactory, ClassMetadataFactory, ClassMetadataFactoryInterface,
};
use php2rs_rustfony_serializer::mapping::loader::AttributeLoader;
use php2rs_rustfony_serializer::php::attribute::ClassAttributes;
use php2rs_rustfony_serializer::{ClassOrObject, Result};
use symfony_cache::ArrayAdapter;

use crate::declared;

const FILE: &str =
    "/work/upstream/symfony/serializer/Tests/Mapping/Factory/CacheMetadataFactoryTest.php";

#[derive(Default)]
struct DecoratedMock {
    metadata: Option<Arc<ClassMetadata>>,
    has: bool,
    get_calls: AtomicUsize,
    has_calls: AtomicUsize,
}

impl ClassMetadataFactoryInterface for DecoratedMock {
    fn get_metadata_for(&self, _: ClassOrObject<'_>) -> Result<Arc<ClassMetadata>> {
        self.get_calls.fetch_add(1, Ordering::SeqCst);
        Ok(self.metadata.clone().expect("a configured return value"))
    }

    fn has_metadata_for(&self, _: ClassOrObject<'_>) -> bool {
        self.has_calls.fetch_add(1, Ordering::SeqCst);
        self.has
    }
}

fn dummy() -> String {
    declared::declare();
    // declares the Rust `Dummy`
    let _ = crate::fixtures::new_dummy();
    declared::fixture("Dummy")
}

fn pool() -> Arc<ArrayAdapter> {
    Arc::new(ArrayAdapter::default())
}

#[test]
fn testGetMetadataFor() {
    let metadata = ClassMetadata::new(&dummy(), None);
    let decorated = Arc::new(DecoratedMock {
        metadata: Some(Arc::new(metadata.clone())),
        ..DecoratedMock::default()
    });

    let factory = CacheClassMetadataFactory::new(decorated.clone(), pool());

    let class = dummy();
    assert_eq!(
        metadata,
        *factory
            .get_metadata_for(ClassOrObject::Class(&class))
            .unwrap()
    );
    // The second call should retrieve the value from the cache
    assert_eq!(
        metadata,
        *factory
            .get_metadata_for(ClassOrObject::Class(&class))
            .unwrap()
    );
    assert_eq!(1, decorated.get_calls.load(Ordering::SeqCst));
}

#[test]
fn testHasMetadataFor() {
    let decorated = Arc::new(DecoratedMock {
        has: true,
        ..DecoratedMock::default()
    });

    let factory = CacheClassMetadataFactory::new(decorated.clone(), pool());

    assert!(factory.has_metadata_for(ClassOrObject::Class(&dummy())));
    assert_eq!(1, decorated.has_calls.load(Ordering::SeqCst));
}

#[test]
fn testInvalidClassThrowsException() {
    let factory = CacheClassMetadataFactory::new(
        Arc::new(ClassMetadataFactory::new(Arc::new(
            AttributeLoader::default(),
        ))),
        pool(),
    );

    let error = factory
        .get_metadata_for(ClassOrObject::Class("Not\\Exist"))
        .unwrap_err();
    assert!(error.is_a("Symfony\\Component\\Serializer\\Exception\\InvalidArgumentException"));
}

#[test]
fn testAnonymousClass() {
    let name = declared::anonymous(FILE, 72);
    if !php2rs_rustfony_serializer::php::class_exists(&name) {
        declared::define(ClassInfo::new(&name), &[], ClassAttributes::default());
    }
    let anonymous_object = declared::new(&name, &[]);

    let metadata = ClassMetadata::new(&name, None);
    let decorated = Arc::new(DecoratedMock {
        metadata: Some(Arc::new(metadata.clone())),
        ..DecoratedMock::default()
    });

    let factory = CacheClassMetadataFactory::new(decorated.clone(), pool());
    assert_eq!(
        metadata,
        *factory
            .get_metadata_for(ClassOrObject::Object(&anonymous_object))
            .unwrap()
    );
    assert_eq!(1, decorated.get_calls.load(Ordering::SeqCst));
}
