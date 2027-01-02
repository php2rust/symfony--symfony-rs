//! `MemcachedStore`: locks as memcached keys (feature `memcached`).
//!
//! The `\Memcached` is a [`MemcachedInterface`]: the methods the store
//! calls, implemented by symfony/cache's port of ext-memcached's client
//! (`symfony_cache::php_memcached::Memcached`, php-memcached 3.4.0, so
//! `GET_EXTENDED` is used and keys follow the 3.3+ rules), or by a test's
//! own double.
//!
//! Upstream: symfony/lock Store/MemcachedStore.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_cache::php_memcached::{self, Memcached, Server};

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::php;
use crate::store::expiring_store_trait::check_not_expired;

/// `MemcachedStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\MemcachedStore";

/// PHP's `\Memcached`, as the store uses it.
pub trait MemcachedInterface: Send + Sync + std::fmt::Debug {
    /// `add($key, $value, $expiration)`.
    fn add(&self, key: &[u8], value: &Value, expiration: i64) -> bool;

    /// `cas($casToken, $key, $value, $expiration)`.
    fn cas(&self, cas_token: u64, key: &[u8], value: &Value, expiration: i64) -> bool;

    /// `delete($key)`.
    fn delete(&self, key: &[u8]) -> bool;

    /// `get($key)`; `None` for `false`.
    fn get(&self, key: &[u8]) -> Option<Value>;

    /// `get($key, null, Memcached::GET_EXTENDED)`: the value and its CAS
    /// value; `None` for `false`.
    fn get_extended(&self, key: &[u8]) -> Option<(Value, u64)>;

    /// `getResultCode()`.
    fn get_result_code(&self) -> i64;

    /// `getResultMessage()`.
    fn get_result_message(&self) -> String;

    /// `getServerList()`.
    fn get_server_list(&self) -> Vec<Server>;

    /// `getOption($option)`.
    fn get_option(&self, option: i64) -> Value;
}

impl MemcachedInterface for Memcached {
    fn add(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        Self::add(self, key, value, expiration)
    }

    fn cas(&self, cas_token: u64, key: &[u8], value: &Value, expiration: i64) -> bool {
        Self::cas(self, cas_token, key, value, expiration)
    }

    fn delete(&self, key: &[u8]) -> bool {
        Self::delete(self, key)
    }

    fn get(&self, key: &[u8]) -> Option<Value> {
        Self::get(self, key)
    }

    fn get_extended(&self, key: &[u8]) -> Option<(Value, u64)> {
        Self::get_extended(self, key)
    }

    fn get_result_code(&self) -> i64 {
        Self::get_result_code(self)
    }

    fn get_result_message(&self) -> String {
        Self::get_result_message(self).to_owned()
    }

    fn get_server_list(&self) -> Vec<Server> {
        Self::get_server_list(self)
    }

    fn get_option(&self, option: i64) -> Value {
        Self::get_option(self, option)
    }
}

/// `MemcachedStore`.
#[derive(Debug)]
pub struct MemcachedStore {
    memcached: Arc<dyn MemcachedInterface>,
    initial_ttl: i64,
}

/// `$value !== $token`, with PHP's `false` for a miss.
fn is_token(value: Option<&Value>, token: &str) -> bool {
    matches!(value, Some(Value::String(s)) if s.as_bytes() == token.as_bytes())
}

impl MemcachedStore {
    /// `MemcachedStore::isSupported()`: the client is here.
    pub const fn is_supported() -> bool {
        true
    }

    /// `new MemcachedStore($memcached, $initialTtl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a TTL under 1.
    pub fn new(memcached: Arc<dyn MemcachedInterface>, initial_ttl: i64) -> Result<Self> {
        if initial_ttl < 1 {
            return Err(Exception::invalid_argument(format!(
                "\"{CLASS}::__construct()\" expects a strictly positive TTL. Got {initial_ttl}."
            )));
        }
        Ok(Self {
            memcached,
            initial_ttl,
        })
    }

    /// `new MemcachedStore($memcached)`: locks of 300 seconds.
    ///
    /// # Errors
    ///
    /// None.
    pub fn with_memcached(memcached: Arc<dyn MemcachedInterface>) -> Result<Self> {
        Self::new(memcached, 300)
    }

