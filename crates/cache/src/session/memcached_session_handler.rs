//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\MemcachedSessionHandler.php
//! (feature `session`): sessions as Memcached items,
//! over a [`MemcachedInterface`]: this crate's ext-memcached client, or
//! a test's mock.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/MemcachedSessionHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_http_foundation::session::storage::handler::abstract_session_handler::{
    self, AbstractSessionHandler, Backend,
};
use symfony_http_foundation::session::storage::handler::{
    ExistingSession, HandlerResult, SessionHandlerInterface,
    SessionUpdateTimestampHandlerInterface, Ttl, max_lifetime,
};

use super::{check_options, option};
use crate::php_memcached::{self, Memcached};

/// `MemcachedSessionHandler::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\MemcachedSessionHandler";

/// The `\Memcached` methods the handler calls.
pub trait MemcachedInterface: Send + Sync + std::fmt::Debug {
    /// `get($key)`: `None` for `false`.
    fn get(&self, key: &[u8]) -> Option<Value>;
    /// `getResultCode()`.
    fn get_result_code(&self) -> i64;
    /// `set($key, $value, $expiration)`.
    fn set(&self, key: &[u8], value: &Value, expiration: i64) -> bool;
    /// `replace($key, $value, $expiration)`.
    fn replace(&self, key: &[u8], value: &Value, expiration: i64) -> bool;
    /// `touch($key, $expiration)`.
    fn touch(&self, key: &[u8], expiration: i64) -> bool;
    /// `delete($key)`.
    fn delete(&self, key: &[u8]) -> bool;
    /// `quit()`.
    fn quit(&self) -> bool;
}

impl MemcachedInterface for Memcached {
    fn get(&self, key: &[u8]) -> Option<Value> {
        Self::get(self, key)
    }

    fn get_result_code(&self) -> i64 {
        Self::get_result_code(self)
    }

    fn set(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        Self::set(self, key, value, expiration)
    }

    fn replace(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        Self::replace(self, key, value, expiration)
    }

    fn touch(&self, key: &[u8], expiration: i64) -> bool {
        Self::touch(self, key, expiration)
    }

    fn delete(&self, key: &[u8]) -> bool {
        Self::delete(self, key)
    }

    fn quit(&self) -> bool {
        Self::quit(self)
    }
}

/// 30 days: a longer relative time to live is a Unix time for memcached.
const MAX_RELATIVE_TTL: i64 = 60 * 60 * 24 * 30;

/// `MemcachedSessionHandler`.
#[derive(Debug)]
pub struct MemcachedSessionHandler {
    parent: AbstractSessionHandler,
    memcached: Arc<dyn MemcachedInterface>,
    ttl: Option<Ttl>,
    prefix: Vec<u8>,
    existing_session: ExistingSession,
}

impl MemcachedSessionHandler {
    /// `new MemcachedSessionHandler($memcached, $options)`: the options
    /// are `prefix` (`sf2s`) and `expiretime` or `ttl` (seconds; a
    /// `\Closure` is given with [`MemcachedSessionHandler::with_ttl`]).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another option.
    pub fn new(memcached: Arc<dyn MemcachedInterface>, options: &PhpArray) -> HandlerResult<Self> {
        check_options(options, &["prefix", "expiretime", "ttl"])?;
        Ok(Self {
            parent: AbstractSessionHandler::default(),
            memcached,
            ttl: option(options, "expiretime")
                .or_else(|| option(options, "ttl"))
                .map(|ttl| Ttl::Seconds(php2rs_compatibility_tools::value::numeric::int_cast(ttl))),
            prefix: option(options, "prefix").map_or_else(
                || b"sf2s".to_vec(),
                |prefix| {
                    prefix
                        .to_php_string()
                        .unwrap_or_default()
                        .as_bytes()
                        .to_vec()
                },
            ),
            existing_session: ExistingSession::default(),
        })
    }

