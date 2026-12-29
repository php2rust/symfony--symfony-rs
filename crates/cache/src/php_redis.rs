//! PHP's ext-redis `\Redis` class (phpredis), the part the Redis pools
//! call, on the `redis` crate; and Symfony's `RedisProxy`, the lazy
//! `\Redis` that connects on first use.
//!
//! The behaviour is phpredis 6.3's, learned by running it (image
//! `php2rust-cache-oracle:8.4.27-phpredis6.3.0`, which builds the
//! extension): replies become PHP values as phpredis gives them (a nil
//! is `false`, a status is `true`), an error reply gives `false` and
//! sets `getLastError()`, `OPT_PREFIX` is put before every key, and a
//! transport error is a thrown `RedisException`. `multi(Redis::PIPELINE)`
//! ... `exec()` is [`Redis::pipeline`], which sends the commands
//! together and gives one result each.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/RedisProxy.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::Throwable;
use redis::{ConnectionAddr, IntoConnectionInfo, RedisConnectionInfo};

use crate::marshaller::PhpException;

mod tls_options;

pub use tls_options::{TlsOptions, Verification};

/// `Redis::OPT_PREFIX`.
pub const OPT_PREFIX: i64 = 2;
/// `Redis::OPT_SCAN`.
pub const OPT_SCAN: i64 = 4;
/// `Redis::OPT_TCP_KEEPALIVE`.
pub const OPT_TCP_KEEPALIVE: i64 = 6;
/// `Redis::SCAN_PREFIX`: `scan()` puts the prefix before the pattern.
pub const SCAN_PREFIX: i64 = 2;

/// `\Redis::class`.
pub const REDIS_CLASS: &str = "Redis";
/// `RedisProxy::class`.
pub const REDIS_PROXY_CLASS: &str = "Symfony\\Component\\Cache\\Traits\\RedisProxy";

/// A `RedisException` with a message.
pub fn redis_exception(message: impl Into<String>) -> Throwable {
    PhpException::thrown("RedisException", message)
}

/// The text of an error of the redis crate, as PHP's `strerror()` gives
/// a system error: without Rust's " (os error N)".
fn error_text(e: &redis::RedisError) -> String {
    let text = e.to_string();
    match text.find(" (os error ") {
        Some(at) if text.ends_with(')') => text[..at].to_owned(),
        _ => text,
    }
}

/// An error reply as phpredis keeps it: `"ERR DB index is out of range"`.
fn server_error_text(e: &redis::ServerError) -> String {
    match e.details() {
        Some(details) => format!("{} {details}", e.code()),
        None => e.code().to_owned(),
    }
}

/// A reply as phpredis gives it; `Err` for an error reply.
fn php_value(value: redis::Value) -> Result<Value, String> {
    Ok(match value {
        redis::Value::Nil => Value::Bool(false),
        redis::Value::Int(i) => Value::Int(i),
        redis::Value::BulkString(bytes) => Value::String(PhpString::from(bytes)),
        redis::Value::Array(items) | redis::Value::Set(items) => {
            let mut array = PhpArray::new();
            for (item, i) in items.into_iter().zip(0_i64..) {
                array.insert(Key::Int(i), php_value(item).unwrap_or(Value::Bool(false)));
            }
            Value::Array(array)
        }
        redis::Value::Map(pairs) => {
            let mut array = PhpArray::new();
            for (k, v) in pairs {
                let k = php_value(k).unwrap_or(Value::Bool(false));
                let key = k.to_php_string().unwrap_or_default();
                array.insert(Key::from(key), php_value(v).unwrap_or(Value::Bool(false)));
            }
            Value::Array(array)
        }
        redis::Value::SimpleString(_) | redis::Value::Okay => Value::Bool(true),
        redis::Value::Double(f) => Value::Float(f),
        redis::Value::Boolean(b) => Value::Bool(b),
        redis::Value::VerbatimString { text, .. } => Value::String(PhpString::from(text)),
        redis::Value::Attribute { data, .. } => php_value(*data)?,
        redis::Value::ServerError(e) => return Err(server_error_text(&e)),
        other => Value::String(PhpString::from(format!("{other:?}"))),
    })
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The credentials of `AUTH`: a password, or a user and a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auth {
    Password(String),
    User(String, String),
}

/// Where to connect: a TCP host (with `tls://` for TLS) or a Unix socket.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectParams {
    /// The host, `tls://host`, or the socket's path.
    pub host: String,
    /// The TCP port; `0` for a socket.
    pub port: u16,
    /// The connect timeout in seconds; `0` waits as long as the system.
    pub timeout: f64,
    /// The read timeout in seconds; `0` waits as long as the system.
    pub read_timeout: f64,
    /// The credentials, sent with `AUTH` after connecting.
    pub auth: Option<Auth>,
    /// The `ssl` stream context of a `tls://` host.
    pub tls: TlsOptions,
}

