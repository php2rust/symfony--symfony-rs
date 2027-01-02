//! `NullAdapter`: a pool that stores nothing. Every lookup is a miss,
//! every write succeeds, and its items can be tagged.
//!
//! Upstream: symfony/cache Adapter/NullAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::{CacheItemPoolInterface, Throwable};
use symfony_cache_contracts::{
    CacheInterface, Callback, NamespacedPoolInterface, TagAwareCacheInterface,
};

use crate::adapter::{AdapterInterface, TagAwareAdapterInterface};
use crate::cache_item::CacheItem;

/// `Symfony\Component\Cache\Adapter\NullAdapter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullAdapter;

impl NullAdapter {
    /// `NullAdapter::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Cache\\Adapter\\NullAdapter";

    pub const fn new() -> Self {
        Self
    }

    /// The `$createCacheItem` closure: a taggable miss.
    fn create_cache_item(key: &[u8]) -> CacheItem {
        CacheItem {
            key: key.to_vec(),
            is_taggable: true,
            is_hit: false,
            ..CacheItem::default()
        }
    }
}

impl CacheItemPoolInterface for NullAdapter {
    type Item = CacheItem;

    fn get_item(&self, key: &[u8]) -> Result<CacheItem, Throwable> {
        Ok(Self::create_cache_item(key))
    }

    fn get_items(&self, keys: &[&[u8]]) -> Result<Vec<CacheItem>, Throwable> {
        Ok(keys.iter().map(|k| Self::create_cache_item(k)).collect())
    }

    fn has_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(false)
    }

    fn clear(&self) -> bool {
        true
    }

    fn delete_item(&self, _: &[u8]) -> Result<bool, Throwable> {
        Ok(true)
    }

    fn delete_items(&self, _: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(true)
    }

    fn save(&self, _: &CacheItem) -> bool {
        true
    }

    fn save_deferred(&self, _: &CacheItem) -> bool {
        true
    }

    fn commit(&self) -> bool {
        true
    }
}

impl AdapterInterface for NullAdapter {
    fn as_cache(
        &self,
    ) -> Option<&dyn symfony_cache_contracts::CacheInterface<Item = crate::CacheItem>> {
        Some(self)
    }

    fn clear_prefix(&self, _: &[u8]) -> bool {
        true
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn is_namespaced_pool(&self) -> bool {
        true
    }

    fn with_sub_namespace_pool(
        &self,
        _: &[u8],
    ) -> Option<Result<Arc<dyn AdapterInterface>, Throwable>> {
        Some(Ok(Arc::new(*self)))
    }
}

impl TagAwareAdapterInterface for NullAdapter {
    fn invalidate_tags(&self, _: &[&[u8]]) -> Result<bool, Throwable> {
        Ok(true)
    }
}

impl CacheInterface for NullAdapter {
    type Item = CacheItem;

    /// `get()`: always computes the value, never saves it; `metadata` is
    /// left as it is.
    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        _: Option<f64>,
        _: &mut PhpArray,
    ) -> Result<Value, Throwable> {
        let mut save = true;
        callback(&mut Self::create_cache_item(key), &mut save)
    }

    fn delete(&self, key: &[u8]) -> Result<bool, Throwable> {
        self.delete_item(key)
    }
}

impl TagAwareCacheInterface for NullAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        TagAwareAdapterInterface::invalidate_tags(self, tags)
    }
}

impl NamespacedPoolInterface for NullAdapter {
    fn with_sub_namespace(&self, _: &[u8]) -> Result<Self, Throwable> {
        Ok(*self)
    }
}

/// The classes and interfaces a `NullAdapter` is an instance of.
const NULL_ADAPTER_TYPES: &[&str] = &[
    NullAdapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
];

/// A `NullAdapter` as a PHP object (a container service), with the
/// methods that need no cache item: `clear()`, `commit()`, `hasItem()`,
/// `deleteItem()`, `deleteItems()` and `invalidateTags()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullAdapterObject;

impl php2rs_compatibility_tools::value::PhpObject for NullAdapterObject {
    fn class(&self) -> &str {
        NullAdapter::CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        NULL_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        [
            "clear",
            "commit",
            "hasItem",
            "deleteItem",
            "deleteItems",
            "invalidateTags",
        ]
        .iter()
        .chain(&crate::object_methods::CONTRACT_METHODS)
        .map(|&method| method.to_owned())
        .collect()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            // every write succeeds, every lookup misses
            "clear" | "commit" | "deleteitem" | "deleteitems" | "invalidatetags" => {
                Some(Ok(Value::Bool(true)))
            }
            "hasitem" => Some(Ok(Value::Bool(false))),
            _ => crate::object_methods::call_contract_method(&NullAdapter, name, arguments),
        }
    }
}
