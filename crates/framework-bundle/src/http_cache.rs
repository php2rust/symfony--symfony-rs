//! Port of Symfony\Bundle\FrameworkBundle\HttpCache\HttpCache.php: the
//! HTTP cache of an application kernel, with its store under the kernel's
//! share (or cache) directory, ESI by default, debug options from the
//! kernel, and the kernel's container told about the cache (`cache`)
//! before each request it forwards.
//!
//! PHP's subclass of the base `HttpCache` is here a builder of it: the
//! protected hooks a subclass overrides (`getOptions()`,
//! `createSurrogate()`, `createStore()`) are the methods of
//! [`HttpCacheSubclass`], and `forward()` is the base cache's forward hook.
//! The constructor's options array becomes the base cache's [`Options`]:
//! the keys the base cache reads, others are ignored.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle HttpCache/HttpCache.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_cache::esi::Esi;
use symfony_http_kernel::http_cache::http_cache::{
    HttpCache as BaseHttpCache, Options, TraceLevel,
};
use symfony_http_kernel::http_cache::http_cache_methods::HttpCacheMethods;
use symfony_http_kernel::http_cache::store::Store;
use symfony_http_kernel::http_cache::store_interface::StoreInterface;
use symfony_http_kernel::http_cache::surrogate_interface::SurrogateInterface;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_http_kernel::kernel::{HttpKernelObject, KernelInterface};

/// `Symfony\Bundle\FrameworkBundle\HttpCache\HttpCache`.
pub const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\HttpCache\\HttpCache";

/// The constructor's `string|StoreInterface|null $cache`.
#[derive(Clone)]
pub enum Cache {
    /// The cache directory (the default when `None`).
    Dir(Option<String>),
    /// The storage instance.
    Store(Arc<dyn StoreInterface>),
}

/// The protected methods a subclass of `HttpCache` overrides.
pub trait HttpCacheSubclass: Send + Sync {
    /// `getOptions()`: an array of options to customize the Cache
    /// configuration.
    fn get_options(&self, _cache: &HttpCache) -> PhpArray {
        PhpArray::new()
    }

    /// `createSurrogate()`.
    fn create_surrogate(&self, cache: &HttpCache) -> Arc<dyn SurrogateInterface> {
        cache
            .surrogate
            .clone()
            .unwrap_or_else(|| Arc::new(Esi::new()))
    }

    /// `createStore()`.
    ///
    /// # Errors
    ///
    /// The store's directory cannot be created.
    fn create_store(&self, cache: &HttpCache) -> Result<Arc<dyn StoreInterface>, Throwable> {
        if let Some(store) = &cache.store {
            return Ok(Arc::clone(store));
        }
        let dir = match cache.cache_dir.as_deref() {
            Some(dir) if !dir.is_empty() => dir.to_owned(),
            _ => cache
                .kernel
                .get_share_dir()
                .unwrap_or_else(|| cache.kernel.get_cache_dir()),
        };
        Ok(Arc::new(Store::new(format!("{dir}/http_cache"), None)?))
    }

    /// The other methods that the subclass overrides (`handle()`, `fetch()`,
    /// `store()`, ...). Their `parent_forward()` tells the container of the
    /// kernel about the cache, as `forward()` of this class.
    fn methods(&self) -> Option<Arc<dyn HttpCacheMethods>> {
        None
    }

    /// The cache as the service `cache` of the kernel's container.
    fn service(&self, cache: &Arc<BaseHttpCache>) -> Value {
        HttpKernelObject::terminable(CLASS, Arc::clone(cache)).into_value()
    }
}

/// `HttpCache` itself, with no method overridden.
struct Plain;

impl HttpCacheSubclass for Plain {}

/// `class HttpCache extends BaseHttpCache`: what the constructor keeps
/// before it calls the parent constructor.
pub struct HttpCache {
    /// `$this->kernel`.
    pub kernel: Arc<dyn KernelInterface>,
    /// `$this->cacheDir`.
    pub cache_dir: Option<String>,
    store: Option<Arc<dyn StoreInterface>>,
    surrogate: Option<Arc<dyn SurrogateInterface>>,
    options: PhpArray,
}

impl HttpCache {
    /// `new HttpCache($kernel, $cache, $surrogate, $options)`: the base
    /// cache it is.
    ///
    /// # Errors
    ///
    /// The store's directory cannot be created.
    pub fn create(
        kernel: Arc<dyn KernelInterface>,
        cache: Cache,
        surrogate: Option<Arc<dyn SurrogateInterface>>,
        options: Option<PhpArray>,
    ) -> Result<Arc<BaseHttpCache>, Throwable> {
        Self::create_with_subclass(kernel, cache, surrogate, options, Arc::new(Plain))
    }

