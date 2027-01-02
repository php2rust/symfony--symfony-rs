//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\RedisSessionHandler.php
//! (feature `session`): sessions as Redis strings with a
//! time to live, over this crate's [`RedisConnection`] (`\Redis`,
//! `\RedisArray`, `\RedisCluster` or `\Predis\Client`; Relay is not
//! ported).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/RedisSessionHandler.php

use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::session::storage::handler::abstract_session_handler::{
    self, AbstractSessionHandler, Backend,
};
use symfony_http_foundation::session::storage::handler::{
    ClearableSessionHandlerInterface, ExistingSession, HandlerResult, SessionHandlerInterface,
    SessionUpdateTimestampHandlerInterface, Ttl, max_lifetime,
};

use super::{check_options, option};
use crate::php_redis::Redis;
use crate::redis_trait::{RedisConnection, predis_call};

/// `RedisSessionHandler::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\RedisSessionHandler";

/// `static $unlink` of `doDestroy()`: whether `UNLINK` is used, until a
/// call of it fails.
static UNLINK: AtomicBool = AtomicBool::new(true);

/// `RedisSessionHandler`.
#[derive(Debug)]
pub struct RedisSessionHandler {
    parent: AbstractSessionHandler,
    redis: RedisConnection,
    prefix: Vec<u8>,
    ttl: Option<Ttl>,
    existing_session: ExistingSession,
}

impl RedisSessionHandler {
    /// `new RedisSessionHandler($redis, $options)`: the options are
    /// `prefix` (`sf_s`) and `ttl` (seconds; a `\Closure` is given with
    /// [`RedisSessionHandler::with_ttl`]).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for another option.
    pub fn new(redis: RedisConnection, options: &PhpArray) -> HandlerResult<Self> {
        check_options(options, &["prefix", "ttl"])?;
        Ok(Self {
            parent: AbstractSessionHandler::default(),
            redis,
            prefix: option(options, "prefix").map_or_else(
                || b"sf_s".to_vec(),
                |prefix| {
                    prefix
                        .to_php_string()
                        .unwrap_or_default()
                        .as_bytes()
                        .to_vec()
                },
            ),
            ttl: option(options, "ttl")
                .map(|ttl| Ttl::Seconds(php2rs_compatibility_tools::value::numeric::int_cast(ttl))),
            existing_session: ExistingSession::default(),
        })
    }

    /// The `ttl` option as a `\Closure`.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Ttl) -> Self {
        self.ttl = Some(ttl);
        self
    }

    /// `$this->redis`, which upstream's tests read by reflection.
    pub const fn redis(&self) -> &RedisConnection {
        &self.redis
    }

    /// `$this->prefix`.
    pub fn prefix(&self) -> &[u8] {
        &self.prefix
    }

    /// `$this->ttl`.
    pub const fn ttl(&self) -> Option<&Ttl> {
        self.ttl.as_ref()
    }

    fn key(&self, session_id: &[u8]) -> Vec<u8> {
        [self.prefix.as_slice(), session_id].concat()
    }

    /// `shutdown()`: closes the connection when it connects again at its
    /// next use.
    pub fn shutdown(&self) {
        self.redis.reset_lazy_object();
    }

    /// `(int) $ttl` as an argument.
    fn ttl_argument(&self) -> Vec<u8> {
        max_lifetime(self.ttl.as_ref()).to_string().into_bytes()
    }
}

impl Backend for RedisSessionHandler {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        self.parent.read(self, session_id)
    }

    /// `doRead($sessionId)`: `false` for an error reply, `''` for a
    /// missing session.
    fn do_read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        let data = match self.redis.call("GET", &self.key(session_id), &[])? {
            Err(_) => return Ok(None),
            Ok(data) if data.is_truthy() => data.to_php_string().unwrap_or_default(),
            Ok(_) => PhpString::default(),
        };
        self.existing_session.set_read(session_id, data.as_bytes());
        Ok(Some(data))
    }

    /// `doWrite($sessionId, $data)`: `SETEX` with the time to live;
    /// `SET ... EX $ttl XX` for a session that existed when it was read.
    fn do_write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        let ttl = self.ttl_argument();
        let key = self.key(session_id);
        if !self.existing_session.is(session_id) {
            let result = self.redis.call("SETEX", &key, &[&ttl, data])?;
            return Ok(result.is_ok_and(|result| result.is_truthy()));
        }
        // A session destroyed after it was read, for example by a concurrent logout, must not be recreated
        let result = self.redis.call("SET", &key, &[data, b"EX", &ttl, b"XX"])?;
        Ok(result.is_ok())
    }

    /// `doDestroy($sessionId)`: `UNLINK`, or `DEL` once it failed.
    fn do_destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.existing_session.forget(session_id);
        let key = self.key(session_id);
        if UNLINK.load(Ordering::Relaxed) {
            let unlink = match self.redis.call("UNLINK", &key, &[]) {
                Ok(Ok(Value::Bool(false))) | Err(_) => false,
                Ok(_) => true,
            };
            UNLINK.store(unlink, Ordering::Relaxed);
        }
        if !UNLINK.load(Ordering::Relaxed) {
            // the reply of DEL is not checked
            let _ = self.redis.call("DEL", &key, &[])?;
        }
        Ok(true)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.parent.destroy(self, session_id)
    }
}

