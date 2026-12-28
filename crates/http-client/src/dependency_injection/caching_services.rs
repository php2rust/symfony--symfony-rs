//! The run-time constructor of `CachingHttpClient` for a container's class
//! registry (feature `cache`).
//!
//! `setLogger()` gives the logger to the client that exists already, as
//! PHP's property does: the client is made with a logger that forwards to
//! the one it is given later.
//!
//! Upstream: none

use std::any::Any;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_cache::CacheItem;
use symfony_cache::dependency_injection::{TagAwarePool, tag_aware_pool_of};
use symfony_cache_contracts::{CacheInterface, Callback, TagAwareCacheInterface, Throwable};
use symfony_dependency_injection::bundle_support::service::{add_class, argument, type_error};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};
use symfony_dependency_injection::exception::Result;

use super::client_services::{array_argument, client_argument};
use super::services::{DynHttpClient, HTTP_CLIENT_INTERFACE, SharedClient, client_error};
use crate::caching_http_client::CachingHttpClient;
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::Result as ClientResult;

const CLASS: &str = "Symfony\\Component\\HttpClient\\CachingHttpClient";
const TAG_AWARE_CACHE_INTERFACE: &str = "Symfony\\Contracts\\Cache\\TagAwareCacheInterface";

/// The pool of a container, as the client's cache.
struct Pool(Arc<TagAwarePool>);

impl CacheInterface for Pool {
    type Item = CacheItem;

    fn get(
        &self,
        key: &[u8],
        callback: &mut Callback<'_, CacheItem>,
        beta: Option<f64>,
        metadata: &mut PhpArray,
    ) -> std::result::Result<Value, Throwable> {
        self.0.get(key, callback, beta, metadata)
    }

    fn delete(&self, key: &[u8]) -> std::result::Result<bool, Throwable> {
        self.0.delete(key)
    }
}

impl TagAwareCacheInterface for Pool {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> std::result::Result<bool, Throwable> {
        self.0.invalidate_tags(tags)
    }
}

/// The logger that `setLogger()` gives.
#[derive(Default)]
struct LateLogger(OnceLock<Arc<dyn LoggerInterface>>);

impl LoggerInterface for LateLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        if let Some(logger) = self.0.get() {
            logger.log(level, message, context);
        }
    }
}

/// A `CachingHttpClient` service.
struct CachingService {
    client: CachingHttpClient<SharedClient, Pool>,
    inner: SharedClient,
    logger: Arc<LateLogger>,
}

impl DynHttpClient for CachingService {
    fn class(&self) -> &str {
        CLASS
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> ClientResult<Response> {
        self.client.request(method, url, options)
    }

    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        self.client.stream(responses, timeout)
    }

    fn with_options(&self, options: PhpArray) -> ClientResult<SharedClient> {
        Ok(SharedClient(Arc::new(Self {
            client: self.client.with_options(options)?,
            inner: self.inner.clone(),
            logger: Arc::clone(&self.logger),
        })))
    }

    fn reset(&self) {
        self.client.reset();
    }

    fn shutdown(&self) {
        self.client.shutdown();
    }

    fn inner_client(&self) -> Option<SharedClient> {
        Some(self.inner.clone())
    }

    fn set_logger(&self, logger: Arc<dyn LoggerInterface>) {
        // A container sets the logger once.
        let _ = self.logger.0.set(logger);
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `new CachingHttpClient($client, $cache, $defaultOptions, $sharedCache,
/// $maxTtl)`.
fn new_caching_http_client(arguments: &PhpArray) -> Result<Value> {
    let inner = client_argument(CLASS, arguments, "client")?;
    let cache = argument(arguments, 1, "cache");
    let pool = tag_aware_pool_of(&cache)
        .ok_or_else(|| type_error(CLASS, 1, "cache", TAG_AWARE_CACHE_INTERFACE, &cache))?;
    let shared_cache = match argument(arguments, 3, "sharedCache") {
        Value::Null => true,
        shared => shared.is_truthy(),
    };
    let max_ttl = if arguments.len() > 4 {
        match argument(arguments, 4, "maxTtl") {
            Value::Null => None,
            max_ttl => Some(php2rs_compatibility_tools::value::ops::to_int(&max_ttl)),
        }
    } else {
        Some(86400)
    };
    let mut client = CachingHttpClient::new(
        inner.clone(),
        Arc::new(Pool(pool)),
        array_argument(arguments, 2, "defaultOptions"),
        shared_cache,
        max_ttl,
    )
    .map_err(|e| client_error(&e))?;
    let logger = Arc::new(LateLogger::default());
    client.set_logger(Arc::clone(&logger) as Arc<dyn LoggerInterface>);
    Ok(SharedClient(Arc::new(CachingService {
        client,
        inner,
        logger,
    }))
    .to_value())
}

/// Declares the constructor to `registry`.
pub(super) fn register_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        CLASS,
        &[HTTP_CLIENT_INTERFACE],
        new_caching_http_client,
    );
    // the bundle asks for this class to know if caching is there
    registry.add_class(ClassMetadata::class(
        "Symfony\\Component\\HttpClient\\Exception\\ChunkCacheItemNotFoundException",
    ));
}