    /// The constructor of a subclass that overrides `getOptions()`,
    /// `createSurrogate()` or `createStore()`.
    ///
    /// # Errors
    ///
    /// The store's directory cannot be created.
    pub fn create_with_subclass(
        kernel: Arc<dyn KernelInterface>,
        cache: Cache,
        surrogate: Option<Arc<dyn SurrogateInterface>>,
        options: Option<PhpArray>,
        subclass: Arc<dyn HttpCacheSubclass>,
    ) -> Result<Arc<BaseHttpCache>, Throwable> {
        let debug_default = options.is_none() && kernel.is_debug();
        let mut this = Self {
            kernel,
            cache_dir: None,
            store: None,
            surrogate,
            options: options.unwrap_or_default(),
        };

        match cache {
            Cache::Store(store) => this.store = Some(store),
            Cache::Dir(dir) => this.cache_dir = dir,
        }

        if debug_default {
            this.options = PhpArray::new();
            this.options.insert("debug", Value::Bool(true));
        }

        if this
            .options
            .get(&Key::from("debug"))
            .is_some_and(Value::is_truthy)
            && this.options.get(&Key::from("stale_if_error")).is_none()
        {
            this.options.insert("stale_if_error", Value::Int(0));
        }

        let store = subclass.create_store(&this)?;
        let surrogate = subclass.create_surrogate(&this);
        let mut options = this.options.clone();
        for (key, value) in subclass.get_options(&this).iter() {
            match key {
                Key::Int(_) => {
                    let _ = options.push(value.clone());
                }
                Key::Str(_) => options.insert(key.clone(), value.clone()),
            }
        }

        let http_kernel: Arc<dyn HttpKernelInterface> = this.kernel.clone();
        let cache = BaseHttpCache::new(http_kernel, store, Some(surrogate), base_options(&options));
        if let Some(methods) = subclass.methods() {
            cache.set_methods(methods);
        }
        let kernel = this.kernel;
        cache.set_forward_hook(Box::new(move |cache: &Arc<BaseHttpCache>| {
            kernel.boot().map_err(throwable)?;
            kernel
                .get_container()
                .map_err(throwable)?
                .set("cache", Some(subclass.service(cache)))
                .map_err(throwable)
        }));
        Ok(cache)
    }

    /// `$this->options` as the constructor set them.
    pub const fn options(&self) -> &PhpArray {
        &self.options
    }
}

fn throwable(error: symfony_dependency_injection::Error) -> Throwable {
    Arc::new(error)
}

/// `(bool) $value`.
fn bool_of(value: &Value) -> bool {
    value.is_truthy()
}

/// `(int) $value`.
fn int_of(value: &Value) -> i64 {
    php2rs_compatibility_tools::value::numeric::int_cast(value)
}

/// `(string) $value`.
fn string_of(value: &Value) -> PhpString {
    value.to_php_string().unwrap_or_default()
}

/// A list of strings.
fn strings_of(value: &Value) -> Vec<PhpString> {
    value
        .as_array()
        .map_or_default(|list| list.values().map(string_of).collect())
}

/// The base cache's options: `array_merge($defaults, $options)`.
fn base_options(options: &PhpArray) -> Options {
    let mut base = Options::default();
    for (key, value) in options.iter() {
        let Key::Str(name) = key else {
            continue;
        };
        match name.as_bytes() {
            b"debug" => base.debug = bool_of(value),
            b"trace_level" => {
                base.trace_level = match string_of(value).as_bytes() {
                    b"none" => Some(TraceLevel::None),
                    b"short" => Some(TraceLevel::Short),
                    b"full" => Some(TraceLevel::Full),
                    _ => None,
                };
            }
            b"trace_header" => base.trace_header = string_of(value),
            b"default_ttl" => base.default_ttl = int_of(value),
            b"private_headers" => base.private_headers = strings_of(value),
            b"skip_response_headers" => base.skip_response_headers = strings_of(value),
            b"allow_reload" => base.allow_reload = bool_of(value),
            b"allow_revalidate" => base.allow_revalidate = bool_of(value),
            b"stale_while_revalidate" => base.stale_while_revalidate = int_of(value),
            b"stale_if_error" => base.stale_if_error = int_of(value),
            _ => {}
        }
    }
    base
}
