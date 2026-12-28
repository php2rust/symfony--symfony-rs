//! `RedisStore`: write and read locks in a Redis sorted set, one per
//! resource, changed by Lua scripts.
//!
//! The connection is one of symfony/cache's (`\Redis`, `RedisProxy`,
//! `\RedisArray`, `\RedisCluster` or a `\Predis\Client`), as
//! `AbstractAdapter::createConnection()` makes it; Relay is not ported.
//! The scripts are upstream's text, byte for byte (`redis_store/*.lua`),
//! so their SHA-1 is the one PHP sends with `EVALSHA`.
//!
//! Upstream: symfony/lock Store/RedisStore.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::Value;
use symfony_cache::marshaller::PhpException;
use symfony_cache::php_redis::{Command, Redis};
use symfony_cache::redis_trait::RedisConnection;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::{PersistingStoreInterface, SharedLockStoreInterface};
use crate::php;
use crate::store::expiring_store_trait::check_not_expired;

/// `RedisStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\RedisStore";

/// `NO_SCRIPT_ERROR_MESSAGE_PREFIX`.
const NO_SCRIPT_ERROR_MESSAGE_PREFIX: &str = "NOSCRIPT";

/// The scripts, around the code that reads the time (`getNowCode()`).
mod script {
    pub const SAVE: (&str, &str) = (
        include_str!("redis_store/save_head.lua"),
        include_str!("redis_store/save_tail.lua"),
    );
    pub const SAVE_READ: (&str, &str) = (
        include_str!("redis_store/save_read_head.lua"),
        include_str!("redis_store/save_read_tail.lua"),
    );
    pub const PUT_OFF_EXPIRATION: (&str, &str) = (
        include_str!("redis_store/put_off_expiration_head.lua"),
        include_str!("redis_store/put_off_expiration_tail.lua"),
    );
    pub const EXISTS: (&str, &str) = (
        include_str!("redis_store/exists_head.lua"),
        include_str!("redis_store/exists_tail.lua"),
    );
    pub const DELETE: &str = include_str!("redis_store/delete.lua");
    /// `getNowCode()`'s check that `TIME` can be called in a script.
    pub const SUPPORT_TIME: &str = include_str!("redis_store/support_time.lua");
    /// The time of the server.
    pub const NOW_TIME: &str = include_str!("redis_store/now_time.lua");
    /// The time of this process (`ARGV[1]`), for Redis < 5.
    pub const NOW_ARGV: &str = include_str!("redis_store/now_argv.lua");
}

/// `RedisStore`.
#[derive(Debug)]
pub struct RedisStore {
    redis: RedisConnection,
    initial_ttl: f64,
    /// `$supportTime`, set on first use.
    support_time: OnceLock<bool>,
}