/// `clear()` on one server: deletes the keys of each `SCAN` round.
fn clear_server(
    server: &Redis,
    pattern: &[u8],
    del: impl Fn(&[Vec<u8>]) -> HandlerResult<Value>,
) -> HandlerResult<()> {
    let mut cursor = 0;
    loop {
        let keys = server.scan(&mut cursor, pattern, 1000)?;
        if !keys.is_empty() {
            del(&keys)?;
        }
        if cursor == 0 {
            return Ok(());
        }
    }
}

/// `clear()` on a `\Predis\Client`.
fn clear_predis(client: &predis::Client, pattern: &[u8]) -> HandlerResult<()> {
    let mut cursor = Value::Int(0);
    loop {
        let reply = predis_call(
            client,
            "SCAN",
            vec![
                cursor,
                Value::from("MATCH"),
                Value::String(PhpString::from(pattern)),
                Value::from("COUNT"),
                Value::Int(1000),
            ],
        )?;
        let Value::Array(reply) = reply else {
            return Ok(());
        };
        let part = |i: i64| reply.get(&Key::Int(i)).cloned().unwrap_or_default();
        let keys = part(1);
        if keys.is_truthy() {
            predis_call(client, "DEL", vec![keys])?;
        }
        cursor = part(0);
        if !cursor.is_truthy() {
            return Ok(());
        }
    }
}

impl ClearableSessionHandlerInterface for RedisSessionHandler {
    /// `clear()`: the keys with the prefix, on every server.
    fn clear(&self) -> HandlerResult<()> {
        let pattern = [self.prefix.as_slice(), b"*"].concat();
        match &self.redis {
            RedisConnection::Predis(client) => clear_predis(client, &pattern),
            RedisConnection::Cluster(cluster) => {
                for master in cluster.master_connections()? {
                    clear_server(&master, &pattern, |keys| cluster.del(keys))?;
                }
                Ok(())
            }
            RedisConnection::Array(array) => {
                for instance in array.hosts().iter().filter_map(|host| array.instance(host)) {
                    clear_server(instance, &pattern, |keys| instance.del(keys))?;
                }
                Ok(())
            }
            RedisConnection::Redis(redis) => clear_server(redis, &pattern, |keys| redis.del(keys)),
        }
    }
}

impl SessionHandlerInterface for RedisSessionHandler {
    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        Some(self)
    }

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
        Ok(true)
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

    fn gc(&self, _max_lifetime: i64) -> HandlerResult<Option<i64>> {
        Ok(Some(0))
    }

    fn as_update_timestamp(&self) -> Option<&dyn SessionUpdateTimestampHandlerInterface> {
        Some(self)
    }
}

impl SessionUpdateTimestampHandlerInterface for RedisSessionHandler {
    fn validate_id(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.validate_id(self, session_id))
    }

    /// `updateTimestamp($sessionId, $data)`: `EXPIRE` with the time to
    /// live; empty data destroys the session.
    fn update_timestamp(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        // PHP 8.6 calls updateTimestamp() instead of write() for a session that is still empty
        if data.is_empty() {
            return Backend::destroy(self, session_id);
        }
        let ttl = self.ttl_argument();
        let key = self.key(session_id);
        let Ok(result) = self.redis.call("EXPIRE", &key, &[&ttl])? else {
            return Ok(false);
        };
        if result.is_truthy() {
            return Ok(true);
        }
        // A concurrent logout may have removed the session since it was read.
        if !self.existing_session.is(session_id) {
            return Ok(false);
        }
        let exists = self.redis.call("EXISTS", &key, &[])?;
        Ok(matches!(exists, Ok(Value::Int(0))))
    }
}
