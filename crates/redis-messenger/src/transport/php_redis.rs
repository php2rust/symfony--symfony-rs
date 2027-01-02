//! [`PhpRedis`] and [`PhpRedisCluster`]: the [`RedisClient`] of ext-redis'
//! `\Redis` and `\RedisCluster`, on symfony/cache's port of them, and the
//! `\RedisSentinel` lookup of the transport.
//!
//! The commands are sent as ext-redis 6.3 sends them, and the replies
//! become the values it returns: a stream read is `[stream => [id =>
//! [field => value]]]`, a range `[id => [field => value]]`, `XINFO GROUPS`
//! a list of arrays keyed by field name, an error reply `false` with the
//! server's message in `getLastError()`. With `Redis::OPT_SERIALIZER` set
//! to `Redis::SERIALIZER_PHP`, the field values are serialized when
//! written and unserialized when read (no class is allowed: a serialized
//! object stays a string). The SSL context options and the persistent id
//! are accepted and not used: symfony/cache's client verifies the server's
//! certificate and opens its own connection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::sync::atomic::{AtomicI64, Ordering};

use php2rs_compatibility_tools::value::constants::Registry;
use php2rs_compatibility_tools::value::serialize::{Classes, serialize, unserialize};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_cache::marshaller::PhpException;
use symfony_cache::php_redis::{Auth, Command, ConnectParams, Redis, RedisSentinel, TlsOptions};
use symfony_cache::php_redis_cluster::RedisCluster;
use symfony_messenger::exception::Throwable;

use super::redis_client::{
    AddCommand, ConnectArgs, OPT_SERIALIZER, RedisClient, RedisResult, SERIALIZER_NONE,
    SERIALIZER_PHP,
};

/// The commands that `rawCommand()` sends (symfony/cache's `Command`
/// names a command with a `&'static str`).
const RAW_COMMANDS: [&str; 14] = [
    "DEL",
    "EVAL",
    "XADD",
    "XDEL",
    "XLEN",
    "XRANGE",
    "XSETID",
    "XTRIM",
    "ZADD",
    "ZCARD",
    "ZCOUNT",
    "ZRANGEBYSCORE",
    "ZREM",
    "ZSCORE",
];

/// A thrown error of symfony/cache's client, as the messenger's
/// `\Throwable`.
fn throwable(e: &psr_cache_throwable::Throwable) -> Throwable {
    let (class, message) = match PhpException::of(&**e) {
        Some(e) => (e.class, e.message.clone()),
        None => ("RedisException", e.to_string()),
    };
    std::sync::Arc::new(Thrown::new(class, message, 0))
}

/// The error type of symfony/cache's client.
mod psr_cache_throwable {
    pub type Throwable = std::sync::Arc<dyn std::error::Error + Send + Sync + 'static>;
}

fn bytes(s: &str) -> Vec<u8> {
    s.as_bytes().to_vec()
}

fn value_bytes(value: &Value) -> Vec<u8> {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map_or_else(|_| Vec::new(), |s| s.as_bytes().to_vec())
}

/// `[k1, v1, k2, v2]` as `[k1 => v1, k2 => v2]`; `nil` (`false` here)
/// values are `null`.
fn pairs(list: &Value, unserialize_values: bool) -> Value {
    let Value::Array(list) = list else {
        return Value::Null;
    };
    let mut out = PhpArray::new();
    let mut items = list.values();
    while let (Some(k), Some(v)) = (items.next(), items.next()) {
        let key = Key::from(k.to_php_string().unwrap_or_default());
        let value = match v {
            Value::Bool(false) => Value::Null,
            Value::String(s) if unserialize_values => unserialize_field(s),
            other => other.clone(),
        };
        out.insert(key, value);
    }
    Value::Array(out)
}

/// A field value written with `SERIALIZER_PHP`: what `unserialize()`
/// gives, or the string when it fails.
fn unserialize_field(s: &PhpString) -> Value {
    unserialize(s.as_bytes(), &Classes::new(), &Registry::empty())
        .unwrap_or_else(|| Value::String(s.clone()))
}

