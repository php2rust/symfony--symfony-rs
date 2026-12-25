//! Port of Symfony\Component\Config\Resource\SelfCheckingResourceChecker.php:
//! the checker for resources that know whether they are fresh, with the
//! answers shared by every instance (upstream's `private static $cache`,
//! keyed by `"$resource:$timestamp"`; a `GlobResource`'s is its last scan).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Resource/SelfCheckingResourceChecker.php

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use php_value::Value;
use php_value::serialize::serialize;

use super::{GlobResource, ResourceInterface, SelfCheckingResourceInterface, xxh128};
use crate::Error;
use crate::config_cache::ResourceCheckerInterface;

pub const CLASS: &str = "Symfony\\Component\\Config\\Resource\\SelfCheckingResourceChecker";

/// `$cache`: a resource's answer for one timestamp, or the time of the last
/// scan that found a glob fresh.
#[derive(Debug, Default)]
struct Cache {
    fresh: HashMap<Vec<u8>, bool>,
    scanned: HashMap<Vec<u8>, i64>,
}

static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Mutex::default);

fn cache() -> MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `time()`.
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// A `GlobResource` compares hashes, not timestamps: a fresh result is
/// valid for any cache written before the scan.
fn is_glob_fresh(glob: &GlobResource, timestamp: i64) -> Result<bool, Error> {
    let key = xxh128(serialize(&Value::Array(glob.serialize()?)).as_bytes());
    if timestamp < cache().scanned.get(&key).copied().unwrap_or(0) {
        return Ok(true);
    }

    let time = now();
    let fresh = glob.is_fresh(timestamp)?;
    if fresh {
        cache().scanned.insert(key, time);
    }
    Ok(fresh)
}

/// `new SelfCheckingResourceChecker()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SelfCheckingResourceChecker;

impl SelfCheckingResourceChecker {
    pub fn new() -> Self {
        Self
    }

    /// Empties the shared answers, as upstream's tests do through
    /// reflection (`$cache` set to `[]`).
    pub fn clear_cache() {
        *cache() = Cache::default();
    }
}

impl ResourceCheckerInterface for SelfCheckingResourceChecker {
    fn class(&self) -> &str {
        CLASS
    }

    fn supports(&self, metadata: &dyn ResourceInterface) -> bool {
        metadata.as_self_checking().is_some()
    }

    fn is_fresh(&self, resource: &dyn ResourceInterface, timestamp: i64) -> Result<bool, Error> {
        if let Some(glob) = resource.as_any().and_then(|r| r.downcast_ref()) {
            return is_glob_fresh(glob, timestamp);
        }
        let mut key = resource.to_string();
        key.push(b':');
        key.extend_from_slice(timestamp.to_string().as_bytes());
        if let Some(&fresh) = cache().fresh.get(&key) {
            return Ok(fresh);
        }
        // a resource that is not self-checking: PHP calls a method it
        // does not have
        let Some(checking) = resource.as_self_checking() else {
            return Err(Error::new(
                crate::Class::Error,
                format!("Call to undefined method {}::isFresh()", resource.class()),
            ));
        };
        let fresh = checking.is_fresh(timestamp)?;
        cache().fresh.insert(key, fresh);
        Ok(fresh)
    }
}
