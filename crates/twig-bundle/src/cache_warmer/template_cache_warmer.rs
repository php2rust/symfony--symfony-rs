//! Port of Symfony\Bundle\TwigBundle\CacheWarmer\TemplateCacheWarmer.php:
//! the optional warmer that generates the Twig cache for all templates.
//!
//! `$container` is the PHP value the container gives (its service
//! locator) and `twig` the `Twig\Environment` it holds: `getCache()`,
//! `setCache()`, `getLoader()` and `load()` are method calls on it. `$iterator` is a
//! [`TemplateIterator`], a PHP array, or an object with `getIterator()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twig-bundle CacheWarmer/TemplateCacheWarmer.php

use std::collections::HashSet;
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error, InvalidBehavior};
use symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE;

use crate::template_iterator::TemplateIterator;

/// `Symfony\Bundle\TwigBundle\CacheWarmer\TemplateCacheWarmer`.
pub const TEMPLATE_CACHE_WARMER: &str =
    "Symfony\\Bundle\\TwigBundle\\CacheWarmer\\TemplateCacheWarmer";

/// `Symfony\Contracts\Service\ServiceSubscriberInterface`.
const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// `Twig\Cache\NullCache`.
const NULL_CACHE: &str = "Twig\\Cache\\NullCache";

/// `Twig\Error\Error` and the subclasses Twig throws: what `warmUp()`'s
/// `catch (Error)` catches.
const TWIG_ERRORS: [&str; 4] = [
    "Twig\\Error\\Error",
    "Twig\\Error\\LoaderError",
    "Twig\\Error\\RuntimeError",
    "Twig\\Error\\SyntaxError",
];

/// `TemplateCacheWarmer`.
#[derive(Debug)]
pub struct TemplateCacheWarmer {
    container: Value,
    iterator: Value,
    cache: Option<Value>,
    twig: OnceLock<Value>,
}

fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class(), error.message(), error.code())
}

/// `$object->$method(...$arguments)`, or PHP's error for an undefined
/// method.
fn call(target: &Value, method: &str, arguments: &[Value]) -> Result<Value, Thrown> {
    let Value::Object(object) = target else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function {method}() on {}",
                target.debug_type()
            ),
            0,
        ));
    };
    object.call_method(method, arguments).unwrap_or_else(|| {
        Err(Thrown::new(
            "Error",
            format!("Call to undefined method {}::{method}()", object.class()),
            0,
        ))
    })
}

/// `$container->get($id)`.
fn get(container: &Value, id: &str) -> Result<Value, Thrown> {
    if let Value::Object(object) = container {
        if let Some(locator) = object.downcast_ref::<ServiceLocator>() {
            return locator.get(id).map_err(|e| thrown(&e));
        }
        if let Some(container) = object.downcast_ref::<Container>() {
            return container
                .get(id, InvalidBehavior::Exception)
                .map(Option::unwrap_or_default)
                .map_err(|e| thrown(&e));
        }
    }
    call(container, "get", &[Value::from(id)])
}

/// `foreach ($this->iterator as $template)`: the iterated values.
fn templates(iterator: &Value) -> Result<Vec<Value>, Thrown> {
    match iterator {
        Value::Array(array) => Ok(array.values().cloned().collect()),
        Value::Object(object) => {
            if let Some(iterator) = object.downcast_ref::<TemplateIterator>() {
                return Ok(iterator
                    .get_iterator()?
                    .into_iter()
                    .map(Value::from)
                    .collect());
            }
            templates(&call(iterator, "getIterator", &[])?)
        }
        other => Err(Thrown::new(
            "TypeError",
            format!(
                "foreach() argument must be of type array|object, {} given",
                other.debug_type()
            ),
            0,
        )),
    }
}

impl TemplateCacheWarmer {
    /// `new TemplateCacheWarmer($container, $iterator, $cache)`.
    pub const fn new(container: Value, iterator: Value, cache: Option<Value>) -> Self {
        Self {
            container,
            iterator,
            cache,
            twig: OnceLock::new(),
        }
    }

    /// `warmUp($cacheDir, $buildDir)`.
    pub fn warm_up(&self, _cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        // $this->twig ??= $this->container->get('twig');
        let twig = if let Some(twig) = self.twig.get() {
            twig.clone()
        } else {
            let twig = get(&self.container, "twig")?;
            self.twig.get_or_init(|| twig).clone()
        };

        let original_cache = call(&twig, "getCache", &[])?;
        if let Value::Object(cache) = &original_cache
            && (cache.class().eq_ignore_ascii_case(NULL_CACHE) || cache.instance_of(NULL_CACHE))
        {
            // There's no point to warm up a cache that won't be used afterward
            return Ok(Value::Array(PhpArray::new()));
        }

        if let Some(cache) = &self.cache {
            if build_dir.is_none_or(|b| b.is_empty() || b == "0") {
                // The cache has already been warmup during the build of the
                // container, when $buildDir was set.
                return Ok(Value::Array(PhpArray::new()));
            }
            // Swap the cache for the warmup as the Twig Environment has the
            // ChainCache injected
            call(&twig, "setCache", std::slice::from_ref(cache))?;
        }

        let result = self.load_all(&twig);
        // finally
        call(&twig, "setCache", &[original_cache])?;
        result?;

        Ok(Value::Array(PhpArray::new()))
    }

    fn load_all(&self, twig: &Value) -> Result<(), Thrown> {
        let loader = call(twig, "getLoader", &[])?;
        let mut cache_keys: HashSet<Vec<u8>> = HashSet::new();

        for template in templates(&self.iterator)? {
            // a template listed under several names is compiled once, even when its compilation fails
            let template = [template];
            let result = call(&loader, "getCacheKey", &template).and_then(|key| {
                let key = key.to_php_string().unwrap_or_default();
                if cache_keys.insert(key.as_bytes().to_vec()) {
                    call(twig, "load", &template)?;
                }
                Ok(())
            });
            if let Err(error) = result {
                // Problem during compilation, give up for this template
                // (e.g. syntax errors): templates may rely on functions that
                // aren't available in the current environment. Error checks
                // may be performed by calling the lint:twig command.
                if !TWIG_ERRORS
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(error.class.trim_start_matches('\\')))
                {
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `getSubscribedServices()`.
    pub fn get_subscribed_services() -> PhpArray {
        php2rs_compatibility_tools::value::php_array!["twig" => "Twig\\Environment"]
    }
}

fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s: PhpString| s.to_string_lossy().into_owned())
}

impl PhpObject for TemplateCacheWarmer {
    fn class(&self) -> &str {
        TEMPLATE_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            TEMPLATE_CACHE_WARMER,
            CACHE_WARMER_INTERFACE,
            "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface",
            SERVICE_SUBSCRIBER_INTERFACE,
        ]
        .iter()
        .any(|c| c.eq_ignore_ascii_case(class.trim_start_matches('\\')))
    }

    fn methods(&self) -> Vec<String> {
        [
            "__construct",
            "warmUp",
            "isOptional",
            "getSubscribedServices",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(match name.to_ascii_lowercase().as_str() {
            "warmup" => {
                let cache_dir = arguments.first().and_then(string_of).unwrap_or_default();
                let build_dir = arguments
                    .get(1)
                    .filter(|v| !v.is_null())
                    .and_then(string_of);
                self.warm_up(&cache_dir, build_dir.as_deref())
            }
            "isoptional" => Ok(Value::Bool(Self::is_optional())),
            "getsubscribedservices" => Ok(Value::Array(Self::get_subscribed_services())),
            _ => return None,
        })
    }
}