/// The entries of a range or a stream read: `[[id, [f, v, ...]], ...]` as
/// `[id => [f => v]]`.
fn entries(list: &Value, unserialize_values: bool) -> PhpArray {
    let mut out = PhpArray::new();
    if let Value::Array(list) = list {
        for entry in list.values() {
            let Value::Array(entry) = entry else {
                continue;
            };
            let mut parts = entry.values();
            let (Some(id), fields) = (parts.next(), parts.next()) else {
                continue;
            };
            let fields = match fields {
                Some(f @ Value::Array(_)) => pairs(f, unserialize_values),
                _ => Value::Null,
            };
            out.insert(Key::from(id.to_php_string().unwrap_or_default()), fields);
        }
    }
    out
}

/// How a client runs one command, and its last error.
trait Backend: Send + Sync {
    fn run(&self, command: &Command) -> RedisResult<Value>;
    fn run_all(&self, commands: &[Command]) -> RedisResult<Vec<Value>>;
    fn last_error(&self) -> Option<String>;
    fn clear_error(&self);
    fn set_inner_option(&self, option: i64, value: &Value) -> bool;
}

impl Backend for Redis {
    fn run(&self, command: &Command) -> RedisResult<Value> {
        self.command(command).map_err(|e| throwable(&e))
    }

    fn run_all(&self, commands: &[Command]) -> RedisResult<Vec<Value>> {
        self.pipeline(commands).map_err(|e| throwable(&e))
    }

    fn last_error(&self) -> Option<String> {
        self.get_last_error()
    }

    fn clear_error(&self) {
        self.clear_last_error();
    }

    fn set_inner_option(&self, option: i64, value: &Value) -> bool {
        self.set_option(option, value)
    }
}

impl Backend for RedisCluster {
    fn run(&self, command: &Command) -> RedisResult<Value> {
        self.command(command).map_err(|e| throwable(&e))
    }

    fn run_all(&self, commands: &[Command]) -> RedisResult<Vec<Value>> {
        self.pipeline(commands).map_err(|e| throwable(&e))
    }

    fn last_error(&self) -> Option<String> {
        self.get_last_error()
    }

    fn clear_error(&self) {
        self.clear_last_error();
    }

    fn set_inner_option(&self, option: i64, value: &Value) -> bool {
        self.set_option(option, value)
    }
}

/// A command whose first argument is its key.
fn keyed(name: &'static str, args: Vec<Vec<u8>>) -> Command {
    Command {
        name,
        args,
        keys: vec![0],
    }
}

/// The stream commands, shared by both clients.
struct Streams<'a> {
    backend: &'a dyn Backend,
    serializer: i64,
}