impl RedisStore {
    /// `new RedisStore($redis, $initialTtl)`.
    ///
    /// # Errors
    ///
    /// `InvalidTtlException` for a TTL that is not strictly positive.
    pub fn new(redis: RedisConnection, initial_ttl: f64) -> Result<Self> {
        if initial_ttl <= 0.0 {
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!(
                    "\"{CLASS}::__construct()\" expects a strictly positive TTL. Got {}.",
                    php_int(initial_ttl)
                ),
            ));
        }
        Ok(Self {
            redis,
            initial_ttl,
            support_time: OnceLock::new(),
        })
    }

    /// `new RedisStore($redis)`: locks of 300 seconds.
    ///
    /// # Errors
    ///
    /// None in practice; the signature follows [`Self::new`].
    pub fn with_connection(redis: RedisConnection) -> Result<Self> {
        Self::new(redis, 300.0)
    }

    /// The connection.
    pub fn connection(&self) -> &RedisConnection {
        &self.redis
    }

    /// `close()`: resets a lazy connection, so that it connects again when
    /// used next.
    pub fn close(&self) {
        self.redis.reset_lazy_object();
    }

    /// Runs a script with its time code, for `key` with `args`.
    fn run(&self, parts: (&str, &str), resource: &str, args: &[Value]) -> Result<Value> {
        let script = format!("{}{}{}", parts.0, self.now_code()?, parts.1);
        self.evaluate(&script, resource, args)
    }

    /// `evaluate($script, $resource, $args)`.
    fn evaluate(&self, script: &str, resource: &str, args: &[Value]) -> Result<Value> {
        let sha = php::sha1_hex(script.as_bytes());
        let args: Vec<Vec<u8>> = args.iter().map(argument).collect();
        match &self.redis {
            RedisConnection::Redis(redis) => evaluate_redis(redis, script, &sha, resource, &args),
            RedisConnection::Array(array) => {
                let target = array.target(resource.as_bytes()).to_owned();
                let Some(client) = array.instance(&target) else {
                    return Err(Exception::new(
                        ExceptionClass::LockStorage,
                        format!("No Redis instance for the host \"{target}\"."),
                    ));
                };
                evaluate_redis(client, script, &sha, resource, &args)
            }
            RedisConnection::Cluster(cluster) => {
                cluster.clear_last_error();
                let command = eval_sha(&sha, resource, &args);
                let first = cluster.command(&command).map_err(|e| thrown(&e))?;
                let no_script = cluster
                    .get_last_error()
                    .is_some_and(|err| err.starts_with(NO_SCRIPT_ERROR_MESSAGE_PREFIX));
                let result = if no_script {
                    cluster.clear_last_error();
                    for master in cluster.master_connections().map_err(|e| thrown(&e))? {
                        master.clear_last_error();
                        master
                            .command(&script_load(script))
                            .map_err(|e| thrown(&e))?;
                        if let Some(err) = master.get_last_error() {
                            return Err(storage(err));
                        }
                    }
                    cluster.command(&command).map_err(|e| thrown(&e))?
                } else {
                    first
                };
                if let Some(err) = cluster.get_last_error() {
                    return Err(storage(err));
                }
                Ok(result)
            }
            RedisConnection::Predis(client) => {
                evaluate_predis(client, script, &sha, resource, &args)
            }
        }
    }

    /// `getUniqueToken($key)`: the key's token, made on first use (and
    /// again when the state is the reserved `__write__` member).
    fn unique_token(key: &Key) -> Value {
        let reserved = matches!(
            key.get_state(CLASS),
            Some(Value::String(ref s)) if s.as_bytes() == b"__write__"
        );
        if !key.has_state(CLASS) || reserved {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        key.get_state(CLASS).unwrap_or(Value::Null)
    }

    /// `getNowCode()`.
    fn now_code(&self) -> Result<&'static str> {
        let support_time = if let Some(support) = self.support_time.get() {
            *support
        } else {
            let support =
                match self.evaluate(script::SUPPORT_TIME, "symfony_check_support_time", &[]) {
                    Ok(result) => matches!(result, Value::Int(1)),
                    Err(e) if e.class() == &ExceptionClass::LockStorage => {
                        if !e
                            .message()
                            .contains("commands not allowed after non deterministic")
                            && !e.message().contains("is not allowed from script script")
                        {
                            return Err(e);
                        }
                        false
                    }
                    Err(e) => return Err(e),
                };
            *self.support_time.get_or_init(|| support)
        };
        Ok(if support_time {
            script::NOW_TIME
        } else {
            script::NOW_ARGV
        })
    }

    /// The arguments of the scripts that read the time: `microtime(true)`,
    /// the token, then `extra`.
    fn timed_args(key: &Key, extra: Option<Value>) -> Vec<Value> {
        let mut args = vec![Value::Float(php::microtime()), Self::unique_token(key)];
        args.extend(extra);
        args
    }
}

/// `(int) ceil($ttl * 1000)`.
fn milliseconds(ttl: f64) -> Value {
    Value::Int(php_int((ttl * 1000.0).ceil()))
}

/// `(int) $float` (and `%d`): towards zero, `0` for NaN and out-of-range
/// values, as PHP 8 casts them on 64-bit.
fn php_int(value: f64) -> i64 {
    php2rs_compatibility_tools::value::ops::to_int(&Value::Float(value))
}

