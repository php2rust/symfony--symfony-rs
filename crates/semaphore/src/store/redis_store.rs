//! `RedisStore`: a semaphore in two sorted sets per resource,
//! `{resource}:weight` (the weight of each key) and `{resource}:time` (the
//! expiry of each key), changed by Lua scripts (feature `redis`).
//!
//! The connection is one of symfony/cache's (`\Redis`, `RedisProxy`,
//! `\RedisArray`, `\RedisCluster` or a `\Predis\Client`), as
//! `AbstractAdapter::createConnection()` makes it; Relay is not ported.
//! The scripts are upstream's text, byte for byte (`redis_store/*.lua`),
//! so their SHA-1 is the one PHP sends with `EVALSHA`.
//!
//! Upstream: symfony/semaphore Store/RedisStore.php

use php2rs_compatibility_tools::value::Value;
use symfony_cache::marshaller::PhpException;
use symfony_cache::php_redis::{Command, Redis};
use symfony_cache::redis_trait::RedisConnection;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::php;

/// `RedisStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Semaphore\\Store\\RedisStore";

/// `NO_SCRIPT_ERROR_MESSAGE_PREFIX`.
const NO_SCRIPT_ERROR_MESSAGE_PREFIX: &str = "NOSCRIPT";

/// `save()`'s script.
const SAVE: &str = include_str!("redis_store/save.lua");
/// `putOffExpiration()`'s script.
const PUT_OFF_EXPIRATION: &str = include_str!("redis_store/put_off_expiration.lua");
/// `delete()`'s script.
const DELETE: &str = include_str!("redis_store/delete.lua");

/// `RedisStore`.
#[derive(Debug)]
pub struct RedisStore {
    redis: RedisConnection,
}

impl RedisStore {
    /// `new RedisStore($redis)`.
    pub fn new(redis: RedisConnection) -> Self {
        Self { redis }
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

    /// `evaluate($script, $resource, $args)`.
    fn evaluate(&self, script: &str, resource: &str, args: &[Value]) -> Result<Value> {
        let sha = php::sha1_hex(script.as_bytes());
        let args: Vec<Vec<u8>> = args.iter().map(argument).collect();
        match &self.redis {
            RedisConnection::Redis(redis) => evaluate_redis(redis, script, &sha, resource, &args),
            RedisConnection::Array(array) => {
                let target = array.target(resource.as_bytes()).to_owned();
                let Some(client) = array.instance(&target) else {
                    return Err(Exception::storage(format!(
                        "No Redis instance for the host \"{target}\"."
                    )));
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
                            return Err(Exception::storage(err));
                        }
                    }
                    cluster.command(&command).map_err(|e| thrown(&e))?
                } else {
                    first
                };
                if let Some(err) = cluster.get_last_error() {
                    return Err(Exception::storage(err));
                }
                Ok(result)
            }
            RedisConnection::Predis(client) => {
                evaluate_predis(client, script, &sha, resource, &args)
            }
        }
    }

    /// `getUniqueToken($key)`: the key's token, made on first use.
    fn unique_token(key: &Key) -> Value {
        if !key.has_state(CLASS) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        key.get_state(CLASS).unwrap_or(Value::Null)
    }
}