impl Streams<'_> {
    fn unserializes(&self) -> bool {
        self.serializer == SERIALIZER_PHP
    }

    fn xadd(
        &self,
        key: &str,
        id: &str,
        values: &PhpArray,
        max_len: Option<(i64, bool)>,
    ) -> RedisResult<Value> {
        self.backend
            .run(&self.xadd_command(key, id, values, max_len))
    }

    fn xadd_command(
        &self,
        key: &str,
        id: &str,
        values: &PhpArray,
        max_len: Option<(i64, bool)>,
    ) -> Command {
        let mut args = vec![bytes(key)];
        if let Some((max_len, approx)) = max_len {
            args.push(bytes("MAXLEN"));
            if approx {
                args.push(bytes("~"));
            }
            args.push(bytes(&max_len.to_string()));
        }
        args.push(bytes(id));
        for (field, value) in values.iter() {
            args.push(value_bytes(&field.to_value()));
            if self.serializer == SERIALIZER_PHP {
                args.push(serialize(value).as_bytes().to_vec());
            } else {
                args.push(value_bytes(value));
            }
        }
        keyed("XADD", args)
    }

    fn xreadgroup(
        &self,
        group: &str,
        consumer: &str,
        streams: &PhpArray,
        count: i64,
        block: i64,
    ) -> RedisResult<Value> {
        let mut args = vec![bytes("GROUP"), bytes(group), bytes(consumer)];
        if count >= 0 {
            args.extend([bytes("COUNT"), bytes(&count.to_string())]);
        }
        if block >= 0 {
            args.extend([bytes("BLOCK"), bytes(&block.to_string())]);
        }
        args.push(bytes("STREAMS"));
        let first_key = args.len();
        args.extend(streams.keys().map(|k| value_bytes(&k.to_value())));
        args.extend(streams.values().map(value_bytes));
        let reply = self.backend.run(&Command {
            name: "XREADGROUP",
            args,
            keys: vec![first_key],
        })?;
        Ok(match reply {
            Value::Array(streams) => {
                let mut out = PhpArray::new();
                for stream in streams.values() {
                    let Value::Array(stream) = stream else {
                        continue;
                    };
                    let mut parts = stream.values();
                    if let (Some(name), Some(list)) = (parts.next(), parts.next()) {
                        out.insert(
                            Key::from(name.to_php_string().unwrap_or_default()),
                            Value::Array(entries(list, self.unserializes())),
                        );
                    }
                }
                Value::Array(out)
            }
            // no entry before the block timeout
            Value::Bool(false) if self.backend.last_error().is_none() => {
                Value::Array(PhpArray::new())
            }
            other => other,
        })
    }

    fn xpending(
        &self,
        key: &str,
        group: &str,
        start: &str,
        end: &str,
        count: i64,
    ) -> RedisResult<Value> {
        self.backend.run(&keyed(
            "XPENDING",
            vec![
                bytes(key),
                bytes(group),
                bytes(start),
                bytes(end),
                bytes(&count.to_string()),
            ],
        ))
    }

    fn xclaim(
        &self,
        key: &str,
        group: &str,
        consumer: &str,
        min_idle: i64,
        ids: &[String],
        options: &[&str],
    ) -> RedisResult<Value> {
        let mut args = vec![
            bytes(key),
            bytes(group),
            bytes(consumer),
            bytes(&min_idle.to_string()),
        ];
        args.extend(ids.iter().map(|id| bytes(id)));
        args.extend(options.iter().map(|o| bytes(o)));
        let reply = self.backend.run(&keyed("XCLAIM", args))?;
        if options.contains(&"JUSTID") {
            return Ok(reply);
        }
        Ok(match reply {
            list @ Value::Array(_) => Value::Array(entries(&list, self.unserializes())),
            other => other,
        })
    }

    fn xack(&self, key: &str, group: &str, ids: &[String]) -> RedisResult<Value> {
        let mut args = vec![bytes(key), bytes(group)];
        args.extend(ids.iter().map(|id| bytes(id)));
        self.backend.run(&keyed("XACK", args))
    }

    fn xdel(&self, key: &str, ids: &[String]) -> RedisResult<Value> {
        let mut args = vec![bytes(key)];
        args.extend(ids.iter().map(|id| bytes(id)));
        self.backend.run(&keyed("XDEL", args))
    }

    fn xgroup(
        &self,
        operation: &str,
        key: &str,
        group: &str,
        id: &Value,
        mkstream: bool,
    ) -> RedisResult<Value> {
        let mut args = vec![bytes(operation), bytes(key), bytes(group), value_bytes(id)];
        if mkstream {
            args.push(bytes("MKSTREAM"));
        }
        self.backend.run(&Command {
            name: "XGROUP",
            args,
            keys: vec![1],
        })
    }

    fn xinfo(&self, operation: &str, key: &str) -> RedisResult<Value> {
        let reply = self.backend.run(&Command {
            name: "XINFO",
            args: vec![bytes(operation), bytes(key)],
            keys: vec![1],
        })?;
        Ok(match reply {
            Value::Array(list) if operation.eq_ignore_ascii_case("GROUPS") => {
                Value::Array(PhpArray::list(list.values().map(|g| pairs(g, false))))
            }
            other => other,
        })
    }

    fn xrange(&self, key: &str, start: &str, end: &str, count: Option<i64>) -> RedisResult<Value> {
        let mut args = vec![bytes(key), bytes(start), bytes(end)];
        if let Some(count) = count {
            args.extend([bytes("COUNT"), bytes(&count.to_string())]);
        }
        let reply = self.backend.run(&keyed("XRANGE", args))?;
        Ok(match reply {
            list @ Value::Array(_) => Value::Array(entries(&list, self.unserializes())),
            other => other,
        })
    }

    fn xrevrange(&self, key: &str, end: &str, start: &str, count: i64) -> RedisResult<Value> {
        let args = vec![
            bytes(key),
            bytes(end),
            bytes(start),
            bytes("COUNT"),
            bytes(&count.to_string()),
        ];
        let reply = self.backend.run(&keyed("XREVRANGE", args))?;
        Ok(match reply {
            list @ Value::Array(_) => Value::Array(entries(&list, self.unserializes())),
            other => other,
        })
    }

    fn pipeline(&self, commands: &[AddCommand]) -> RedisResult<Option<Vec<RedisResult<Value>>>> {
        let commands: Vec<Command> = commands
            .iter()
            .map(|command| match command {
                AddCommand::XAdd {
                    key,
                    values,
                    max_len,
                } => self.xadd_command(key, "*", values, *max_len),
                AddCommand::ZAdd { args, .. } => {
                    keyed("ZADD", args.iter().map(value_bytes).collect())
                }
            })
            .collect();
        let results = self.backend.run_all(&commands)?;
        Ok(Some(results.into_iter().map(Ok).collect()))
    }

    fn eval(&self, script: &str, args: &[Value], num_keys: usize) -> RedisResult<Value> {
        let mut command_args = vec![bytes(script), bytes(&num_keys.to_string())];
        command_args.extend(args.iter().map(value_bytes));
        let keys = (2..2 + num_keys.min(args.len())).collect();
        self.backend.run(&Command {
            name: "EVAL",
            args: command_args,
            keys,
        })
    }

    fn raw_command(&self, key: &str, command: &str, args: &[Value]) -> RedisResult<Value> {
        let Some(name) = RAW_COMMANDS
            .iter()
            .find(|c| c.eq_ignore_ascii_case(command))
        else {
            return Err(std::sync::Arc::new(Thrown::new(
                "RedisException",
                format!("The command \"{command}\" is not supported by this port."),
                0,
            )));
        };
        let args: Vec<Vec<u8>> = args.iter().map(value_bytes).collect();
        let keys = args
            .iter()
            .position(|a| a.as_slice() == key.as_bytes())
            .into_iter()
            .collect();
        self.backend.run(&Command { name, args, keys })
    }
}