/// One command: its name and arguments, with the positions of the
/// arguments that are keys (`OPT_PREFIX` goes before them).
#[derive(Debug, Clone)]
pub struct Command {
    pub name: &'static str,
    pub args: Vec<Vec<u8>>,
    pub keys: Vec<usize>,
}

impl Command {
    /// A command whose arguments are all keys.
    pub fn keys(name: &'static str, keys: impl IntoIterator<Item = Vec<u8>>) -> Self {
        let args: Vec<Vec<u8>> = keys.into_iter().collect();
        Self {
            name,
            keys: (0..args.len()).collect(),
            args,
        }
    }

    /// `set($key, $value)`.
    pub fn set(key: &[u8], value: &[u8]) -> Self {
        Self {
            name: "SET",
            args: vec![key.to_vec(), value.to_vec()],
            keys: vec![0],
        }
    }

    /// `setEx($key, $ttl, $value)`.
    pub fn set_ex(key: &[u8], ttl: i64, value: &[u8]) -> Self {
        Self {
            name: "SETEX",
            args: vec![key.to_vec(), ttl.to_string().into_bytes(), value.to_vec()],
            keys: vec![0],
        }
    }

    /// `eval($script, $args, $numKeys)`: the first `num_keys` arguments
    /// are keys.
    pub fn eval(script: &str, args: Vec<Vec<u8>>, num_keys: usize) -> Self {
        let mut all = vec![
            script.as_bytes().to_vec(),
            num_keys.to_string().into_bytes(),
        ];
        all.extend(args);
        Self {
            name: "EVAL",
            args: all,
            keys: (2..2 + num_keys).collect(),
        }
    }

    /// Any command, with no key.
    pub fn raw(name: &'static str, args: impl IntoIterator<Item = Vec<u8>>) -> Self {
        Self {
            name,
            args: args.into_iter().collect(),
            keys: Vec::new(),
        }
    }
}

/// The state of a connection.
struct State {
    connection: Option<redis::Connection>,
    params: Option<ConnectParams>,
    db: i64,
    prefix: Option<Vec<u8>>,
    scan: i64,
    tcp_keepalive: i64,
    last_error: Option<String>,
}

impl State {
    fn new() -> Self {
        Self {
            connection: None,
            params: None,
            db: 0,
            prefix: None,
            scan: 0,
            tcp_keepalive: 0,
            last_error: None,
        }
    }
}

/// Builds the connected `\Redis` of a [`Redis::lazy`] proxy.
pub type Initializer = Box<dyn Fn() -> Result<Redis, Throwable> + Send + Sync>;

/// PHP's `\Redis`, or Symfony's lazy `RedisProxy` of it.
pub struct Redis {
    state: Mutex<State>,
    /// The initializer of a `RedisProxy` that has not connected yet.
    initializer: Mutex<Option<Initializer>>,
    /// The initializer that ran, for [`Self::reset_lazy_object`].
    used_initializer: Mutex<Option<Initializer>>,
    proxy: bool,
}

impl std::fmt::Debug for Redis {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(self.class()).finish_non_exhaustive()
    }
}

