//! `PropertyAccessorBuilderTest.php` at symfony/property-access. Names and
//! assertions are PHPUnit's: `assertSame($builder, $builder->enable…())`
//! compares addresses, and `assertSame` on the pool and extractors
//! compares the shared handles.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessorBuilderTest.php

use std::ptr;
use std::sync::Arc;

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_rustfony_property_access::PropertyAccessorBuilder;
use php2rs_rustfony_property_access::cache::CachePool;
use symfony_cache::ArrayAdapter;
use symfony_property_info::{
    Context, PropertyReadInfo, PropertyReadInfoExtractor, PropertyWriteInfo,
    PropertyWriteInfoExtractor,
};
use symfony_type_info::Exception;

/// `createStub(PropertyReadInfoExtractorInterface::class)` and the write
/// one: every method returns null.
#[derive(Debug)]
struct Stub;

impl PropertyReadInfoExtractor for Stub {
    fn get_read_info(
        &self,
        _: &ClassInfo,
        _: &str,
        _: &Context,
    ) -> Result<Option<PropertyReadInfo>, Exception> {
        Ok(None)
    }
}

impl PropertyWriteInfoExtractor for Stub {
    fn get_write_info(
        &self,
        _: &ClassInfo,
        _: &str,
        _: &Context,
    ) -> Result<Option<PropertyWriteInfo>, Exception> {
        Ok(None)
    }
}

fn set_up() -> PropertyAccessorBuilder {
    PropertyAccessorBuilder::new()
}

#[test]
fn testEnableMagicGet() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.enable_magic_get()));
    assert!(builder.is_magic_get_enabled());
}

#[test]
fn testDisableMagicGet() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.disable_magic_get()));
    assert!(!builder.disable_magic_get().is_magic_get_enabled());
}

#[test]
fn testWildcardReadsAreDisabledByDefault() {
    assert!(!set_up().is_wildcard_reads_enabled());
}

#[test]
fn testEnableWildcardReads() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.enable_wildcard_reads()));
    assert!(builder.is_wildcard_reads_enabled());
}

#[test]
fn testDisableWildcardReads() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(
        address,
        builder.enable_wildcard_reads().disable_wildcard_reads()
    ));
    assert!(!builder.is_wildcard_reads_enabled());
}

#[test]
fn testEnableMagicSet() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.enable_magic_set()));
    assert!(builder.is_magic_set_enabled());
}

#[test]
fn testDisableMagicSet() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.disable_magic_set()));
    assert!(!builder.disable_magic_set().is_magic_set_enabled());
}

#[test]
fn testEnableMagicCall() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.enable_magic_call()));
    assert!(builder.is_magic_call_enabled());
}

#[test]
fn testDisableMagicCall() {
    let mut builder = set_up();
    let address: *const PropertyAccessorBuilder = &raw const builder;
    assert!(ptr::eq(address, builder.disable_magic_call()));
    assert!(!builder.is_magic_call_enabled());
}

#[test]
fn testTogglingMagicGet() {
    let mut builder = set_up();
    assert!(builder.is_magic_get_enabled());
    assert!(!builder.disable_magic_get().is_magic_get_enabled());
    assert!(builder.enable_magic_get().is_magic_get_enabled());
}

#[test]
fn testTogglingMagicSet() {
    let mut builder = set_up();
    assert!(builder.is_magic_set_enabled());
    assert!(!builder.disable_magic_set().is_magic_set_enabled());
    assert!(builder.enable_magic_set().is_magic_set_enabled());
}

#[test]
fn testTogglingMagicCall() {
    let mut builder = set_up();
    assert!(!builder.is_magic_call_enabled());
    assert!(builder.enable_magic_call().is_magic_call_enabled());
    assert!(!builder.disable_magic_call().is_magic_call_enabled());
}

#[test]
fn testGetPropertyAccessor() {
    let mut builder = set_up();
    // The return type is PropertyAccessor (assertInstanceOf).
    let _ = builder.get_property_accessor();
    let _ = builder.enable_magic_call().get_property_accessor();
}

#[test]
fn testUseCache() {
    let mut builder = set_up();
    let cache_item_pool: Arc<dyn CachePool> = Arc::new(ArrayAdapter::new());
    builder.set_cache_item_pool(Some(cache_item_pool.clone()));
    assert!(Arc::ptr_eq(
        &cache_item_pool,
        builder.get_cache_item_pool().unwrap()
    ));
    let _ = builder.get_property_accessor();
}

#[test]
fn testUseReadInfoExtractor() {
    let mut builder = set_up();
    let read_info_extractor: Arc<dyn PropertyReadInfoExtractor> = Arc::new(Stub);

    builder.set_read_info_extractor(Some(read_info_extractor.clone()));

    assert!(Arc::ptr_eq(
        &read_info_extractor,
        builder.get_read_info_extractor().unwrap()
    ));
    let _ = builder.get_property_accessor();
}

#[test]
fn testUseWriteInfoExtractor() {
    let mut builder = set_up();
    let write_info_extractor: Arc<dyn PropertyWriteInfoExtractor> = Arc::new(Stub);

    builder.set_write_info_extractor(Some(write_info_extractor.clone()));

    assert!(Arc::ptr_eq(
        &write_info_extractor,
        builder.get_write_info_extractor().unwrap()
    ));
    let _ = builder.get_property_accessor();
}