/// `setOption()` of both clients: the serializer is kept here.
fn set_option(backend: &dyn Backend, serializer: &AtomicI64, option: i64, value: &Value) -> bool {
    if option == OPT_SERIALIZER {
        let value = php2rs_compatibility_tools::value::ops::to_int(value);
        if value != SERIALIZER_NONE && value != SERIALIZER_PHP {
            return false;
        }
        serializer.store(value, Ordering::Relaxed);
        return true;
    }
    backend.set_inner_option(option, value)
}

/// The credentials of `auth()`: a password, `[$user, $password]` or
/// `['user' => ..., 'pass' => ...]`.
fn auth_of(credentials: &Value) -> Option<Auth> {
    match credentials {
        Value::Array(a) => {
            let values: Vec<String> = a
                .values()
                .filter(|v| !matches!(v, Value::Null))
                .map(|v| String::from_utf8_lossy(&value_bytes(v)).into_owned())
                .collect();
            match values.as_slice() {
                [password] => Some(Auth::Password(password.clone())),
                [user, password, ..] => Some(Auth::User(user.clone(), password.clone())),
                [] => None,
            }
        }
        Value::Null => None,
        other => Some(Auth::Password(
            String::from_utf8_lossy(&value_bytes(other)).into_owned(),
        )),
    }
}

/// ext-redis' `\Redis`.
#[derive(Debug, Default)]
pub struct PhpRedis {
    redis: Redis,
    serializer: AtomicI64,
}

impl PhpRedis {
    /// `new \Redis()`.
    pub fn new() -> Self {
        Self::default()
    }

