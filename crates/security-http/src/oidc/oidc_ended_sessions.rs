//! Port of Symfony\Component\Security\Http\Oidc\OidcEndedSessions.php:
//! the provider sessions that a back-channel logout ended, kept for as
//! long as a login can outlive them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-http Oidc/OidcEndedSessions.php

use php2rs_compatibility_tools::value::Value;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};
use symfony_security_core::Error;

use super::xxh128;
use crate::access_token::oidc::oidc_token_handler::from_cache_error;

/// The `CacheItemPoolInterface` of flags that expire, whatever its item
/// type.
pub trait FlagCache: Send + Sync {
    /// `hasItem($key)`, or `getItem($key)->isHit()`.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn is_set(&self, key: &str) -> Result<bool, Error>;

    /// `save(getItem($key)->set(true)->expiresAfter($lifetime))`: whether
    /// the item was saved.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    fn set_flag(&self, key: &str, lifetime: i64) -> Result<bool, Error>;
}

impl<P: CacheItemPoolInterface> FlagCache for P {
    fn is_set(&self, key: &str) -> Result<bool, Error> {
        self.has_item(key.as_bytes())
            .map_err(|e| from_cache_error(&e))
    }

    fn set_flag(&self, key: &str, lifetime: i64) -> Result<bool, Error> {
        let mut item = self
            .get_item(key.as_bytes())
            .map_err(|e| from_cache_error(&e))?;
        item.set(Value::Bool(true));
        item.expires_after(Some(Ttl::Seconds(lifetime)));

        Ok(self.save(&item))
    }
}

/// `final class OidcEndedSessions`.
pub struct OidcEndedSessions {
    cache: Box<dyn FlagCache>,
    namespace: String,
    lifetime: i64,
}

impl OidcEndedSessions {
    /// `new OidcEndedSessions($cache, $namespace, $lifetime)`: the namespace
    /// tells the sessions of one provider from those of another, and the
    /// lifetime (in seconds) is how long a login can live.
    pub fn new(
        cache: impl CacheItemPoolInterface + 'static,
        namespace: impl Into<String>,
        lifetime: i64,
    ) -> Self {
        Self {
            cache: Box::new(cache),
            namespace: namespace.into(),
            lifetime,
        }
    }

    /// `record($sid)`: the provider ended this session.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    pub fn record(&self, sid: &str) -> Result<(), Error> {
        self.cache
            .set_flag(&self.key(sid), self.lifetime)
            .map(|_| ())
    }

    /// `has($sid)`: whether the provider ended this session.
    ///
    /// # Errors
    ///
    /// What the pool throws.
    pub fn has(&self, sid: &str) -> Result<bool, Error> {
        self.cache.is_set(&self.key(sid))
    }

    /// `key($sid)`.
    fn key(&self, sid: &str) -> String {
        // a "sid" is opaque and PSR-6 reserves characters: hashed rather than
        // escaped, which also keeps it out of the cache backend
        format!(
            "oidc_ended_session.{}.{}",
            self.namespace,
            xxh128(sid.as_bytes())
        )
    }
}
