//! The constructor of `CachingHttpClient`, the client that
//! `framework.http_client.caching` puts in the container, on the tag-aware
//! pools that are container services. Not upstream's.
//!
//! Upstream: none

use std::sync::Arc;

use php_value::{Key, PhpArray, Value};
use symfony_cache::dependency_injection::TraceableTagAwareAdapterObject;
use symfony_cache::filesystem_tag_aware_adapter::FilesystemTagAwareAdapterObject;
use symfony_cache::tag_aware_adapter::TagAwareAdapterObject;
use symfony_cache_contracts::{ItemInterface, TagAwareCacheInterface};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_http_client::caching_http_client::CachingHttpClient;
use symfony_http_client::dependency_injection::services::{
    HTTP_CLIENT_INTERFACE, HttpClientObject, SharedClient,
};

/// `CachingHttpClient::class`.
const CACHING_HTTP_CLIENT: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";

fn argument(arguments: &PhpArray, position: i64, name: &str) -> Value {
    arguments
        .get(&Key::Int(position))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
        .unwrap_or_default()
}

fn type_error(position: usize, name: &str, type_name: &str, given: &Value) -> Error {
    Error::new(
        ErrorKind::Other("TypeError".to_owned()),
        format!(
            "{CACHING_HTTP_CLIENT}::__construct(): Argument #{position} (${name}) must be of type {type_name}, {} given",
            given.debug_type()
        ),
    )
}

/// The client over the pool `cache`.
fn with_pool<T>(client: SharedClient, cache: Arc<T>, arguments: &PhpArray) -> Result<Value>
where
    T: TagAwareCacheInterface + 'static,
    T::Item: ItemInterface,
{
    let default_options = match argument(arguments, 2, "defaultOptions") {
        Value::Array(options) => options,
        _ => PhpArray::new(),
    };
    let shared_cache = match argument(arguments, 3, "sharedCache") {
        Value::Null => true,
        value => value.is_truthy(),
    };
    let max_ttl = match argument(arguments, 4, "maxTtl") {
        Value::Null => None,
        value => Some(php_value::ops::to_int(&value)),
    };
    let caching = CachingHttpClient::new(
        client.clone(),
        cache,
        default_options,
        shared_cache,
        max_ttl,
    )
    .map_err(|e| Error::new(ErrorKind::Other(e.class()), e.to_string()))?;
    Ok(SharedClient::new(CACHING_HTTP_CLIENT, caching, Some(client)).to_value())
}

/// `new CachingHttpClient($client, $cache, $defaultOptions, $sharedCache,
/// $maxTtl)`.
fn new_caching_http_client(arguments: &PhpArray) -> Result<Value> {
    let client_value = argument(arguments, 0, "client");
    let client = HttpClientObject::of(&client_value)
        .ok_or_else(|| type_error(1, "client", HTTP_CLIENT_INTERFACE, &client_value))?;
    let cache = argument(arguments, 1, "cache");
    if let Some(object) = cache.as_object() {
        if let Some(pool) = object.downcast_ref::<TagAwareAdapterObject>() {
            return with_pool(client, Arc::clone(&pool.adapter), arguments);
        }
        if let Some(pool) = object.downcast_ref::<TraceableTagAwareAdapterObject>() {
            return with_pool(client, Arc::clone(&pool.0), arguments);
        }
        if let Some(pool) = object.downcast_ref::<FilesystemTagAwareAdapterObject>() {
            return with_pool(client, Arc::clone(&pool.0), arguments);
        }
    }
    Err(type_error(
        2,
        "cache",
        "Symfony\\Contracts\\Cache\\TagAwareCacheInterface",
        &cache,
    ))
}

/// Declares to `registry` the constructor of `CachingHttpClient`.
pub fn register_classes(registry: &mut ClassRegistry) {
    let metadata = registry
        .class(CACHING_HTTP_CLIENT)
        .map_or_else(
            || ClassMetadata::class(CACHING_HTTP_CLIENT),
            |c| (*c).clone(),
        )
        .with_constructor(new_caching_http_client);
    registry.add_class(metadata);
}