    /// symfony/cache's client, for the other commands.
    pub const fn inner(&self) -> &Redis {
        &self.redis
    }

    fn streams(&self) -> Streams<'_> {
        Streams {
            backend: &self.redis,
            serializer: self.serializer.load(Ordering::Relaxed),
        }
    }
}

macro_rules! stream_methods {
    () => {
        fn get_last_error(&self) -> Option<String> {
            Backend::last_error(self.backend())
        }

        fn clear_last_error(&self) {
            Backend::clear_error(self.backend());
        }

        fn set_option(&self, option: i64, value: &Value) -> RedisResult<bool> {
            Ok(set_option(self.backend(), &self.serializer, option, value))
        }

        fn xadd(
            &self,
            key: &str,
            id: &str,
            values: &PhpArray,
            max_len: Option<(i64, bool)>,
        ) -> RedisResult<Value> {
            self.streams().xadd(key, id, values, max_len)
        }

        fn xreadgroup(
            &self,
            group: &str,
            consumer: &str,
            streams: &PhpArray,
            count: i64,
            block: i64,
        ) -> RedisResult<Value> {
            self.streams()
                .xreadgroup(group, consumer, streams, count, block)
        }

        fn xpending(
            &self,
            key: &str,
            group: &str,
            start: &str,
            end: &str,
            count: i64,
        ) -> RedisResult<Value> {
            self.streams().xpending(key, group, start, end, count)
        }

        fn xclaim(
            &self,
            key: &str,
            group: &str,
            consumer: &str,
            min_idle: i64,
            ids: &[String],
            options: &[&str],
        ) -> RedisResult<Value> {
            self.streams()
                .xclaim(key, group, consumer, min_idle, ids, options)
        }

        fn xack(&self, key: &str, group: &str, ids: &[String]) -> RedisResult<Value> {
            self.streams().xack(key, group, ids)
        }

        fn xdel(&self, key: &str, ids: &[String]) -> RedisResult<Value> {
            self.streams().xdel(key, ids)
        }

        fn xgroup(
            &self,
            operation: &str,
            key: &str,
            group: &str,
            id: &Value,
            mkstream: bool,
        ) -> RedisResult<Value> {
            self.streams().xgroup(operation, key, group, id, mkstream)
        }

        fn xinfo(&self, operation: &str, key: &str) -> RedisResult<Value> {
            self.streams().xinfo(operation, key)
        }

        fn xrange(
            &self,
            key: &str,
            start: &str,
            end: &str,
            count: Option<i64>,
        ) -> RedisResult<Value> {
            self.streams().xrange(key, start, end, count)
        }

        fn xrevrange(&self, key: &str, end: &str, start: &str, count: i64) -> RedisResult<Value> {
            self.streams().xrevrange(key, end, start, count)
        }

        fn pipeline(
            &self,
            commands: &[AddCommand],
        ) -> RedisResult<Option<Vec<RedisResult<Value>>>> {
            self.streams().pipeline(commands)
        }

        fn raw_command(&self, key: &str, command: &str, args: &[Value]) -> RedisResult<Value> {
            self.streams().raw_command(key, command, args)
        }

        fn eval(&self, script: &str, args: &[Value], num_keys: usize) -> RedisResult<Value> {
            self.streams().eval(script, args, num_keys)
        }

        fn unlink(&self, keys: &[&str]) -> RedisResult<Value> {
            self.backend()
                .run(&Command::keys("UNLINK", keys.iter().map(|k| bytes(k))))
        }

        fn del(&self, keys: &[&str]) -> RedisResult<Value> {
            self.backend()
                .run(&Command::keys("DEL", keys.iter().map(|k| bytes(k))))
        }
    };
}

impl PhpRedis {
    fn backend(&self) -> &dyn Backend {
        &self.redis
    }
}

impl RedisClient for PhpRedis {
    fn is_connected(&self) -> bool {
        self.redis.is_connected()
    }

