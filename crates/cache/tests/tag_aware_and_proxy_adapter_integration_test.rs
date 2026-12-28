//! TagAwareAndProxyAdapterIntegrationTest.php at symfony/cache: a
//! `TagAwareAdapter` over a `ProxyAdapter`, over an `AdapterInterface`
//! and over another PSR-6 pool, and with a `ProxyAdapter` as its tags
//! pool.
//!
//! Upstream: symfony/cache Tests/Adapter/TagAwareAndProxyAdapterIntegrationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::{
    ArrayAdapter, ProxyAdapter, TagAwareAdapter, TagAwareAdapterInterface,
};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use symfony_cache_contracts::ItemInterface;

use crate::external_adapter::ExternalAdapter;

fn tags(tags: &[&str]) -> Value {
    Value::Array(PhpArray::from_iter(
        tags.iter()
            .enumerate()
            .map(|(i, tag)| (i64::try_from(i).unwrap(), Value::from(*tag))),
    ))
}

fn integration_using_proxied_adapter(proxied: ProxyAdapter) {
    let cache = TagAwareAdapter::new(Arc::new(proxied), None, None);

    let mut item = cache.get_item(b"foo").unwrap();
    item.tag(&tags(&["tag1", "tag2"])).unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    assert_eq!(cache.get_item(b"foo").unwrap().get(), Value::from("bar"));

    cache.invalidate_tags(&[b"tag2"]).unwrap();

    assert!(!cache.get_item(b"foo").unwrap().is_hit());
}

/// `dataProvider()`: an `ArrayAdapter`, and an `ExternalAdapter` (not an
/// `AdapterInterface`, for which the proxy behaves slightly differently).
#[test]
fn testIntegrationUsingProxiedAdapter() {
    integration_using_proxied_adapter(
        ProxyAdapter::new(Arc::new(ArrayAdapter::new()), b"", 0).unwrap(),
    );
    integration_using_proxied_adapter(
        ProxyAdapter::from_pool(ExternalAdapter::new(0), b"", 0).unwrap(),
    );
}

#[test]
fn testIntegrationUsingProxiedAdapterForTagsPool() {
    let array_adapter = Arc::new(ArrayAdapter::new());
    let cache = TagAwareAdapter::new(
        array_adapter.clone(),
        Some(Arc::new(ProxyAdapter::new(array_adapter, b"", 0).unwrap())),
        None,
    );

    let mut item = cache.get_item(b"foo").unwrap();
    item.expires_after(Some(Ttl::Seconds(600)));
    item.tag(&tags(&["baz"])).unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    assert_eq!(cache.get_item(b"foo").unwrap().get(), Value::from("bar"));
    assert!(cache.get_item(b"foo").unwrap().is_hit());

    cache.invalidate_tags(&[b"baz"]).unwrap();

    assert!(!cache.get_item(b"foo").unwrap().is_hit());
}
