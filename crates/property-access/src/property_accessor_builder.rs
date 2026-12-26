//! Port of Symfony\Component\PropertyAccess\PropertyAccessorBuilder.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyAccessorBuilder.php

use std::fmt;
use std::sync::Arc;

use symfony_property_info::{PropertyReadInfoExtractor, PropertyWriteInfoExtractor};

use crate::PropertyAccessor;
use crate::cache::CachePool;
use crate::property_accessor::{
    self, DISALLOW_MAGIC_METHODS, DO_NOT_THROW, MAGIC_CALL, MAGIC_GET, MAGIC_SET,
    THROW_ON_INVALID_INDEX, THROW_ON_INVALID_PROPERTY_PATH,
};

/// A configurable builder to create a [`PropertyAccessor`].
#[derive(Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's flags, kept as its fields"
)]
pub struct PropertyAccessorBuilder {
    magic_methods: i64,
    throw_exception_on_invalid_index: bool,
    throw_exception_on_invalid_property_path: bool,
    wildcard_reads: bool,
    cache_item_pool: Option<Arc<dyn CachePool>>,
    read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
    write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
}

impl fmt::Debug for PropertyAccessorBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PropertyAccessorBuilder")
            .field("magic_methods", &self.magic_methods)
            .field(
                "throw_exception_on_invalid_index",
                &self.throw_exception_on_invalid_index,
            )
            .field(
                "throw_exception_on_invalid_property_path",
                &self.throw_exception_on_invalid_property_path,
            )
            .field("wildcard_reads", &self.wildcard_reads)
            .finish_non_exhaustive()
    }
}

impl Default for PropertyAccessorBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl PropertyAccessorBuilder {
    pub const fn new() -> Self {
        Self {
            magic_methods: MAGIC_GET | MAGIC_SET,
            throw_exception_on_invalid_index: false,
            throw_exception_on_invalid_property_path: true,
            wildcard_reads: false,
            cache_item_pool: None,
            read_info_extractor: None,
            write_info_extractor: None,
        }
    }

    /// `enableMagicMethods()`: enables the use of all magic methods.
    pub const fn enable_magic_methods(&mut self) -> &mut Self {
        self.magic_methods = MAGIC_GET | MAGIC_SET | MAGIC_CALL;
        self
    }

    /// `disableMagicMethods()`: disables the use of all magic methods.
    pub const fn disable_magic_methods(&mut self) -> &mut Self {
        self.magic_methods = DISALLOW_MAGIC_METHODS;
        self
    }

    /// `enableMagicCall()`.
    pub const fn enable_magic_call(&mut self) -> &mut Self {
        self.magic_methods |= MAGIC_CALL;
        self
    }

    /// `enableMagicGet()`.
    pub const fn enable_magic_get(&mut self) -> &mut Self {
        self.magic_methods |= MAGIC_GET;
        self
    }

    /// `enableMagicSet()`.
    pub const fn enable_magic_set(&mut self) -> &mut Self {
        self.magic_methods |= MAGIC_SET;
        self
    }

    /// `disableMagicCall()`.
    pub const fn disable_magic_call(&mut self) -> &mut Self {
        self.magic_methods &= !MAGIC_CALL;
        self
    }

    /// `disableMagicGet()`.
    pub const fn disable_magic_get(&mut self) -> &mut Self {
        self.magic_methods &= !MAGIC_GET;
        self
    }

    /// `disableMagicSet()`.
    pub const fn disable_magic_set(&mut self) -> &mut Self {
        self.magic_methods &= !MAGIC_SET;
        self
    }

    /// `isMagicCallEnabled()`.
    pub const fn is_magic_call_enabled(&self) -> bool {
        self.magic_methods & MAGIC_CALL != 0
    }

    /// `isMagicGetEnabled()`.
    pub const fn is_magic_get_enabled(&self) -> bool {
        self.magic_methods & MAGIC_GET != 0
    }

    /// `isMagicSetEnabled()`.
    pub const fn is_magic_set_enabled(&self) -> bool {
        self.magic_methods & MAGIC_SET != 0
    }

    /// `enableExceptionOnInvalidIndex()`: makes the accessor throw when it
    /// reads an index that does not exist.
    pub const fn enable_exception_on_invalid_index(&mut self) -> &mut Self {
        self.throw_exception_on_invalid_index = true;
        self
    }

