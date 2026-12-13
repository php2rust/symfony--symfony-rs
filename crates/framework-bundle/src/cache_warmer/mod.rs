//! Port of Symfony\Bundle\FrameworkBundle\CacheWarmer\RouterCacheWarmer.php,
//! with `CachePoolClearerCacheWarmer`, `ValidatorCacheWarmer`,
//! `SerializerCacheWarmer` and the
//! class metadata a container creates them from.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/framework-bundle CacheWarmer/RouterCacheWarmer.php

mod abstract_php_file_cache_warmer;
mod cache_pool_clearer_cache_warmer;
mod router_cache_warmer;
mod serializer_cache_warmer;
mod translations_cache_warmer;
mod validator_cache_warmer;

pub use cache_pool_clearer_cache_warmer::{
    CACHE_POOL_CLEARER_CACHE_WARMER, CachePoolClearerCacheWarmer,
};
use php_value::array::Key;
use php_value::{PhpArray, Value};
pub use router_cache_warmer::{ROUTER_CACHE_WARMER, RouterCacheWarmer};
pub use serializer_cache_warmer::{SERIALIZER_CACHE_WARMER, SerializerCacheWarmer};
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry, MethodMetadata};
use symfony_dependency_injection::exception::{Error, ErrorKind};
use symfony_http_kernel::cache_warmer::CACHE_WARMER_INTERFACE;
pub use translations_cache_warmer::{TRANSLATIONS_CACHE_WARMER, TranslationsCacheWarmer};
pub use validator_cache_warmer::{VALIDATOR_CACHE_WARMER, ValidatorCacheWarmer};

/// The constructors of `FrameworkBundle`'s run-time classes this port has,
/// for a container's class registry: `new RouterCacheWarmer($container)`
/// `new CachePoolClearerCacheWarmer($poolClearer, $pools = [])` and
/// `new ValidatorCacheWarmer($validatorBuilder, $phpArrayFile)` and
/// `new SerializerCacheWarmer($loaders, $phpArrayFile)`, by
/// position or by name. The metadata the registry already has
/// (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    add_locator_warmer(
        registry,
        ROUTER_CACHE_WARMER,
        RouterCacheWarmer::get_subscribed_services(),
        |container| Value::new_object(RouterCacheWarmer::new(container)),
    );
    add_locator_warmer(
        registry,
        TRANSLATIONS_CACHE_WARMER,
        TranslationsCacheWarmer::get_subscribed_services(),
        |container| Value::new_object(TranslationsCacheWarmer::new(container)),
    );

    let class = registry
        .class(CACHE_POOL_CLEARER_CACHE_WARMER)
        .map_or_else(
            || {
                let mut class = ClassMetadata::class(CACHE_POOL_CLEARER_CACHE_WARMER)
                    .with_interfaces(&[CACHE_WARMER_INTERFACE]);
                class.is_final = true;
                class
            },
            |c| (*c).clone(),
        )
        .with_constructor(|arguments| {
            let argument = |i: i64, name: &str| {
                arguments
                    .get(&Key::Int(i))
                    .or_else(|| arguments.get(&Key::from(name)))
                    .cloned()
            };
            let pools = match argument(1, "pools") {
                Some(Value::Array(pools)) => pools
                    .values()
                    .filter_map(Value::to_php_string)
                    .map(|s| s.to_string_lossy().into_owned())
                    .collect(),
                _ => Vec::new(),
            };
            CachePoolClearerCacheWarmer::new(argument(0, "poolClearer").unwrap_or_default(), pools)
                .map(Value::new_object)
                .map_err(|e| {
                    Error::new(
                        ErrorKind::Other(e.class.clone()),
                        e.message.to_string_lossy().into_owned(),
                    )
                })
        });
    registry.add_class(class);

    add_php_file_warmer(
        registry,
        VALIDATOR_CACHE_WARMER,
        "validatorBuilder",
        |first, file| Value::new_object(ValidatorCacheWarmer::new(first, file)),
    );
    add_php_file_warmer(
        registry,
        SERIALIZER_CACHE_WARMER,
        "loaders",
        |first, file| Value::new_object(SerializerCacheWarmer::new(first, file)),
    );
}

/// The constructor of a final `AbstractPhpFileCacheWarmer` taking
/// (`$first`, `$phpArrayFile`), by position or by name.
fn add_php_file_warmer(
    registry: &mut ClassRegistry,
    class_name: &'static str,
    first: &'static str,
    make: fn(Value, String) -> Value,
) {
    let class = registry
        .class(class_name)
        .map_or_else(
            || {
                let mut class =
                    ClassMetadata::class(class_name).with_interfaces(&[CACHE_WARMER_INTERFACE]);
                class.is_final = true;
                class
            },
            |c| (*c).clone(),
        )
        .with_constructor(move |arguments| {
            let argument = |i: i64, name: &str| {
                arguments
                    .get(&Key::Int(i))
                    .or_else(|| arguments.get(&Key::from(name)))
                    .cloned()
                    .unwrap_or_default()
            };
            let file = argument(1, "phpArrayFile")
                .to_php_string()
                .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
            Ok(make(argument(0, first), file))
        });
    registry.add_class(class);
}

/// The constructor of a warmer taking a service locator (`$container`),
/// by position or by name.
fn add_locator_warmer(
    registry: &mut ClassRegistry,
    class_name: &'static str,
    subscribed: PhpArray,
    make: fn(Value) -> Value,
) {
    let class = registry
        .class(class_name)
        .map_or_else(
            || {
                ClassMetadata::class(class_name)
                    .with_interfaces(&[
                        CACHE_WARMER_INTERFACE,
                        "Symfony\\Contracts\\Service\\ServiceSubscriberInterface",
                    ])
                    .with_method(
                        MethodMetadata::public("getSubscribedServices")
                            .with_static(true)
                            .with_return_type("array")
                            .with_returns(Value::Array(subscribed)),
                    )
            },
            |c| (*c).clone(),
        )
        .with_constructor(move |arguments| {
            let container = arguments
                .get(&Key::Int(0))
                .or_else(|| arguments.get(&Key::from("container")))
                .cloned()
                .unwrap_or_default();
            Ok(make(container))
        });
    registry.add_class(class);
}