/// `sprintf('{%s}', $key)`.
fn hash_tag(key: &Key) -> String {
    format!("{{{key}}}")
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

/// An exception the client throws (`RedisException`, Predis'
/// exceptions), as it goes through the store.
fn thrown(e: &psr_cache::Throwable) -> Exception {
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
            return Err(Exception::storage(err));
        }
        redis.command(&command).map_err(|e| thrown(&e))?
    } else {
        first
    };
    if let Some(err) = redis.get_last_error() {
        return Err(Exception::storage(err));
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
    // its error reply ends as the SemaphoreStorageException that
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
            return Err(Exception::storage(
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
/// becomes a `SemaphoreStorageException`; other exceptions go through.
fn handle_predis_error(
    result: std::result::Result<predis::Response, predis::Exception>,
) -> Result<Value> {
    match result {
        Ok(predis::Response::Error(error)) => Err(Exception::storage(error.message())),
        Ok(response) => Ok(response.to_value()),
        Err(e) if e.class == predis::ExceptionClass::Server => {
            let message = e.message.clone();
            Err(Exception::with(
                ExceptionClass::SemaphoreStorage,
                message.clone(),
                0,
                Some(foreign(e.class.name().to_owned(), message)),
            ))
        }
        Err(e) => Err(foreign(e.class.name().to_owned(), e.message)),
    }
}

/// `0 < $ret`.
fn positive(value: &Value) -> bool {
    match value {
        Value::Int(n) => *n > 0,
        Value::Float(n) => *n > 0.0,
        Value::Bool(b) => *b,
        Value::String(text) => {
            match php2rs_compatibility_tools::value::numeric::numeric_value(text.as_bytes()) {
                Some(php2rs_compatibility_tools::value::Number::Int(n)) => n > 0,
                Some(php2rs_compatibility_tools::value::Number::Float(n)) => n > 0.0,
                None => false,
            }
        }
        _ => false,
    }
}

/// `"The TTL should be greater than 0, '$ttlInSecond' given."`.
fn check_ttl(ttl_in_second: f64) -> Result<()> {
    if 0.0 > ttl_in_second {
        let ttl = argument(&Value::Float(ttl_in_second));
        return Err(Exception::invalid_argument(format!(
            "The TTL should be greater than 0, '{}' given.",
            String::from_utf8_lossy(&ttl)
        )));
    }
    Ok(())
}

impl crate::CloseableStore for RedisStore {
    fn close(&self) {
        Self::close(self);
    }
}

impl PersistingStoreInterface for RedisStore {
    fn as_closeable(&self) -> Option<&dyn crate::CloseableStore> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn save(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        check_ttl(ttl_in_second)?;
        let args = [
            Self::unique_token(key),
            Value::Float(php::microtime()),
            Value::Float(ttl_in_second),
            Value::Int(key.get_limit()),
            Value::Int(key.get_weight()),
        ];
        if !self.evaluate(SAVE, &hash_tag(key), &args)?.is_truthy() {
            return Err(Exception::acquiring(key, "the script return false"));
        }
        Ok(())
    }

    fn put_off_expiration(&self, key: &Key, ttl_in_second: f64) -> Result<()> {
        check_ttl(ttl_in_second)?;
        let args = [
            Value::Float(php::microtime() + ttl_in_second),
            Self::unique_token(key),
        ];
        let ret = self.evaluate(PUT_OFF_EXPIRATION, &hash_tag(key), &args)?;
        // Redis has been reset.
        if matches!(ret, Value::Bool(false)) {
            return Err(Exception::expired(key, "the script returns false", None));
        }
        // Redis has added an item in the set.
        if positive(&ret) {
            return Err(Exception::expired(
                key,
                "the script returns a positive number",
                None,
            ));
        }
        Ok(())
    }

    fn delete(&self, key: &Key) -> Result<()> {
        self.evaluate(DELETE, &hash_tag(key), &[Self::unique_token(key)])?;
        Ok(())
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        let weight_key = format!("{{{key}}}:weight").into_bytes();
        let token = argument(&Self::unique_token(key));
        let command = Command {
            name: "ZSCORE",
            args: vec![weight_key.clone(), token.clone()],
            keys: vec![0],
        };
        let score = match &self.redis {
            RedisConnection::Redis(redis) => redis.command(&command).map_err(|e| thrown(&e))?,
            RedisConnection::Array(array) => {
                let target = array.target(&weight_key).to_owned();
                let Some(client) = array.instance(&target) else {
                    return Err(Exception::storage(format!(
                        "No Redis instance for the host \"{target}\"."
                    )));
                };
                client.command(&command).map_err(|e| thrown(&e))?
            }
            RedisConnection::Cluster(cluster) => {
                cluster.command(&command).map_err(|e| thrown(&e))?
            }
            RedisConnection::Predis(client) => {
                let args = vec![
                    Value::String(weight_key.into()),
                    Value::String(token.into()),
                ];
                // The Predis port registers no `ZSCORE` command class:
                // a raw command, whose reply (a string) is not parsed
                // either way.
                match client.execute_command(&predis::Command::raw("ZSCORE", args)) {
                    Ok(predis::Response::Error(error)) => {
                        return Err(Exception::storage(error.message()));
                    }
                    Ok(response) => response.to_value(),
                    Err(e) => return Err(foreign(e.class.name().to_owned(), e.message)),
                }
            }
        };
        Ok(score.is_truthy())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