    /// `disableExceptionOnInvalidIndex()`: reading an index that does not
    /// exist gives null.
    pub const fn disable_exception_on_invalid_index(&mut self) -> &mut Self {
        self.throw_exception_on_invalid_index = false;
        self
    }

    /// `isExceptionOnInvalidIndexEnabled()`.
    pub const fn is_exception_on_invalid_index_enabled(&self) -> bool {
        self.throw_exception_on_invalid_index
    }

    /// `enableExceptionOnInvalidPropertyPath()`: makes the accessor throw
    /// when it cannot read a property.
    pub const fn enable_exception_on_invalid_property_path(&mut self) -> &mut Self {
        self.throw_exception_on_invalid_property_path = true;
        self
    }

    /// `disableExceptionOnInvalidPropertyPath()`: reading a property that
    /// cannot be read gives null.
    pub const fn disable_exception_on_invalid_property_path(&mut self) -> &mut Self {
        self.throw_exception_on_invalid_property_path = false;
        self
    }

    /// `isExceptionOnInvalidPropertyPath()`.
    pub const fn is_exception_on_invalid_property_path(&self) -> bool {
        self.throw_exception_on_invalid_property_path
    }

    /// `enableWildcardReads()`: enables reading every element of a
    /// collection through a `[*]` wildcard. Then `[\*]` reads the literal
    /// `*` index, and writing through a path with a wildcard throws.
    pub const fn enable_wildcard_reads(&mut self) -> &mut Self {
        self.wildcard_reads = true;
        self
    }

    /// `disableWildcardReads()`: `[*]` reads the literal `*` index.
    pub const fn disable_wildcard_reads(&mut self) -> &mut Self {
        self.wildcard_reads = false;
        self
    }

    /// `isWildcardReadsEnabled()`.
    pub const fn is_wildcard_reads_enabled(&self) -> bool {
        self.wildcard_reads
    }

    /// `setCacheItemPool()`.
    pub fn set_cache_item_pool(
        &mut self,
        cache_item_pool: Option<Arc<dyn CachePool>>,
    ) -> &mut Self {
        self.cache_item_pool = cache_item_pool;
        self
    }

    /// `getCacheItemPool()`.
    pub fn get_cache_item_pool(&self) -> Option<&Arc<dyn CachePool>> {
        self.cache_item_pool.as_ref()
    }

    /// `setReadInfoExtractor()`.
    pub fn set_read_info_extractor(
        &mut self,
        read_info_extractor: Option<Arc<dyn PropertyReadInfoExtractor>>,
    ) -> &mut Self {
        self.read_info_extractor = read_info_extractor;
        self
    }

    /// `getReadInfoExtractor()`.
    pub fn get_read_info_extractor(&self) -> Option<&Arc<dyn PropertyReadInfoExtractor>> {
        self.read_info_extractor.as_ref()
    }

    /// `setWriteInfoExtractor()`.
    pub fn set_write_info_extractor(
        &mut self,
        write_info_extractor: Option<Arc<dyn PropertyWriteInfoExtractor>>,
    ) -> &mut Self {
        self.write_info_extractor = write_info_extractor;
        self
    }

    /// `getWriteInfoExtractor()`.
    pub fn get_write_info_extractor(&self) -> Option<&Arc<dyn PropertyWriteInfoExtractor>> {
        self.write_info_extractor.as_ref()
    }

    /// `getPropertyAccessor()`: builds and returns a new accessor.
    pub fn get_property_accessor(&self) -> PropertyAccessor {
        let mut throw = DO_NOT_THROW;
        if self.throw_exception_on_invalid_index {
            throw |= THROW_ON_INVALID_INDEX;
        }
        if self.throw_exception_on_invalid_property_path {
            throw |= THROW_ON_INVALID_PROPERTY_PATH;
        }
        property_accessor::PropertyAccessor::new(
            self.magic_methods,
            throw,
            self.cache_item_pool.clone(),
            self.read_info_extractor.clone(),
            self.write_info_extractor.clone(),
        )
        .with_wildcard_reads(self.wildcard_reads)
    }
}
