//! Port of Symfony\Component\Cache\Traits\RedisTrait.php (feature `redis`):
//! `createConnection()` from a DSN, and the storage of the Redis pools
//! over a connection ([`RedisConnection`]).
//!
//! The connections are PHP's ext-redis classes as [`php_redis`] ports
//! them: `\Redis` (and the lazy `RedisProxy`) and `\RedisArray`. The
//! other classes upstream accepts are those of extensions and packages
//! that this port does not have (`\RedisCluster`, Relay, Predis): a DSN
//! or a `class` option that needs one is refused as PHP refuses a class
//! that does not exist, with upstream's messages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/RedisTrait.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::{Key, PhpArray, Value};
use psr_cache::Throwable;

use crate::exception::{Exception, Kind};
use crate::marshaller::{self, MarshallerInterface};
use crate::php_redis::{self, Auth, Command, ConnectParams, Redis};
use crate::value_wrapper::Packed;

/// `RedisArray::class`.
pub const REDIS_ARRAY_CLASS: &str = "RedisArray";

/// A Redis connection, as the pools take it.
#[derive(Debug, Clone)]
pub enum RedisConnection {
    /// `\Redis` or `RedisProxy`.
    Redis(Arc<Redis>),
    /// `\RedisArray`.
    Array(Arc<RedisArray>),
}

impl RedisConnection {
    /// `get_class()`.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Redis(redis) => redis.class(),
            Self::Array(_) => REDIS_ARRAY_CLASS,
        }
    }

    /// The `\Redis` of a `Redis` connection.
    pub fn as_redis(&self) -> Option<&Arc<Redis>> {
        match self {
            Self::Redis(redis) => Some(redis),
            Self::Array(_) => None,
        }
    }

    /// The `\RedisArray` of an `Array` connection.
    pub fn as_array(&self) -> Option<&Arc<RedisArray>> {
        match self {
            Self::Array(array) => Some(array),
            Self::Redis(_) => None,
        }
    }

    /// `setOption($option, $value)`, on every instance of an array.
    pub fn set_option(&self, option: i64, value: &Value) -> bool {
        match self {
            Self::Redis(redis) => redis.set_option(option, value),
            Self::Array(array) => array
                .instances
                .iter()
                .map(|redis| redis.set_option(option, value))
                .collect::<Vec<_>>()
                .into_iter()
                .all(|set| set),
        }
    }
}

/// PHP's ext-redis `\RedisArray`: keys spread over several `\Redis`,
/// by the CRC32 of the key (of its `{...}` part when it has one),
/// as phpredis spreads them.
#[derive(Debug)]
pub struct RedisArray {
    hosts: Vec<String>,
    instances: Vec<Arc<Redis>>,
}

impl RedisArray {
    /// `new \RedisArray($hosts, $options)` with `lazy_connect`: each
    /// instance connects on first use.
    pub fn new(hosts: Vec<String>, timeout: f64, read_timeout: f64, auth: Option<&Auth>) -> Self {
        let instances = hosts
            .iter()
            .map(|host| {
                let params = host_params(host, timeout, read_timeout, auth.cloned());
                Arc::new(Redis::lazy_connect(Box::new(move || {
                    let redis = Redis::new();
                    redis.connect(params.clone())?;
                    Ok(redis)
                })))
            })
            .collect();
        Self { hosts, instances }
    }

    /// `_hosts()`.
    pub fn hosts(&self) -> &[String] {
        &self.hosts
    }

    /// `_target($key)`: the host of a key.
    pub fn target(&self, key: &[u8]) -> &str {
        &self.hosts[self.position(key)]
    }

    fn position(&self, key: &[u8]) -> usize {
        let hashed = match key.iter().position(|&c| c == b'{') {
            Some(open) => match key[open + 1..].iter().position(|&c| c == b'}') {
                Some(len) => &key[open + 1..open + 1 + len],
                None => key,
            },
            None => key,
        };
        let hash = u64::from(crc32fast::hash(hashed));
        let count = self.hosts.len() as u64;
        usize::try_from((hash * count) >> 32).unwrap_or(0)
    }

