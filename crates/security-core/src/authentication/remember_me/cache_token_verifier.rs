//! Port of Symfony\Component\Security\Core\Authentication\RememberMe\CacheTokenVerifier.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/security-core Authentication/RememberMe/CacheTokenVerifier.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::datetime::DateTimeImmutable;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface, Ttl};

use super::{PersistentTokenInterface, TokenVerifierInterface};
use crate::exception::Error;
use crate::util::{cache_error, hash_equals};

/// `class CacheTokenVerifier`: also accepts, for a while, the value a
/// token had before its last update.
pub struct CacheTokenVerifier<P> {
    cache: P,
    outdated_token_ttl: i64,
    cache_key_prefix: String,
}

impl<P> std::fmt::Debug for CacheTokenVerifier<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CacheTokenVerifier")
            .field("outdated_token_ttl", &self.outdated_token_ttl)
            .field("cache_key_prefix", &self.cache_key_prefix)
            .finish_non_exhaustive()
    }
}

impl<P: CacheItemPoolInterface> CacheTokenVerifier<P> {
    /// `new CacheTokenVerifier($cache)`: outdated tokens stay valid 60
    /// seconds, under keys prefixed `rememberme-stale-`.
    pub fn new(cache: P) -> Self {
        Self::with_options(cache, 60, "rememberme-stale-")
    }

    /// `new CacheTokenVerifier($cache, $outdatedTokenTtl,
    /// $cacheKeyPrefix)`. `$outdatedTokenTtl` is how long the outdated
    /// token is still valid; 60 matches how often the
    /// `PersistentRememberMeHandler` refreshes tokens at most.
    pub fn with_options(cache: P, outdated_token_ttl: i64, cache_key_prefix: &str) -> Self {
        Self {
            cache,
            outdated_token_ttl,
            cache_key_prefix: cache_key_prefix.to_owned(),
        }
    }

    fn get_cache_key(&self, token: &dyn PersistentTokenInterface) -> Vec<u8> {
        let mut key = self.cache_key_prefix.as_bytes().to_vec();
        key.extend(php2rs_compatibility_tools::value::url::rawurlencode(
            token.get_series().as_bytes(),
        ));
        key
    }
}

impl<P: CacheItemPoolInterface> TokenVerifierInterface for CacheTokenVerifier<P> {
    fn verify_token(
        &self,
        token: &dyn PersistentTokenInterface,
        token_value: &str,
    ) -> Result<bool, Error> {
        if hash_equals(token.get_token_value().as_bytes(), token_value.as_bytes()) {
            return Ok(true);
        }

        let cache_key = self.get_cache_key(token);
        let item = self.cache.get_item(&cache_key).map_err(cache_error)?;
        if !item.is_hit() {
            return Ok(false);
        }

        let outdated_token = item.get();
        let Value::String(outdated_token) = outdated_token else {
            return Err(Error::php(
                "TypeError",
                format!(
                    "hash_equals(): Argument #1 ($known_string) must be of type string, {} given",
                    outdated_token.debug_type()
                ),
            ));
        };
        Ok(hash_equals(
            outdated_token.as_bytes(),
            token_value.as_bytes(),
        ))
    }

    fn update_existing_token(
        &self,
        token: &dyn PersistentTokenInterface,
        _token_value: &str,
        _last_used: &DateTimeImmutable,
    ) -> Result<(), Error> {
        // When a token gets updated, persist the outdated token for
        // $outdatedTokenTtl seconds so we can still accept it as valid in
        // verifyToken
        let mut item = self
            .cache
            .get_item(&self.get_cache_key(token))
            .map_err(cache_error)?;
        item.set(Value::from(token.get_token_value()));
        item.expires_after(Some(Ttl::Seconds(self.outdated_token_ttl)));
        self.cache.save(&item);
        Ok(())
    }
}