    /// `getUniqueToken($key)`.
    fn unique_token(key: &Key) -> String {
        if !key.has_state(CLASS) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        match key.get_state(CLASS) {
            Some(Value::String(token)) => token.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }

    /// `getExpiration($ttl)`.
    fn expiration(ttl: i64) -> i64 {
        // memcached reads an expiration longer than 30 days as a Unix timestamp, which its text protocol parses as a 32-bit signed integer
        if ttl > 30 * 86400 {
            php::time().saturating_add(ttl).min(2_147_483_647)
        } else {
            ttl
        }
    }

    /// `getValueAndCas($key)`: `GET_EXTENDED` (php-memcached > 2.9.9);
    /// `(None, 0)` for `GET_ERROR_RETURN_VALUE`.
    fn value_and_cas(&self, key: &Key) -> (Option<Value>, u64) {
        match self.memcached.get_extended(&self.key_name(key)) {
            Some((value, cas)) => (Some(value), cas),
            None => (None, 0),
        }
    }

    /// `getKeyName($key)`: the name of the key in memcached, hashing the
    /// names that memcached rejects.
    ///
    /// Keys can't be longer than 250 bytes, prefix included. With the text
    /// protocol, they can't contain spaces or control characters, nor
    /// non-ASCII characters with php-memcached < 3.3 or its `verify_key`
    /// option. With the binary protocol, php-memcached only rejects "\n".
    fn key_name(&self, key: &Key) -> Vec<u8> {
        let name = key.to_string();
        let bytes = name.as_bytes();

        let invalid: fn(&u8) -> bool = if self
            .memcached
            .get_option(php_memcached::OPT_BINARY_PROTOCOL)
            .is_truthy()
        {
            |&b| b == b'\n'
        } else if php_memcached::constant("OPT_VERIFY_KEY")
            .is_some_and(|option| self.memcached.get_option(option).is_truthy())
        {
            |&b| !(0x21..=0x7e).contains(&b)
        } else {
            |&b| b <= 0x20 || b == 0x7f
        };

        let prefix_len = self
            .memcached
            .get_option(php_memcached::OPT_PREFIX_KEY)
            .to_php_string()
            .map_or(0, |prefix| prefix.as_bytes().len());
        if bytes.is_empty() || prefix_len + bytes.len() > 250 || bytes.iter().any(invalid) {
            return php::sha256_hex(bytes).into_bytes();
        }

        bytes.to_vec()
    }

    /// `putOffExpiration($key, $ttl)`.
    fn put_off(&self, key: &Key, ttl: f64) -> Result<()> {
        if ttl < 1.0 {
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!(
                    "\"{CLASS}::putOffExpiration()\" expects a TTL greater or equals to 1 second. Got {}.",
                    php::float_to_string(ttl)
                ),
            ));
        }

        // Interface defines a float value but Store required an integer.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "(int) ceil($ttl), as PHP converts it"
        )]
        let ttl = ttl.ceil() as i64;
        let expiration = Self::expiration(ttl);

        if !key.has_state(CLASS) {
            return Err(Exception::conflicted());
        }

        let token = Self::unique_token(key);

        let (value, cas) = self.value_and_cas(key);

        #[expect(
            clippy::cast_precision_loss,
            reason = "reduceLifetime() takes PHP's int TTL as a float"
        )]
        key.reduce_lifetime(ttl as f64);
        // Could happens when we ask a putOff after a timeout but in luck nobody steal the lock
        let code = self.memcached.get_result_code();
        if code == php_memcached::RES_NOTFOUND {
            if self.memcached.add(
                &self.key_name(key),
                &Value::from(token.as_str()),
                expiration,
            ) {
                return Ok(());
            }

            // no luck, with concurrency, someone else acquire the lock
            return Err(Exception::conflicted());
        }

        if code == php_memcached::RES_SERVER_MARKED_DEAD
            && self.memcached.get_server_list().len() > 1
        {
            // the failed server was just removed from the pool, the next attempt uses another one
            return Err(Exception::conflicted());
        }

        if code != php_memcached::RES_SUCCESS {
            return Err(Exception::with(
                ExceptionClass::LockStorage,
                self.memcached.get_result_message(),
                code,
                None,
            ));
        }

        // Someone else steal the lock
        if !is_token(value.as_ref(), &token) {
            return Err(Exception::conflicted());
        }

        if !self.memcached.cas(
            cas,
            &self.key_name(key),
            &Value::from(token.as_str()),
            expiration,
        ) {
            return Err(Exception::conflicted());
        }

        check_not_expired(self, key)
    }
}

impl PersistingStoreInterface for MemcachedStore {
    fn save(&self, key: &Key) -> Result<()> {
        let token = Self::unique_token(key);
        #[expect(
            clippy::cast_precision_loss,
            reason = "reduceLifetime() takes PHP's int TTL as a float"
        )]
        key.reduce_lifetime(self.initial_ttl as f64);
        if !self.memcached.add(
            &self.key_name(key),
            &Value::from(token),
            Self::expiration(self.initial_ttl),
        ) {
            // the lock is already acquired. It could be us. Let's try to put off.
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP passes the int TTL where a float is expected"
            )]
            self.put_off(key, self.initial_ttl as f64)?;
        }

        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let token = Self::unique_token(key);

        let (value, cas) = self.value_and_cas(key);

        if !is_token(value.as_ref(), &token) {
            // we are not the owner of the lock. Nothing to do.
            return Ok(());
        }

        // To avoid concurrency in deletion, the trick is to extends the TTL then deleting the key
        if !self
            .memcached
            .cas(cas, &self.key_name(key), &Value::from(token), 2)
        {
            // Someone steal our lock. It does not belongs to us anymore. Nothing to do.
            return Ok(());
        }

        // Now, we are the owner of the lock for 2 more seconds, we can delete it.
        self.memcached.delete(&self.key_name(key));
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let token = Self::unique_token(key);
        Ok(is_token(
            self.memcached.get(&self.key_name(key)).as_ref(),
            &token,
        ))
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        self.put_off(key, ttl)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