    /// The `ttl` option as a `\Closure`.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Ttl) -> Self {
        self.ttl = Some(ttl);
        self
    }

    /// `$this->prefix`.
    pub fn prefix(&self) -> &[u8] {
        &self.prefix
    }

    /// `$this->ttl`.
    pub const fn ttl(&self) -> Option<&Ttl> {
        self.ttl.as_ref()
    }

    /// `getMemcached()`.
    pub fn get_memcached(&self) -> &Arc<dyn MemcachedInterface> {
        &self.memcached
    }

    fn key(&self, session_id: &[u8]) -> Vec<u8> {
        [self.prefix.as_slice(), session_id].concat()
    }

    /// `getCompatibleTtl()`.
    fn get_compatible_ttl(&self) -> i64 {
        let ttl = max_lifetime(self.ttl.as_ref());
        // If the relative TTL that is used exceeds 30 days, memcached will treat the value as Unix time.
        // We have to convert it to an absolute Unix time at this point, to make sure the TTL is correct.
        // Memcached's text protocol parses that Unix time as a 32-bit signed integer.
        if ttl > MAX_RELATIVE_TTL {
            return ttl.saturating_add(time()).min(i64::from(i32::MAX));
        }
        ttl
    }
}

impl Backend for MemcachedSessionHandler {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        self.parent.read(self, session_id)
    }

    /// `doRead($sessionId)`: `false` when the get failed, `''` for a
    /// missing session.
    fn do_read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        let data = self.memcached.get(&self.key(session_id));
        if data.is_none() && self.memcached.get_result_code() != php_memcached::RES_NOTFOUND {
            return Ok(None);
        }
        let data = match data {
            Some(data) if data.is_truthy() => data.to_php_string().unwrap_or_default(),
            _ => PhpString::default(),
        };
        self.existing_session.set_read(session_id, data.as_bytes());
        Ok(Some(data))
    }

    fn do_write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        let key = self.key(session_id);
        let data = Value::String(PhpString::from(data));
        let ttl = self.get_compatible_ttl();
        if !self.existing_session.is(session_id) {
            return Ok(self.memcached.set(&key, &data, ttl));
        }
        // A session destroyed after it was read, for example by a concurrent logout, must not be recreated
        Ok(self.memcached.replace(&key, &data, ttl)
            || self.memcached.get_result_code() == php_memcached::RES_NOTSTORED)
    }

    fn do_destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.existing_session.forget(session_id);
        let result = self.memcached.delete(&self.key(session_id));
        Ok(result || self.memcached.get_result_code() == php_memcached::RES_NOTFOUND)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.parent.destroy(self, session_id)
    }
}

impl SessionHandlerInterface for MemcachedSessionHandler {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn write_class(&self) -> String {
        abstract_session_handler::CLASS.to_owned()
    }

    fn open(&self, save_path: &[u8], session_name: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.open(save_path, session_name))
    }

    fn close(&self) -> HandlerResult<bool> {
        Ok(self.memcached.quit())
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        Backend::read(self, session_id)
    }

    fn write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        self.parent.write(self, session_id, data)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Backend::destroy(self, session_id)
    }

    /// `gc($maxlifetime)`: not required here because memcached will auto
    /// expire the records anyhow.
    fn gc(&self, _max_lifetime: i64) -> HandlerResult<Option<i64>> {
        Ok(Some(0))
    }

    fn as_update_timestamp(&self) -> Option<&dyn SessionUpdateTimestampHandlerInterface> {
        Some(self)
    }
}

impl SessionUpdateTimestampHandlerInterface for MemcachedSessionHandler {
    fn validate_id(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.validate_id(self, session_id))
    }

    fn update_timestamp(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        // PHP 8.6 calls updateTimestamp() instead of write() for a session that is still empty
        if data.is_empty() {
            return Backend::destroy(self, session_id);
        }
        self.memcached
            .touch(&self.key(session_id), self.get_compatible_ttl());
        Ok(true)
    }
}