    /// `_instance($host)`.
    pub fn instance(&self, host: &str) -> Option<&Arc<Redis>> {
        self.hosts
            .iter()
            .position(|h| h == host)
            .map(|i| &self.instances[i])
    }

    /// The instance a key goes to.
    fn instance_for(&self, key: &[u8]) -> &Arc<Redis> {
        &self.instances[self.position(key)]
    }
}

/// The connection of a `\RedisArray` host: `host:port`, `tls://host:port`,
/// a host (on port 6379) or a socket's path.
fn host_params(host: &str, timeout: f64, read_timeout: f64, auth: Option<Auth>) -> ConnectParams {
    let (scheme, rest) = match host.strip_prefix("tls://") {
        Some(rest) => ("tls://", rest),
        None => ("", host),
    };
    let (host, port) = match rest.rfind(':') {
        Some(at) if !rest.starts_with('/') => (
            format!("{scheme}{}", &rest[..at]),
            rest[at + 1..].parse().unwrap_or(6379),
        ),
        // phpredis' `ra_load_hosts()`: a path is a socket, a host without
        // a port is on 6379
        _ if rest.contains('/') => (rest.to_owned(), 0),
        _ => (format!("{scheme}{rest}"), 6379),
    };
    ConnectParams {
        host,
        port,
        timeout,
        read_timeout,
        auth,
    }
}

fn invalid(message: impl Into<String>) -> Throwable {
    Exception::invalid_argument(message.into())
}

fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `isset($array[$key])`.
fn isset(array: &PhpArray, key: &str) -> bool {
    get(array, key).is_some_and(|v| !matches!(v, Value::Null))
}

fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `$a += $b`.
fn add(a: &mut PhpArray, b: &PhpArray) {
    for (k, v) in b.iter() {
        if a.get(k).is_none() {
            a.insert(k.clone(), v.clone());
        }
    }
}