    fn connect(&self, _persistent: bool, args: &ConnectArgs) -> RedisResult<bool> {
        let ssl = args.context.get(&Key::from("stream"));
        let tls = tls_options(ssl.unwrap_or(&Value::Null))?;
        self.redis
            .connect(ConnectParams {
                host: args.host.clone(),
                port: u16::try_from(args.port).unwrap_or(0),
                timeout: args.timeout,
                read_timeout: args.read_timeout,
                auth: None,
                tls,
            })
            .map_err(|e| throwable(&e))
    }

    fn auth(&self, credentials: &Value) -> RedisResult<bool> {
        let args: Vec<Vec<u8>> = match auth_of(credentials) {
            Some(Auth::Password(password)) => vec![bytes(&password)],
            Some(Auth::User(user, password)) => vec![bytes(&user), bytes(&password)],
            None => return Ok(false),
        };
        Ok(self
            .redis
            .command(&Command::raw("AUTH", args))
            .map_err(|e| throwable(&e))?
            .is_truthy())
    }

    fn select(&self, db: i64) -> RedisResult<bool> {
        self.redis.select(db).map_err(|e| throwable(&e))
    }

    stream_methods!();
}

/// The `ssl` option of the transport, as ext-redis takes it.
fn tls_options(ssl: &Value) -> RedisResult<TlsOptions> {
    TlsOptions::from_php(ssl).map_err(|e| throwable(&e))
}

/// ext-redis' `\RedisCluster`.
#[derive(Debug)]
pub struct PhpRedisCluster {
    redis: RedisCluster,
    serializer: AtomicI64,
}

impl PhpRedisCluster {
    /// `new \RedisCluster(null, $hosts, $timeout, $readTimeout, $persistent,
    /// $auth, $ssl)`.
    ///
    /// # Errors
    ///
    /// The `RedisClusterException` when no seed answers.
    pub fn connect(
        hosts: &[String],
        timeout: f64,
        read_timeout: f64,
        auth: &Value,
        ssl: &Value,
    ) -> RedisResult<Self> {
        let auth = auth_of(auth);
        let tls = tls_options(ssl)?;
        Ok(Self {
            redis: RedisCluster::connect_with(hosts, timeout, read_timeout, auth.as_ref(), &tls)
                .map_err(|e| throwable(&e))?,
            serializer: AtomicI64::new(SERIALIZER_NONE),
        })
    }

    /// symfony/cache's client, for the other commands.
    pub const fn inner(&self) -> &RedisCluster {
        &self.redis
    }

    fn backend(&self) -> &dyn Backend {
        &self.redis
    }

    fn streams(&self) -> Streams<'_> {
        Streams {
            backend: &self.redis,
            serializer: self.serializer.load(Ordering::Relaxed),
        }
    }
}

impl RedisClient for PhpRedisCluster {
    fn is_cluster(&self) -> bool {
        true
    }

    fn is_connected(&self) -> bool {
        true
    }

    fn connect(&self, _persistent: bool, _args: &ConnectArgs) -> RedisResult<bool> {
        Ok(true)
    }

    fn auth(&self, _credentials: &Value) -> RedisResult<bool> {
        Ok(true)
    }

    fn select(&self, db: i64) -> RedisResult<bool> {
        Ok(db == 0)
    }

    stream_methods!();
}

/// `new \RedisSentinel($params)` and `getMasterAddrByName($master)`: the
/// master's host and port, or `None` when the Sentinel does not know it.
///
/// # Errors
///
/// The `RedisException` of a Sentinel that cannot be reached.
pub fn sentinel_master_address(
    host: &str,
    port: i64,
    timeout: f64,
    read_timeout: f64,
    auth: Option<&Value>,
    ssl: &Value,
    master: &str,
) -> RedisResult<Option<(String, u16)>> {
    let sentinel = RedisSentinel::new(ConnectParams {
        host: host.to_owned(),
        port: u16::try_from(port).unwrap_or(0),
        timeout,
        read_timeout,
        auth: auth.and_then(auth_of),
        tls: tls_options(ssl)?,
    });
    sentinel
        .get_master_addr_by_name(master)
        .map_err(|e| throwable(&e))
}
