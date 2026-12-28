//! Port of Symfony\Component\HttpKernel\CacheClearer\CacheClearerInterface.php,
//! with the cache clearers of this namespace and the class metadata a
//! container creates them from.
//!
//! The clearers keep what the container gives them as PHP values: the
//! pools and the clearers they call are objects, called by method name
//! (`clear()`), as PHP calls them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel CacheClearer/CacheClearerInterface.php

mod chain_cache_clearer;
mod psr6_cache_clearer;

pub use chain_cache_clearer::ChainCacheClearer;
use php2rs_compatibility_tools::value::array::Key;
use php2rs_compatibility_tools::value::{PhpArray, Value};
pub use psr6_cache_clearer::Psr6CacheClearer;
use symfony_dependency_injection::class_metadata::{ClassMetadata, ClassRegistry};

/// `Symfony\Component\HttpKernel\CacheClearer\CacheClearerInterface`.
pub const CACHE_CLEARER_INTERFACE: &str =
    "Symfony\\Component\\HttpKernel\\CacheClearer\\CacheClearerInterface";

/// `$arguments[$i] ?? $arguments[$name]`.
fn argument(arguments: &PhpArray, i: i64, name: &str) -> Option<Value> {
    arguments
        .get(&Key::Int(i))
        .or_else(|| arguments.get(&Key::from(name)))
        .cloned()
}

/// The constructors of `ChainCacheClearer` (`$clearers = []`) and
/// `Psr6CacheClearer` (`array $pools = []`) for a container's class
/// registry, by position or by name. The metadata the registry already
/// has (recorded from PHP) is kept.
pub fn register_classes(registry: &mut ClassRegistry) {
    let class = |name: &str| {
        registry.class(name).map_or_else(
            || ClassMetadata::class(name).with_interfaces(&[CACHE_CLEARER_INTERFACE]),
            |c| (*c).clone(),
        )
    };
    let chain = class(ChainCacheClearer::CLASS).with_constructor(|arguments| {
        let clearers =
            argument(arguments, 0, "clearers").unwrap_or_else(|| Value::Array(PhpArray::new()));
        Ok(Value::new_object(ChainCacheClearer::new(clearers)))
    });
    let psr6 = class(Psr6CacheClearer::CLASS).with_constructor(|arguments| {
        let pools = match argument(arguments, 0, "pools") {
            None => PhpArray::new(),
            Some(Value::Array(pools)) => pools,
            Some(other) => {
                return Err(symfony_dependency_injection::Error::new(
                    symfony_dependency_injection::exception::ErrorKind::Other(
                        "TypeError".to_owned(),
                    ),
                    format!(
                        "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer::__construct(): Argument #1 ($pools) must be of type array, {} given",
                        other.debug_type()
                    ),
                ));
            }
        };
        Ok(Value::new_object(Psr6CacheClearer::new(pools)))
    });
    if registry.class(CACHE_CLEARER_INTERFACE).is_none() {
        registry.add_class(ClassMetadata::interface(CACHE_CLEARER_INTERFACE));
    }
    registry.add_class(chain);
    registry.add_class(psr6);
}
