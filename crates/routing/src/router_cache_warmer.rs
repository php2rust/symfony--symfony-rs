//! Port of Symfony\Component\Routing\CacheWarmer\RouterCacheWarmer.php:
//! the optional warmer that has the router write its matcher and
//! generator, when there is a build directory.
//!
//! `$container` is the PHP value the container gives (its service
//! locator): `get('router')` goes to a `ServiceLocator`, a `Container`, or
//! an object's `get()` method.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing CacheWarmer/RouterCacheWarmer.php

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_dependency_injection::container::Container;
use symfony_dependency_injection::service_locator::ServiceLocator;
use symfony_dependency_injection::{Error, InvalidBehavior};

/// `Symfony\Component\Routing\CacheWarmer\RouterCacheWarmer`.
pub const CLASS: &str = "Symfony\\Component\\Routing\\CacheWarmer\\RouterCacheWarmer";

/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerInterface`.
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";

/// `Symfony\Component\HttpKernel\CacheWarmer\WarmableInterface`.
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";

/// `Symfony\Contracts\Service\ServiceSubscriberInterface`.
const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

/// `RouterCacheWarmer`.
#[derive(Debug)]
pub struct RouterCacheWarmer {
    container: Value,
}

fn thrown(error: &Error) -> Thrown {
    Thrown::new(error.class(), error.message(), error.code())
}

/// `$container->get($id)`.
fn get(container: &Value, id: &str) -> Result<Value, Thrown> {
    let Value::Object(object) = container else {
        return Err(Thrown::new(
            "Error",
            format!(
                "Call to a member function get() on {}",
                container.debug_type()
            ),
            0,
        ));
    };
    if let Some(locator) = object.downcast_ref::<ServiceLocator>() {
        return locator.get(id).map_err(|e| thrown(&e));
    }
    if let Some(container) = object.downcast_ref::<Container>() {
        return container
            .get(id, InvalidBehavior::Exception)
            .map(Option::unwrap_or_default)
            .map_err(|e| thrown(&e));
    }
    object
        .call_method("get", &[Value::from(id)])
        .unwrap_or_else(|| {
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {}::get()", object.class()),
                0,
            ))
        })
}

impl RouterCacheWarmer {
    /// `new RouterCacheWarmer($container)`.
    pub const fn new(container: Value) -> Self {
        Self { container }
    }

    /// `warmUp($cacheDir, $buildDir)`.
    pub fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        let Some(build_dir) = build_dir.filter(|b| !b.is_empty() && *b != "0") else {
            return Ok(Value::Array(PhpArray::new()));
        };

        let router = get(&self.container, "router")?;

        if let Value::Object(object) = &router
            && object.instance_of(WARMABLE_INTERFACE)
        {
            return object
                .call_method("warmUp", &[Value::from(cache_dir), Value::from(build_dir)])
                .unwrap_or_else(|| Ok(Value::Array(PhpArray::new())));
        }

        Err(Thrown::new(
            "LogicException",
            format!(
                "The router \"{}\" cannot be warmed up because it does not implement \"{WARMABLE_INTERFACE}\".",
                router.debug_type()
            ),
            0,
        ))
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `getSubscribedServices()`.
    pub fn get_subscribed_services() -> PhpArray {
        php2rs_compatibility_tools::value::php_array!["router" => "Symfony\\Component\\Routing\\RouterInterface"]
    }
}

fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s: PhpString| s.to_string_lossy().into_owned())
}

impl PhpObject for RouterCacheWarmer {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            CLASS,
            CACHE_WARMER_INTERFACE,
            WARMABLE_INTERFACE,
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