/// `self::$defaultConnectionOptions`.
fn default_connection_options() -> PhpArray {
    let mut o = PhpArray::new();
    for (k, v) in [
        ("class", Value::Null),
        ("auth", Value::Null),
        ("persistent", Value::Bool(false)),
        ("persistent_id", Value::Null),
        ("timeout", Value::Int(30)),
        ("read_timeout", Value::Int(0)),
        ("retry_interval", Value::Int(0)),
        ("tcp_keepalive", Value::Int(0)),
        ("lazy", Value::Null),
        ("cluster", Value::Bool(false)),
        ("cluster_command_timeout", Value::Int(0)),
        ("cluster_relay_context", Value::Array(PhpArray::new())),
        ("sentinel", Value::Null),
        ("dbindex", Value::Int(0)),
        ("failover", Value::from("none")),
        ("ssl", Value::Null),
    ] {
        o.insert(k, v);
    }
    o
}

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN)`.
fn validate_bool(value: &Value) -> bool {
    php_value::filter::filter_var(
        value,
        php_value::filter::FILTER_VALIDATE_BOOLEAN,
        &Value::Null,
    )
    .is_ok_and(|v| v.is_truthy())
}

/// The DSN's credentials: the regex of `createConnection()` that takes
/// `[user:]password@` after the scheme, and the DSN left for
/// `parse_url()` (`file:` in place of the scheme).
fn take_auth(dsn: &str, scheme: &str) -> (Option<Value>, String) {
    let rest = &dsn[scheme.len() + 1..];
    let (slashes, rest) = match rest.strip_prefix("//") {
        Some(rest) => ("//", rest),
        None => ("", rest),
    };
    let mut auth = None;
    let mut rest = rest;
    if let Some(at) = rest.find('@') {
        let userinfo = &rest[..at];
        let (user, password) = match userinfo.find(':') {
            Some(colon) => (&userinfo[..colon], &userinfo[colon + 1..]),
            None => ("", userinfo),
        };
        let decode = |s: &str| {
            String::from_utf8_lossy(&php_value::url::rawurldecode(s.as_bytes())).into_owned()
        };
        auth = if user.is_empty() || user == "default" {
            let password = decode(password);
            (!password.is_empty()).then(|| Value::from(password.as_str()))
        } else {
            let mut pair = PhpArray::new();
            pair.insert(0, Value::from(decode(user).as_str()));
            pair.insert(1, Value::from(decode(password).as_str()));
            Some(Value::Array(pair))
        };
        rest = &rest[at + 1..];
    }
    (auth, format!("file:{slashes}{rest}"))
}

/// The credentials of an `auth` parameter: a password, or `[user,
/// password]`.
fn auth_of(value: Option<&Value>) -> Option<Auth> {
    match value? {
        Value::Null => None,
        Value::Array(pair) => {
            let mut items = pair.iter().map(|(_, v)| string_of(v));
            Some(Auth::User(items.next()?, items.next()?))
        }
        other => Some(Auth::Password(string_of(other))),
    }
}

/// `createConnection($dsn, $options)`.
///
/// # Errors
///
/// Upstream's `InvalidArgumentException` for an invalid DSN or a failed
/// connection; `CacheException` for a Sentinel, which needs a client
/// this port does not have.
#[expect(
    clippy::too_many_lines,
    reason = "one function upstream, kept in its order"
)]
pub fn create_connection(dsn: &str, options: &PhpArray) -> Result<RedisConnection, Throwable> {
    let scheme = ["redis", "rediss", "valkey", "valkeys"]
        .into_iter()
        .rev()
        .find(|s| dsn.starts_with(&format!("{s}:")))
        .ok_or_else(|| {
            invalid("Invalid Redis DSN: it does not start with \"redis[s]:\" nor \"valkey[s]:\".")
        })?;

    let (auth, rest) = take_auth(dsn, scheme);
    let url =
        php_value::url::parse_url(rest.as_bytes()).ok_or_else(|| invalid("Invalid Redis DSN."))?;
    let mut params = url.to_array();

    let mut query = PhpArray::new();
    let mut hosts: Vec<PhpArray> = Vec::new();

    let tls = scheme == "rediss" || scheme == "valkeys";
    let tcp_scheme = if tls { "tls" } else { "tcp" };

    if let Some(q) = &url.query {
        query = php_value::vars::parse_str(q);

        if let Some(host_param) = get(&query, "host") {
            let Value::Array(host_param) = host_param else {
                return Err(invalid(
                    "Invalid Redis DSN: query parameter \"host\" must be an array.",
                ));
            };
            for (host, parameters) in host_param.iter() {
                let host = match host {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                let parameters = match parameters {
                    Value::Array(p) => p.clone(),
                    other => php_value::vars::parse_str(
                        other.to_php_string().unwrap_or_default().as_bytes(),
                    ),
                };
                let mut entry = PhpArray::new();
                match host.rfind(':') {
                    None => {
                        entry.insert("scheme", Value::from(tcp_scheme));
                        entry.insert("host", Value::from(host.as_str()));
                        entry.insert("port", Value::Int(6379));
                    }
                    Some(i) => {
                        let port = php_value::ops::to_int(&Value::from(&host[i + 1..]));
                        if port != 0 {
                            entry.insert("scheme", Value::from(tcp_scheme));
                            entry.insert("host", Value::from(&host[..i]));
                            entry.insert("port", Value::Int(port));
                        } else {
                            entry.insert("scheme", Value::from("unix"));
                            entry.insert("path", Value::from(&host[..i]));
                        }
                    }
                }
                add(&mut entry, &parameters);
                hosts.push(entry);
            }
        }
    }

    if isset(&params, "host") || isset(&params, "path") {
        if !isset(&params, "dbindex") && isset(&params, "path") {
            let path = string_of(get(&params, "path").unwrap_or(&Value::Null));
            // preg_match('#/(\d+)?$#', $path, $m)
            let digits = path.bytes().rev().take_while(u8::is_ascii_digit).count();
            let before = path.len() - digits;
            if path[..before].ends_with('/') {
                let db = if digits > 0 {
                    Value::from(&path[before..])
                } else {
                    get(&query, "dbindex")
                        .cloned()
                        .unwrap_or_else(|| Value::from("0"))
                };
                params.insert("dbindex", db);
                params.insert("path", Value::from(&path[..before - 1]));
            } else if isset(&params, "host") {
                return Err(invalid(
                    "Invalid Redis DSN: parameter \"dbindex\" must be a number.",
                ));
            }
        }

        let mut entry = PhpArray::new();
        if isset(&params, "host") {
            entry.insert("scheme", Value::from(tcp_scheme));
            entry.insert("host", get(&params, "host").cloned().unwrap_or(Value::Null));
            entry.insert(
                "port",
                get(&params, "port").cloned().unwrap_or(Value::Int(6379)),
            );
        } else {
            entry.insert("scheme", Value::from("unix"));
            entry.insert("path", get(&params, "path").cloned().unwrap_or(Value::Null));
        }
        hosts.insert(0, entry);
    }

    if hosts.is_empty() {
        return Err(invalid("Invalid Redis DSN: missing host."));
    }

    if let (Some(a), Some(b)) = (get(&params, "dbindex"), get(&query, "dbindex"))
        && !matches!(a, Value::Null)
        && !matches!(b, Value::Null)
        && a != b
    {
        return Err(invalid(
            "Invalid Redis DSN: path and query \"dbindex\" parameters mismatch.",
        ));
    }

    add(&mut params, &query);
    add(&mut params, options);
    add(&mut params, &default_connection_options());

    for (alias, key) in [
        ("sentinel_master", "sentinel"),
        ("redis_sentinel", "sentinel"),
        ("redis_cluster", "cluster"),
    ] {
        let value = [
            (&query, key),
            (&query, alias),
            (options, key),
            (options, alias),
        ]
        .into_iter()
        .find_map(|(array, k)| array.get(&Key::from(k)).cloned())
        .or_else(|| get(&params, key).cloned())
        .unwrap_or(Value::Null);
        params.insert(key, value);
    }

    if isset(&params, "sentinel") {
        // Sentinel needs predis/predis, ext-redis >= 6.1 or ext-relay; the
        // ported \Redis has no RedisSentinel
        return Err(Exception::new(
            Kind::Cache,
            "Redis Sentinel support requires one of: \"predis/predis\", \"ext-redis >= 6.1\", \"ext-relay\".",
        )
        .thrown());
    }
    if !isset(&params, "auth")
        && let Some(auth) = &auth
    {
        params.insert("auth", auth.clone());
    }

    if let Some(Value::Array(v)) = get(&params, "auth")
        && (!v.is_list() || v.len() != 2)
    {
        return Err(invalid(
            "Invalid Redis DSN: the \"auth\" parameter must be a string, or a list of exactly two elements for ACL, \"[username, password]\".",
        ));
    }

    for option in ["lazy", "persistent", "cluster"] {
        let value = get(&params, option).cloned().unwrap_or(Value::Bool(false));
        let value = match value {
            Value::Bool(_) => value,
            Value::Null if option != "lazy" => Value::Bool(false),
            Value::Null => Value::Null,
            other => Value::Bool(validate_bool(&other)),
        };
        params.insert(option, value);
    }

    let cluster = get(&params, "cluster").is_some_and(Value::is_truthy);
    let class = match get(&params, "class") {
        Some(Value::Null) | None => {
            if cluster {
                // \RedisCluster is not ported
                "RedisCluster".to_owned()
            } else if hosts.len() > 1 {
                REDIS_ARRAY_CLASS.to_owned()
            } else {
                php_redis::REDIS_CLASS.to_owned()
            }
        }
        Some(class) => string_of(class),
    };

    let timeout = php_value::ops::to_float(get(&params, "timeout").unwrap_or(&Value::Int(30)));
    let read_timeout =
        php_value::ops::to_float(get(&params, "read_timeout").unwrap_or(&Value::Int(0)));
    let tcp_keepalive =
        php_value::ops::to_int(get(&params, "tcp_keepalive").unwrap_or(&Value::Int(0)));
    let auth = auth_of(get(&params, "auth"));

    let normalized = class.trim_start_matches('\\');
    if normalized.eq_ignore_ascii_case(php_redis::REDIS_CLASS)
        || normalized.eq_ignore_ascii_case(php_redis::REDIS_PROXY_CLASS)
    {
        let host = &hosts[0];
        let tls_host = |h: &Value| {
            let h = string_of(h);
            if tls { format!("tls://{h}") } else { h }
        };
        let connect = ConnectParams {
            host: match get(host, "host") {
                Some(h) => tls_host(h),
                None => string_of(get(host, "path").unwrap_or(&Value::Null)),
            },
            port: u16::try_from(php_value::ops::to_int(
                get(host, "port").unwrap_or(&Value::Int(0)),
            ))
            .unwrap_or(0),
            timeout,
            read_timeout,
            auth,
        };
        let dbindex = get(&params, "dbindex").cloned().unwrap_or(Value::Int(0));
        let initializer = move || -> Result<Redis, Throwable> {
            let redis = Redis::new();
            let connected = redis
                .connect(connect.clone())
                .map_err(|e| invalid(format!("Redis connection failed: {e}")))?;
            if !connected || !redis.is_connected() {
                return Err(invalid("Redis connection failed: ."));
            }
            if tcp_keepalive > 0 {
                redis.set_option(php_redis::OPT_TCP_KEEPALIVE, &Value::Int(tcp_keepalive));
            }
            let selected = redis
                .select(php_value::ops::to_int(&dbindex))
                .map_err(|e| invalid(format!("Redis connection failed: {e}")))?;
            if !selected {
                let error = redis.get_last_error().unwrap_or_default();
                let error = error.strip_prefix("ERR ").unwrap_or(&error);
                return Err(invalid(format!("Redis connection failed: {error}.")));
            }
            Ok(redis)
        };
        let redis = if get(&params, "lazy").is_some_and(Value::is_truthy) {
            Redis::lazy(Box::new(initializer))
        } else {
            initializer()?
        };
        return Ok(RedisConnection::Redis(Arc::new(redis)));
    }

    if normalized.eq_ignore_ascii_case(REDIS_ARRAY_CLASS) {
        let hosts = hosts
            .iter()
            .map(
                |host| match string_of(get(host, "scheme").unwrap_or(&Value::Null)).as_str() {
                    "tcp" => format!(
                        "{}:{}",
                        string_of(get(host, "host").unwrap_or(&Value::Null)),
                        string_of(get(host, "port").unwrap_or(&Value::Null))
                    ),
                    "tls" => format!(
                        "tls://{}:{}",
                        string_of(get(host, "host").unwrap_or(&Value::Null)),
                        string_of(get(host, "port").unwrap_or(&Value::Null))
                    ),
                    _ => string_of(get(host, "path").unwrap_or(&Value::Null)),
                },
            )
            .collect();
        let array = RedisArray::new(hosts, timeout, read_timeout, auth.as_ref());
        if tcp_keepalive > 0 {
            for redis in &array.instances {
                redis.set_option(php_redis::OPT_TCP_KEEPALIVE, &Value::Int(tcp_keepalive));
            }
        }
        return Ok(RedisConnection::Array(Arc::new(array)));
    }

    // \RedisCluster, Relay and Predis are not ported: PHP without them
    // does not have their classes
    Err(invalid(format!("Class \"{class}\" does not exist.")))
}

/// `static $unlink = true` of `doDelete()`: `false` once `UNLINK` failed.
static UNLINK: AtomicBool = AtomicBool::new(true);

/// The storage of the Redis pools: the connection and the marshaller.
pub struct RedisStorage {
    pub(crate) redis: RedisConnection,
    pub(crate) marshaller: Arc<dyn MarshallerInterface>,
}

impl std::fmt::Debug for RedisStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedisTrait")
            .field("redis", &self.redis)
            .finish_non_exhaustive()
    }
}

