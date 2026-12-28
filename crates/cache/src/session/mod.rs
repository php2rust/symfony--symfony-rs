//! The session handlers of symfony/http-foundation that use this crate's
//! connections (feature `session`, which turns on `redis` and
//! `memcached`): `RedisSessionHandler`, `MemcachedSessionHandler`, and
//! `SessionHandlerFactory` for their connections and DSNs.
//! symfony/http-foundation, which symfony/cache's data collector depends
//! on, cannot depend on this crate, so they live here; the factory gives
//! symfony-http-foundation's own factory every other connection.
//!
//! Upstream: none

pub mod memcached_session_handler;
pub mod redis_session_handler;
pub mod session_handler_factory;

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray};
use psr_cache::Throwable;
use symfony_http_foundation::exception::{Class, Error};

/// `array_diff(array_keys($options), $supported)`: the error of a
/// constructor given options it does not support.
fn check_options(options: &PhpArray, supported: &[&str]) -> Result<(), Throwable> {
    let diff: Vec<String> = options
        .iter()
        .map(|(key, _)| String::from_utf8_lossy(&key.bytes()).into_owned())
        .filter(|key| !supported.contains(&key.as_str()))
        .collect();
    if diff.is_empty() {
        return Ok(());
    }
    Err(Arc::new(Error::new(
        Class::PhpInvalidArgument,
        format!(
            "The following options are not supported \"{}\".",
            diff.join(", ")
        ),
    )))
}

/// `$options[$name] ?? null`.
fn option<'a>(
    options: &'a PhpArray,
    name: &str,
) -> Option<&'a php2rs_compatibility_tools::value::Value> {
    options
        .get(&Key::from(name))
        .filter(|value| !value.is_null())
}
