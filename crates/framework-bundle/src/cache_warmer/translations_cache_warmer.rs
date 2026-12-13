//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\TranslationsCacheWarmer.php:
//! the optional warmer that has the translator write its catalogues.
//!
//! `$container` is the PHP value the container gives (its service
//! locator), as for `RouterCacheWarmer`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/TranslationsCacheWarmer.php

use std::sync::Mutex;

use php_value::value::{PhpObject, Thrown};
use php_value::{PhpArray, Value};
use symfony_http_kernel::cache_warmer::{CACHE_WARMER_INTERFACE, WARMABLE_INTERFACE};

use super::router_cache_warmer::{SERVICE_SUBSCRIBER_INTERFACE, get, string_of};

/// `Symfony\Bundle\FrameworkBundle\CacheWarmer\TranslationsCacheWarmer`.
pub const TRANSLATIONS_CACHE_WARMER: &str =
    "Symfony\\Bundle\\FrameworkBundle\\CacheWarmer\\TranslationsCacheWarmer";

/// `TranslationsCacheWarmer`.
#[derive(Debug)]
pub struct TranslationsCacheWarmer {
    container: Value,
    /// `$this->translator`, once `warmUp()` got it.
    translator: Mutex<Option<Value>>,
}

impl TranslationsCacheWarmer {
    /// `new TranslationsCacheWarmer($container)`.
    pub const fn new(container: Value) -> Self {
        Self {
            container,
            translator: Mutex::new(None),
        }
    }

    /// `warmUp($cacheDir, $buildDir)`.
    pub fn warm_up(&self, cache_dir: &str, build_dir: Option<&str>) -> Result<Value, Thrown> {
        let translator = {
            let mut slot = self
                .translator
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(translator) = &*slot {
                translator.clone()
            } else {
                let translator = get(&self.container, "translator")?;
                *slot = Some(translator.clone());
                translator
            }
        };

        if let Value::Object(object) = &translator
            && object.instance_of(WARMABLE_INTERFACE)
        {
            let build_dir = build_dir.map_or(Value::Null, Value::from);
            return object
                .call_method("warmUp", &[Value::from(cache_dir), build_dir])
                .unwrap_or_else(|| Ok(Value::Array(PhpArray::new())));
        }

        Ok(Value::Array(PhpArray::new()))
    }

    /// `isOptional()`.
    pub const fn is_optional() -> bool {
        true
    }

    /// `getSubscribedServices()`.
    pub fn get_subscribed_services() -> PhpArray {
        php_value::php_array![
            "translator" => "Symfony\\Contracts\\Translation\\TranslatorInterface"
        ]
    }
}

impl PhpObject for TranslationsCacheWarmer {
    fn class(&self) -> &str {
        TRANSLATIONS_CACHE_WARMER
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        [
            TRANSLATIONS_CACHE_WARMER,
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