/// `addcslashes($s, '*?[]\\')`.
fn glob_escape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &c in s {
        if b"*?[]\\".contains(&c) {
            out.push(b'\\');
        }
        out.push(c);
    }
    out
}

/// `version_compare($a, $b, '>=')` for Redis versions (`x.y.z`).
fn version_at_least(version: &str, min: &[u64]) -> bool {
    let parts: Vec<u64> = version.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    parts.as_slice() >= min
}

impl RedisStorage {
    /// `init($redis, $namespace, ...)`'s check of the namespace.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException`.
    pub(crate) fn check_namespace(namespace: &[u8]) -> Result<(), Throwable> {
        if let Some(&c) = namespace
            .iter()
            .find(|&&c| !(c.is_ascii_alphanumeric() || b"-+_.".contains(&c)))
        {
            return Err(invalid(format!(
                "RedisAdapter namespace contains \"{}\" but only characters in [-+_.A-Za-z0-9] are allowed.",
                String::from_utf8_lossy(&[c])
            )));
        }
        Ok(())
    }

    /// `pipeline($generator)`: the commands, run together on each host;
    /// the results by the commands' first key.
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error.
    pub(crate) fn pipeline(
        &self,
        commands: Vec<(Vec<u8>, Command)>,
    ) -> Result<Vec<(Vec<u8>, Reply)>, Throwable> {
        let is_eval = commands.last().is_some_and(|(_, c)| c.name == "EVAL");
        let results = match &self.redis {
            RedisConnection::Redis(redis) => {
                let cmds: Vec<Command> = commands.iter().map(|(_, c)| c.clone()).collect();
                if is_eval {
                    redis.clear_last_error();
                }
                let results = redis.pipeline(&cmds)?;
                let error = if is_eval {
                    redis.get_last_error()
                } else {
                    None
                };
                commands
                    .into_iter()
                    .zip(results)
                    .map(|((id, _), v)| match (&v, &error) {
                        (Value::Bool(false), Some(e)) => (id, Err(e.clone())),
                        _ => (id, Ok(v)),
                    })
                    .collect()
            }
            RedisConnection::Array(array) => {
                let mut by_host: Vec<(usize, Vec<usize>)> = Vec::new();
                for (i, (id, _)) in commands.iter().enumerate() {
                    let h = array.position(id);
                    match by_host.iter_mut().find(|(host, _)| *host == h) {
                        Some((_, list)) => list.push(i),
                        None => by_host.push((h, vec![i])),
                    }
                }
                let mut results = vec![Value::Bool(false); commands.len()];
                for (h, list) in by_host {
                    let redis = &array.instances[h];
                    let cmds: Vec<Command> = list.iter().map(|&i| commands[i].1.clone()).collect();
                    for (i, v) in list.into_iter().zip(redis.pipeline(&cmds)?) {
                        results[i] = v;
                    }
                }
                commands
                    .into_iter()
                    .map(|(id, _)| id)
                    .zip(results.into_iter().map(Ok))
                    .collect()
            }
        };
        Ok(results)
    }