impl Default for Redis {
    fn default() -> Self {
        Self::new()
    }
}

impl Redis {
    /// `new \Redis()`: not connected.
    pub fn new() -> Self {
        Self {
            state: Mutex::new(State::new()),
            initializer: Mutex::new(None),
            used_initializer: Mutex::new(None),
            proxy: false,
        }
    }

    /// `RedisProxy::createLazyProxy($initializer)`: a `\Redis` that runs
    /// the initializer on first use and then is the `\Redis` it gives.
    pub fn lazy(initializer: Initializer) -> Self {
        Self {
            state: Mutex::new(State::new()),
            initializer: Mutex::new(Some(initializer)),
            used_initializer: Mutex::new(None),
            proxy: true,
        }
    }

    /// A `\Redis` that connects on first use, as the instances of a
    /// `\RedisArray` with `lazy_connect` do.
    pub fn lazy_connect(initializer: Initializer) -> Self {
        Self {
            proxy: false,
            ..Self::lazy(initializer)
        }
    }

    /// `get_class()`: `Redis`, or `RedisProxy` for a lazy one.
    pub const fn class(&self) -> &'static str {
        if self.proxy {
            REDIS_PROXY_CLASS
        } else {
            REDIS_CLASS
        }
    }

    /// `isLazyObjectInitialized()`: whether the initializer of a lazy
    /// proxy ran.
    pub fn is_lazy_object_initialized(&self) -> bool {
        lock(&self.initializer).is_none()
    }

    /// `resetLazyObject()` of a `RedisProxy`: drops the connection, so that
    /// the proxy connects again when used next. A `\Redis` that is not
    /// such a proxy stays connected.
    pub fn reset_lazy_object(&self) {
        if !self.proxy {
            return;
        }
        let mut initializer = lock(&self.initializer);
        let used_initializer = lock(&self.used_initializer).take();
        if let Some(init) = used_initializer {
            *lock(&self.state) = State::new();
            *initializer = Some(init);
        }
    }

    /// Runs the initializer of a lazy proxy, once.
    fn initialize(&self) -> Result<MutexGuard<'_, State>, Throwable> {
        let mut initializer = lock(&self.initializer);
        if let Some(init) = initializer.take() {
            let redis = match init() {
                Ok(redis) => redis,
                Err(e) => {
                    *initializer = Some(init);
                    return Err(e);
                }
            };
            *lock(&self.used_initializer) = Some(init);
            let state = std::mem::replace(&mut *lock(&redis.state), State::new());
            let mut own = lock(&self.state);
            // options set on the proxy before it connected are kept
            let prefix = own.prefix.take();
            let scan = own.scan;
            *own = state;
            if prefix.is_some() {
                own.prefix = prefix;
            }
            if scan != 0 {
                own.scan = scan;
            }
            return Ok(own);
        }
        drop(initializer);
        Ok(lock(&self.state))
    }

    /// `connect($host, $port, $timeout, ..., ['auth' => $auth])`.
    ///
    /// # Errors
    ///
    /// The `RedisException` of phpredis: the system's message for a
    /// failed connection, `Could not authenticate '<reply>'` for a
    /// refused `AUTH`.
    pub fn connect(&self, params: ConnectParams) -> Result<bool, Throwable> {
        let tls_host = params.host.strip_prefix("tls://");
        let addr = if let Some(host) = tls_host {
            ConnectionAddr::TcpTls {
                host: host.to_owned(),
                port: params.port,
                insecure: params.tls.is_insecure(),
                tls_params: None,
            }
        } else if params.port == 0 || params.host.starts_with('/') {
            unix_addr(&params.host)?
        } else {
            ConnectionAddr::Tcp(params.host.clone(), params.port)
        };
        let info = addr
            .into_connection_info()
            .map_err(|e| redis_exception(error_text(&e)))?
            .set_redis_settings(RedisConnectionInfo::default().set_skip_set_lib_name());
        let client = if tls_host.is_some() {
            params.tls.client(info)?
        } else {
            redis::Client::open(info).map_err(|e| redis_exception(error_text(&e)))?
        };
        let mut connection = if params.timeout > 0.0 {
            client.get_connection_with_timeout(Duration::from_secs_f64(params.timeout))
        } else {
            client.get_connection()
        }
        .map_err(|e| redis_exception(error_text(&e)))?;
        if params.read_timeout > 0.0 {
            connection
                .set_read_timeout(Some(Duration::from_secs_f64(params.read_timeout)))
                .map_err(|e| redis_exception(error_text(&e)))?;
        }
        if let Some(auth) = &params.auth {
            let mut cmd = redis::cmd("AUTH");
            match auth {
                Auth::Password(password) => cmd.arg(password),
                Auth::User(user, password) => cmd.arg(user).arg(password),
            };
            let mut pipe = redis::pipe();
            pipe.ignore_errors().add_command(cmd);
            let reply: redis::Value = pipe
                .query(&mut connection)
                .map_err(|e| redis_exception(error_text(&e)))?;
            if let redis::Value::Array(mut replies) = reply
                && let Some(redis::Value::ServerError(e)) = replies.pop()
            {
                return Err(redis_exception(format!(
                    "Could not authenticate '{}'",
                    server_error_text(&e)
                )));
            }
        }
        let mut state = lock(&self.state);
        state.connection = Some(connection);
        state.params = Some(params);
        state.db = 0;
        state.last_error = None;
        Ok(true)
    }

    /// `isConnected()`.
    pub fn is_connected(&self) -> bool {
        lock(&self.state).connection.is_some()
    }

    /// `getDbNum()`.
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn get_db_num(&self) -> Result<i64, Throwable> {
        Ok(self.initialize()?.db)
    }

    /// `getTimeout()`.
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn get_timeout(&self) -> Result<f64, Throwable> {
        Ok(self
            .initialize()?
            .params
            .as_ref()
            .map_or(0.0, |p| p.timeout))
    }

    /// `getReadTimeout()`.
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn get_read_timeout(&self) -> Result<f64, Throwable> {
        Ok(self
            .initialize()?
            .params
            .as_ref()
            .map_or(0.0, |p| p.read_timeout))
    }

    /// `getAuth()`.
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn get_auth(&self) -> Result<Option<Auth>, Throwable> {
        Ok(self
            .initialize()?
            .params
            .as_ref()
            .and_then(|p| p.auth.clone()))
    }

    /// `getLastError()`.
    pub fn get_last_error(&self) -> Option<String> {
        lock(&self.state).last_error.clone()
    }

    /// `clearLastError()`.
    pub fn clear_last_error(&self) {
        lock(&self.state).last_error = None;
    }

    /// `getOption($option)`: `OPT_PREFIX` (a string or `null`), `OPT_SCAN`
    /// and `OPT_TCP_KEEPALIVE` (ints); other options are `false`.
    pub fn get_option(&self, option: i64) -> Value {
        let state = lock(&self.state);
        match option {
            OPT_PREFIX => state
                .prefix
                .as_ref()
                .map_or(Value::Null, |p| Value::String(PhpString::from(p.clone()))),
            OPT_SCAN => Value::Int(state.scan),
            OPT_TCP_KEEPALIVE => Value::Int(state.tcp_keepalive),
            _ => Value::Bool(false),
        }
    }

    /// `setOption($option, $value)`; `false` for an option that is not
    /// ported.
    pub fn set_option(&self, option: i64, value: &Value) -> bool {
        let mut state = lock(&self.state);
        match option {
            OPT_PREFIX => {
                let prefix = value.to_php_string().unwrap_or_default();
                state.prefix = (!prefix.as_bytes().is_empty()).then(|| prefix.as_bytes().to_vec());
                true
            }
            OPT_SCAN => {
                state.scan = php2rs_compatibility_tools::value::ops::to_int(value);
                true
            }
            OPT_TCP_KEEPALIVE => {
                state.tcp_keepalive = php2rs_compatibility_tools::value::ops::to_int(value);
                true
            }
            _ => false,
        }
    }

    /// The prefix of the keys (`OPT_PREFIX`).
    pub fn prefix(&self) -> Vec<u8> {
        lock(&self.state).prefix.clone().unwrap_or_default()
    }

    /// Runs commands together (`multi(Redis::PIPELINE)` ... `exec()`):
    /// one result each, `false` for an error reply (whose text becomes
    /// `getLastError()`).
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error, or what connecting a
    /// lazy proxy throws.
    pub fn pipeline(&self, commands: &[Command]) -> Result<Vec<Value>, Throwable> {
        let mut state = self.initialize()?;
        let prefix = state.prefix.clone().unwrap_or_default();
        let Some(connection) = state.connection.as_mut() else {
            return Err(redis_exception("Redis server went away"));
        };
        let mut pipe = redis::pipe();
        pipe.ignore_errors();
        for command in commands {
            let mut cmd = redis::cmd(command.name);
            for (i, arg) in command.args.iter().enumerate() {
                if command.keys.contains(&i) {
                    let mut key = prefix.clone();
                    key.extend_from_slice(arg);
                    cmd.arg(key);
                } else {
                    cmd.arg(arg.as_slice());
                }
            }
            pipe.add_command(cmd);
        }
        let reply: redis::Value = pipe
            .query(connection)
            .map_err(|e| redis_exception(error_text(&e)))?;
        let replies = match reply {
            redis::Value::Array(replies) => replies,
            other => vec![other],
        };
        let mut results = Vec::with_capacity(replies.len());
        for reply in replies {
            match php_value(reply) {
                Ok(value) => results.push(value),
                Err(error) => {
                    state.last_error = Some(error);
                    results.push(Value::Bool(false));
                }
            }
        }
        Ok(results)
    }

    /// One command: its result, `false` for an error reply.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn command(&self, command: &Command) -> Result<Value, Throwable> {
        Ok(self
            .pipeline(std::slice::from_ref(command))?
            .pop()
            .unwrap_or(Value::Bool(false)))
    }

    /// `select($db)`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn select(&self, db: i64) -> Result<bool, Throwable> {
        let ok = self
            .command(&Command::raw("SELECT", [db.to_string().into_bytes()]))?
            .is_truthy();
        if ok {
            lock(&self.state).db = db;
        }
        Ok(ok)
    }

    /// `mget($keys)`: the values, `false` for a missing key.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn mget(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        self.command(&Command::keys("MGET", keys.iter().cloned()))
    }

    /// `get($key)`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn get(&self, key: &[u8]) -> Result<Value, Throwable> {
        self.command(&Command::keys("GET", [key.to_vec()]))
    }

    /// `set($key, $value)`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn set(&self, key: &[u8], value: &[u8]) -> Result<Value, Throwable> {
        self.command(&Command::set(key, value))
    }

    /// `exists($key)`: the number of keys that exist.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn exists(&self, key: &[u8]) -> Result<Value, Throwable> {
        self.command(&Command::keys("EXISTS", [key.to_vec()]))
    }

    /// `unlink($keys)`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn unlink(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        self.command(&Command::keys("UNLINK", keys.iter().cloned()))
    }

    /// `del($keys)`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn del(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        self.command(&Command::keys("DEL", keys.iter().cloned()))
    }

    /// `flushDb()`.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn flush_db(&self) -> Result<bool, Throwable> {
        Ok(self.command(&Command::raw("FLUSHDB", []))?.is_truthy())
    }

    /// `scan($cursor, $pattern, $count)`: the keys of one round, the
    /// cursor updated (`0` once the iteration is over). With
    /// `SCAN_PREFIX` in `OPT_SCAN`, the prefix goes before the pattern.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn scan(
        &self,
        cursor: &mut i64,
        pattern: &[u8],
        count: i64,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let (prefix, scan) = {
            let state = self.initialize()?;
            (state.prefix.clone().unwrap_or_default(), state.scan)
        };
        let mut full = if scan & SCAN_PREFIX == 0 {
            Vec::new()
        } else {
            prefix
        };
        full.extend_from_slice(pattern);
        let reply = self.command(&Command::raw(
            "SCAN",
            [
                cursor.to_string().into_bytes(),
                b"MATCH".to_vec(),
                full,
                b"COUNT".to_vec(),
                count.to_string().into_bytes(),
            ],
        ))?;
        let Value::Array(reply) = reply else {
            *cursor = 0;
            return Ok(Vec::new());
        };
        let mut parts = reply.iter().map(|(_, v)| v);
        *cursor = parts
            .next()
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
        Ok(match parts.next() {
            Some(Value::Array(keys)) => keys
                .iter()
                .filter_map(|(_, k)| k.to_php_string().map(|s| s.as_bytes().to_vec()))
                .collect(),
            _ => Vec::new(),
        })
    }

    /// `info($section)`: the fields of the reply.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub fn info(&self, section: Option<&str>) -> Result<PhpArray, Throwable> {
        let reply = self.command(&Command::raw(
            "INFO",
            section.map(|s| s.as_bytes().to_vec()),
        ))?;
        let mut info = PhpArray::new();
        let text = reply.to_php_string().unwrap_or_default();
        for line in text.as_bytes().split(|&c| c == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() || line.starts_with(b"#") {
                continue;
            }
            if let Some(at) = line.iter().position(|&c| c == b':') {
                let value = &line[at + 1..];
                let value = std::str::from_utf8(value)
                    .ok()
                    .and_then(|v| v.parse::<i64>().ok())
                    .map_or_else(
                        || Value::String(PhpString::from(value.to_vec())),
                        Value::Int,
                    );
                info.insert(Key::from(PhpString::from(line[..at].to_vec())), value);
            }
        }
        Ok(info)
    }
}

