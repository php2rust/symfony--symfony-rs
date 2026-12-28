//! Port of Symfony\Component\Translation\CacheWarmer\TranslationsCacheWarmer.php:
//! the optional warmer that has the translator write its catalogues.
//!
//! `$container` is the PHP value the container gives (its service
//! locator).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation CacheWarmer/TranslationsCacheWarmer.php

use std::sync::Mutex;

use php2rs_compatibility_tools::value::value::{PhpObject, Thrown};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_dependency_injection::bundle_support::service::{add_class, argument};
use symfony_dependency_injection::class_metadata::{ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::to_thrown;
use symfony_dependency_injection::service_object::call_method;

/// `Symfony\Component\HttpKernel\CacheWarmer\CacheWarmerInterface`.
const CACHE_WARMER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheWarmer\\CacheWarmerInterface";
/// `Symfony\Component\HttpKernel\CacheWarmer\WarmableInterface`.
const WARMABLE_INTERFACE: &str = "Symfony\\Component\\HttpKernel\\CacheWarmer\\WarmableInterface";
/// `Symfony\Contracts\Service\ServiceSubscriberInterface`.
const SERVICE_SUBSCRIBER_INTERFACE: &str =
    "Symfony\\Contracts\\Service\\ServiceSubscriberInterface";

fn string_of(value: &Value) -> Option<String> {
    value
        .to_php_string()
        .map(|s| s.to_string_lossy().into_owned())
}

/// `Symfony\Component\Translation\CacheWarmer\TranslationsCacheWarmer`.
pub const CLASS: &str = "Symfony\\Component\\Translation\\CacheWarmer\\TranslationsCacheWarmer";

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
                let translator = call_method(&self.container, "get", &[Value::from("translator")])
                    .map_err(to_thrown)?;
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
        php2rs_compatibility_tools::value::php_array![
            "translator" => "Symfony\\Contracts\\Translation\\TranslatorInterface"
        ]
    }
}

impl PhpObject for TranslationsCacheWarmer {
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

/// Declares to `registry` the constructor of the warmer.
pub(crate) fn register_classes(registry: &mut ClassRegistry) {
    add_class(
        registry,
        CLASS,
        &[CACHE_WARMER_INTERFACE, SERVICE_SUBSCRIBER_INTERFACE],
        |arguments| {
            Ok(Value::new_object(TranslationsCacheWarmer::new(argument(
                arguments,
                0,
                "container",
            ))))
        },
    );
    if let Some(class) = registry.class(CLASS) {
        registry.add_class(
            (*class).clone().with_method(
                MethodMetadata::public("getSubscribedServices")
                    .with_static(true)
                    .with_return_type("array")
                    .with_returns(Value::Array(
                        TranslationsCacheWarmer::get_subscribed_services(),
                    )),
            ),
        );
    }
}