    /// The `\Redis` of each host (`getHosts()`).
    fn hosts(&self) -> Vec<Arc<Redis>> {
        match &self.redis {
            RedisConnection::Redis(redis) => vec![Arc::clone(redis)],
            RedisConnection::Array(array) => array.instances.clone(),
        }
    }

    /// `doFetch($ids)`.
    pub(crate) fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let values: Vec<Value> = match &self.redis {
            RedisConnection::Redis(redis) => match redis.mget(ids)? {
                Value::Array(values) if values.len() == ids.len() => {
                    values.iter().map(|(_, v)| v.clone()).collect()
                }
                _ => return Ok(Vec::new()),
            },
            RedisConnection::Array(array) => {
                // \RedisArray::mget() asks each host for its keys
                let mut out = Vec::with_capacity(ids.len());
                for id in ids {
                    out.push(array.instance_for(id).get(id)?);
                }
                out
            }
        };
        let mut result = Vec::new();
        for (id, v) in ids.iter().zip(values) {
            if v.is_truthy() {
                let data = v.to_php_string().unwrap_or_default();
                let value = self
                    .marshaller
                    .unmarshall(&marshaller::from_php_bytes(data.as_bytes()))?;
                if let Some(packed) = marshaller::unpack(value) {
                    result.push((id.clone(), packed));
                }
            }
        }
        Ok(result)
    }

    /// `doHave($id)`.
    pub(crate) fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let redis = match &self.redis {
            RedisConnection::Redis(redis) => redis,
            RedisConnection::Array(array) => array.instance_for(id),
        };
        Ok(redis.exists(id)?.is_truthy())
    }

    /// `doClear($namespace)`.
    pub(crate) fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        let mut cleared = true;
        for host in self.hosts() {
            if namespace.is_empty() {
                cleared = host.flush_db()? && cleared;
                continue;
            }
            let info = host.info(Some("Server"))?;
            let version = info
                .get(&Key::from("redis_version"))
                .map_or_else(|| "2.0".to_owned(), string_of);

            let scan_prefix = php_value::ops::to_int(&host.get_option(php_redis::OPT_SCAN))
                & php_redis::SCAN_PREFIX
                != 0;
            let host_prefix = host.prefix();
            let prefix = if scan_prefix {
                Vec::new()
            } else {
                host_prefix.clone()
            };
            let prefix_len = host_prefix.len();
            let mut pattern = prefix;
            pattern.extend_from_slice(namespace);
            let mut pattern = glob_escape(&pattern);
            pattern.push(b'*');

            if !version_at_least(&version, &[2, 8]) {
                let unlink = if version_at_least(&version, &[4, 0]) {
                    "UNLINK"
                } else {
                    "DEL"
                };
                let script = format!(
                    "local keys=redis.call('KEYS',ARGV[1]) for i=1,#keys,5000 do redis.call('{unlink}',unpack(keys,i,math.min(i+4999,#keys))) end return 1"
                );
                cleared = host
                    .command(&Command::eval(&script, vec![pattern], 0))?
                    .is_truthy()
                    && cleared;
                continue;
            }

            let mut cursor = 0;
            loop {
                let keys = host.scan(&mut cursor, &pattern, 1000)?;
                if !keys.is_empty() {
                    let keys: Vec<Vec<u8>> = keys
                        .into_iter()
                        .map(|k| k.get(prefix_len..).map_or_else(Vec::new, <[u8]>::to_vec))
                        .collect();
                    Self::delete_on(&host, &keys)?;
                }
                if cursor == 0 {
                    break;
                }
            }
        }
        Ok(cleared)
    }

    /// `unlink()`, or `del()` once `UNLINK` failed.
    fn delete_on(redis: &Redis, ids: &[Vec<u8>]) -> Result<(), Throwable> {
        if UNLINK.load(Ordering::Relaxed) {
            let ok = redis
                .unlink(ids)
                .is_ok_and(|v| !matches!(v, Value::Bool(false)));
            UNLINK.store(ok, Ordering::Relaxed);
        }
        if !UNLINK.load(Ordering::Relaxed) {
            redis.del(ids)?;
        }
        Ok(())
    }

    /// `doDelete($ids)`.
    pub(crate) fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        if ids.is_empty() {
            return Ok(true);
        }
        match &self.redis {
            RedisConnection::Redis(redis) => Self::delete_on(redis, ids)?,
            RedisConnection::Array(array) => {
                for id in ids {
                    Self::delete_on(array.instance_for(id), std::slice::from_ref(id))?;
                }
            }
        }
        Ok(true)
    }

    /// `doSave($values, $lifetime)`: the ids that failed.
    pub(crate) fn do_save(
        &self,
        values: &[(Vec<u8>, Packed)],
        lifetime: i64,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        let (values, mut failed) = self.marshaller.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed);
        }
        let commands = values
            .iter()
            .map(|(id, value)| {
                let data = marshaller::php_bytes(value.as_bytes());
                let command = if lifetime <= 0 {
                    Command::set(id, &data)
                } else {
                    Command::set_ex(id, lifetime, &data)
                };
                (id.clone(), command)
            })
            .collect();
        for (id, result) in self.pipeline(commands)? {
            if result != Ok(Value::Bool(true)) {
                failed.push(id);
            }
        }
        Ok(failed)
    }
}

/// A result of [`RedisStorage::pipeline`]: the reply, or the message of
/// the `RedisException` that an `eval` error reply becomes.
pub type Reply = Result<Value, String>;
