//! [`RedisClient`]: the methods of ext-redis' `\Redis` and `\RedisCluster`
//! that the Redis transport calls, as one trait.
//!
//! Upstream's `Connection` takes a `\Redis`, a `\RedisCluster` or a
//! `\Relay\Relay` object and calls its methods; its tests give it mocks of
//! those classes. Here the connection calls a [`RedisClient`], which
//! [`PhpRedis`](super::php_redis::PhpRedis) implements on symfony/cache's
//! port of ext-redis, and which the tests mock. The values are the PHP
//! values ext-redis returns (`false` for a failed command, with the
//! server's error in `getLastError()`), and an error is the thrown
//! `RedisException` or `RedisClusterException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_messenger::exception::{Throwable, ThrowableInterface};

/// What a method of the client returns, or the exception it throws.
pub type RedisResult<T> = std::result::Result<T, Throwable>;

/// `Redis::OPT_SERIALIZER`.
pub const OPT_SERIALIZER: i64 = 1;
/// `Redis::SERIALIZER_NONE`.
pub const SERIALIZER_NONE: i64 = 0;
/// `Redis::SERIALIZER_PHP`.
pub const SERIALIZER_PHP: i64 = 1;

/// The arguments of `connect()` and `pconnect()`: `$host, $port, $timeout,
/// $persistentId, $retryInterval, $readTimeout, $context`.
#[derive(Debug, Clone, PartialEq)]
pub struct ConnectArgs {
    /// The host (`tls://host` for TLS) or the path of a Unix socket.
    pub host: String,
    /// The TCP port; `0` for a socket.
    pub port: i64,
    /// The connect timeout in seconds; `0.0` waits as long as the system.
    pub timeout: f64,
    /// The persistent id (`pconnect()`), or `null`.
    pub persistent_id: Option<String>,
    /// The retry interval in milliseconds.
    pub retry_interval: i64,
    /// The read timeout in seconds; `0.0` waits as long as the system.
    pub read_timeout: f64,
    /// The `$context` array: `['stream' => $ssl]`.
    pub context: PhpArray,
}

/// A command that adds a message, for [`RedisClient::pipeline`].
#[derive(Debug, Clone, PartialEq)]
pub enum AddCommand {
    /// `xadd($key, '*', $values)`, or with `$maxLen, $approx`.
    XAdd {
        key: String,
        values: PhpArray,
        max_len: Option<(i64, bool)>,
    },
    /// `rawCommand('ZADD', ...$args)`, with the key as its first argument.
    ZAdd { key: String, args: Vec<Value> },
}

impl AddCommand {
    /// Sends the command on its own.
    ///
    /// # Errors
    ///
    /// What the client throws.
    pub fn send(&self, redis: &dyn RedisClient) -> RedisResult<Value> {
        match self {
            Self::XAdd {
                key,
                values,
                max_len,
            } => redis.xadd(key, "*", values, *max_len),
            Self::ZAdd { key, args } => redis.raw_command(key, "ZADD", args),
        }
    }
}

/// The methods of `\Redis` (and `\RedisCluster`) that the transport calls.
pub trait RedisClient: Send + Sync {
    /// `$redis instanceof \RedisCluster`.
    fn is_cluster(&self) -> bool {
        false
    }

    /// `isConnected()`.
    fn is_connected(&self) -> bool;

    /// `connect(...)`, or `pconnect(...)` when `persistent` is true.
    ///
    /// # Errors
    ///
    /// The `RedisException` of a connection that failed.
    fn connect(&self, persistent: bool, args: &ConnectArgs) -> RedisResult<bool>;

    /// `setOption($option, $value)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn set_option(&self, option: i64, value: &Value) -> RedisResult<bool>;

    /// `auth($credentials)`: a password, or `[user, password]`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn auth(&self, credentials: &Value) -> RedisResult<bool>;

    /// `select($db)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn select(&self, db: i64) -> RedisResult<bool>;