/// `RedisSentinel` of phpredis 6.3: a connection to a Sentinel, made
/// when the first command runs (as phpredis does).
pub struct RedisSentinel {
    params: ConnectParams,
    redis: Redis,
}

impl RedisSentinel {
    /// `new RedisSentinel(['host' => ..., 'port' => ..., 'auth' => ...])`.
    #[must_use]
    pub fn new(params: ConnectParams) -> Self {
        Self {
            params,
            redis: Redis::new(),
        }
    }

    /// `getMasterAddrByName($name)`: the host and port of the master,
    /// `None` (PHP's `false`) when the Sentinel does not know it.
    ///
    /// # Errors
    ///
    /// A `RedisException` when the Sentinel cannot be reached.
    pub fn get_master_addr_by_name(&self, name: &str) -> Result<Option<(String, u16)>, Throwable> {
        if !self.redis.is_connected() {
            self.redis.connect(self.params.clone())?;
        }
        let reply = self.redis.command(&Command::raw(
            "SENTINEL",
            [
                b"get-master-addr-by-name".to_vec(),
                name.as_bytes().to_vec(),
            ],
        ))?;
        let Value::Array(address) = reply else {
            return Ok(None);
        };
        let mut parts = address.iter().map(|(_, v)| v);
        let (Some(host), Some(port)) = (parts.next(), parts.next()) else {
            return Ok(None);
        };
        let host = host.to_php_string().unwrap_or_default();
        let host = String::from_utf8_lossy(host.as_bytes()).into_owned();
        let port = u16::try_from(php2rs_compatibility_tools::value::ops::to_int(port)).unwrap_or(0);
        Ok(Some((host, port)))
    }
}

#[cfg(unix)]
#[expect(clippy::unnecessary_wraps, reason = "the other systems refuse sockets")]
fn unix_addr(path: &str) -> Result<ConnectionAddr, Throwable> {
    Ok(ConnectionAddr::Unix(std::path::PathBuf::from(path)))
}

#[cfg(not(unix))]
fn unix_addr(_path: &str) -> Result<ConnectionAddr, Throwable> {
    Err(redis_exception(
        "Unix sockets are not supported on this system",
    ))
}

/// A shared `\Redis`.
pub type SharedRedis = Arc<Redis>;