/// An argument as the clients send it: PHP's string form.
fn argument(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

/// `evalSha($sha, array_merge([$resource], $args), 1)`.
fn eval_sha(sha: &str, resource: &str, args: &[Vec<u8>]) -> Command {
    let mut all = vec![
        sha.as_bytes().to_vec(),
        b"1".to_vec(),
        resource.as_bytes().to_vec(),
    ];
    all.extend(args.iter().cloned());
    Command {
        name: "EVALSHA",
        args: all,
        keys: vec![2],
    }
}

/// `script('LOAD', $script)`.
fn script_load(script: &str) -> Command {
    Command::raw("SCRIPT", [b"LOAD".to_vec(), script.as_bytes().to_vec()])
}

/// A `LockStorageException`.
fn storage(message: impl Into<String>) -> Exception {
    Exception::new(ExceptionClass::LockStorage, message)
}

/// An exception the client throws (`RedisException`, Predis'
/// exceptions), as it goes through the store.
pub(crate) fn thrown(e: &psr_cache::Throwable) -> Exception {
    let (class, message) = match PhpException::of(&**e) {
        Some(php) => (php.class.to_owned(), php.message.clone()),
        None => ("Exception".to_owned(), e.to_string()),
    };
    foreign(class, message)
}

/// An exception of a class outside this component: a `\RuntimeException`
/// (as `RedisException`, `RedisClusterException` and Predis' exceptions
/// are).
fn foreign(class: String, message: String) -> Exception {
    let parents = if class == "Exception" {
        vec!["Throwable".into()]
    } else {
        vec![
            "RuntimeException".into(),
            "Exception".into(),
            "Throwable".into(),
        ]
    };
    Exception::new(
        ExceptionClass::Other {
            class: class.into(),
            parents,
        },
        message,
    )
}

/// `evaluate()` on a `\Redis` (or an instance of a `\RedisArray`).
fn evaluate_redis(
    redis: &Redis,
    script: &str,
    sha: &str,
    resource: &str,
    args: &[Vec<u8>],
) -> Result<Value> {
    redis.clear_last_error();
    let command = eval_sha(sha, resource, args);
    let first = redis.command(&command).map_err(|e| thrown(&e))?;
    let no_script = redis
        .get_last_error()
        .is_some_and(|err| err.starts_with(NO_SCRIPT_ERROR_MESSAGE_PREFIX));
    let result = if no_script {
        redis.clear_last_error();
        redis
            .command(&script_load(script))
            .map_err(|e| thrown(&e))?;
        if let Some(err) = redis.get_last_error() {
            return Err(storage(err));
        }
        redis.command(&command).map_err(|e| thrown(&e))?
    } else {
        first
    };
    if let Some(err) = redis.get_last_error() {
        return Err(storage(err));
    }
    Ok(result)
}

/// `evaluate()` on a `\Predis\Client`.
fn evaluate_predis(
    client: &predis::Client,
    script: &str,
    sha: &str,
    resource: &str,
    args: &[Vec<u8>],
) -> Result<Value> {
    let mut eval_args = vec![Value::from(sha), Value::Int(1), Value::from(resource)];
    eval_args.extend(args.iter().map(|a| Value::String(a.clone().into())));
    match handle_predis_error(client.call("EVALSHA", eval_args.clone())) {
        Ok(result) => return Ok(result),
        // Fall through only if the script must be loaded.
        Err(e) if e.message().starts_with(NO_SCRIPT_ERROR_MESSAGE_PREFIX) => {}
        Err(e) => return Err(e),
    }
    // `script('LOAD', $script)` as a raw command: SCRIPT has no key, and
    // its error reply ends as the LockStorageException that
    // handlePredisError() makes of it, with or without the `exceptions`
    // option.
    let load = |client: &predis::Client| -> Result<()> {
        let (reply, error) = client
            .execute_raw(&[
                Value::from("SCRIPT"),
                Value::from("LOAD"),
                Value::from(script),
            ])
            .map_err(|e| foreign(e.class.name().to_owned(), e.message))?;
        if error {
            return Err(storage(
                String::from_utf8_lossy(&argument(&reply)).into_owned(),
            ));
        }
        Ok(())
    };
    if client.connection().is_cluster() {
        let nodes = client
            .connection()
            .nodes()
            .map_err(|e| foreign(e.class.name().to_owned(), e.message))?;
        for node in nodes {
            load(&predis::Client::from_connection(
                node,
                predis::Options::default(),
            ))?;
        }
    } else {
        load(client)?;
    }
    handle_predis_error(client.call("EVALSHA", eval_args))
}

/// `handlePredisError($callback)`: a `ServerException` or an error reply
/// becomes a `LockStorageException`; other exceptions go through.
fn handle_predis_error(
    result: std::result::Result<predis::Response, predis::Exception>,
) -> Result<Value> {
    match result {
        Ok(predis::Response::Error(error)) => Err(storage(error.message())),
        Ok(response) => Ok(response.to_value()),
        Err(e) if e.class == predis::ExceptionClass::Server => {
            let message = e.message.clone();
            Err(Exception::with(
                ExceptionClass::LockStorage,
                message.clone(),
                0,
                Some(foreign(e.class.name().to_owned(), message)),
            ))
        }
        Err(e) => Err(foreign(e.class.name().to_owned(), e.message)),
    }
}

/// `(bool) $result`.
fn truthy(value: &Value) -> bool {
    value.is_truthy()
}

impl crate::CloseableStore for RedisStore {
    fn close(&self) -> Result<()> {
        Self::close(self);
        Ok(())
    }
}

impl PersistingStoreInterface for RedisStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn save(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(self.initial_ttl);
        let args = Self::timed_args(key, Some(milliseconds(self.initial_ttl)));
        if !truthy(&self.run(script::SAVE, key.resource(), &args)?) {
            return Err(Exception::conflicted());
        }
        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let args = vec![Self::unique_token(key)];
        self.evaluate(script::DELETE, key.resource(), &args)?;
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let args = Self::timed_args(key, None);
        Ok(truthy(&self.run(script::EXISTS, key.resource(), &args)?))
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        if !key.has_state(CLASS) {
            return Err(Exception::conflicted());
        }

        key.reduce_lifetime(ttl);
        let args = Self::timed_args(key, Some(milliseconds(ttl)));
        if !truthy(&self.run(script::PUT_OFF_EXPIRATION, key.resource(), &args)?) {
            return Err(Exception::conflicted());
        }
        check_not_expired(self, key)
    }

    fn as_shared(&self) -> Option<&dyn SharedLockStoreInterface> {
        Some(self)
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}

impl SharedLockStoreInterface for RedisStore {
    fn save_read(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(self.initial_ttl);
        let args = Self::timed_args(key, Some(milliseconds(self.initial_ttl)));
        if !truthy(&self.run(script::SAVE_READ, key.resource(), &args)?) {
            return Err(Exception::conflicted());
        }
        check_not_expired(self, key)
    }
}