    /// `getLastError()`.
    fn get_last_error(&self) -> Option<String>;

    /// `clearLastError()`.
    fn clear_last_error(&self);

    /// `xadd($key, $id, $values)`, or with `$maxLen, $approx` when
    /// `max_len` is given.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xadd(
        &self,
        key: &str,
        id: &str,
        values: &PhpArray,
        max_len: Option<(i64, bool)>,
    ) -> RedisResult<Value>;

    /// `xreadgroup($group, $consumer, $streams, $count, $block)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xreadgroup(
        &self,
        group: &str,
        consumer: &str,
        streams: &PhpArray,
        count: i64,
        block: i64,
    ) -> RedisResult<Value>;

    /// `xpending($key, $group, $start, $end, $count)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xpending(
        &self,
        key: &str,
        group: &str,
        start: &str,
        end: &str,
        count: i64,
    ) -> RedisResult<Value>;

    /// `xclaim($key, $group, $consumer, $minIdle, $ids, $options)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xclaim(
        &self,
        key: &str,
        group: &str,
        consumer: &str,
        min_idle: i64,
        ids: &[String],
        options: &[&str],
    ) -> RedisResult<Value>;

    /// `xack($key, $group, $ids)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xack(&self, key: &str, group: &str, ids: &[String]) -> RedisResult<Value>;

    /// `xdel($key, $ids)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xdel(&self, key: &str, ids: &[String]) -> RedisResult<Value>;

    /// `xgroup($operation, $key, $group, $id, $mkstream)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xgroup(
        &self,
        operation: &str,
        key: &str,
        group: &str,
        id: &Value,
        mkstream: bool,
    ) -> RedisResult<Value>;

    /// `xinfo($operation, $key)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xinfo(&self, operation: &str, key: &str) -> RedisResult<Value>;

    /// `xRange($key, $start, $end)`, or with `$count` when given.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xrange(&self, key: &str, start: &str, end: &str, count: Option<i64>) -> RedisResult<Value>;

    /// `xRevRange($key, $end, $start, $count)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn xrevrange(&self, key: &str, end: &str, start: &str, count: i64) -> RedisResult<Value>;

    /// `pipeline()`, the commands, and `exec()`: the result of each
    /// command (an `Err` is an exception object among them, as Relay gives
    /// for an error reply), or `None` when `exec()` does not return an
    /// array. A client that throws has discarded its pipeline (upstream
    /// calls `discard()` when `getMode()` is not `ATOMIC`).
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn pipeline(&self, commands: &[AddCommand]) -> RedisResult<Option<Vec<RedisResult<Value>>>>;

    /// `rawCommand($command, ...$args)`; `\RedisCluster` takes the key
    /// whose node runs the command first: `rawCommand($key, $command,
    /// ...$args)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn raw_command(&self, key: &str, command: &str, args: &[Value]) -> RedisResult<Value>;

    /// `eval($script, $args, $numKeys)`: the first `num_keys` arguments
    /// are the keys.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn eval(&self, script: &str, args: &[Value], num_keys: usize) -> RedisResult<Value>;

    /// `unlink(...$keys)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn unlink(&self, keys: &[&str]) -> RedisResult<Value>;

    /// `del(...$keys)`.
    ///
    /// # Errors
    ///
    /// What the client throws.
    fn del(&self, keys: &[&str]) -> RedisResult<Value>;
}

/// A shared client.
pub type Client = Arc<dyn RedisClient>;

/// `$e instanceof \RedisException || $e instanceof \RedisClusterException
/// || $e instanceof \Relay\Exception`: what the connection turns into a
/// `TransportException`.
pub fn is_redis_exception(e: &Throwable) -> bool {
    is_a(&**e, "RedisException")
        || is_a(&**e, "RedisClusterException")
        || is_a(&**e, "Relay\\Exception")
}

fn is_a(e: &dyn ThrowableInterface, class: &str) -> bool {
    e.is_a(class)
}
