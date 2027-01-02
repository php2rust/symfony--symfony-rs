//! Port of Symfony\Component\Cache\Traits\RedisTrait.php (feature `redis`):
//! `createConnection()` from a DSN, and the storage of the Redis pools
//! over a connection ([`RedisConnection`]).
//!
//! The connections are PHP's ext-redis classes as [`php_redis`] ports
//! them: `\Redis` (and the lazy `RedisProxy`), `\RedisArray` and
//! `\RedisCluster` (and the lazy `RedisClusterProxy`, [`php_redis_cluster`]),
//! a `\Redis` of the master that a `RedisSentinel` names, and a
//! `\Predis\Client` (the `predis` crate, php2rust/predis--predis-rs) of one
//! server, a cluster, a replication or its Sentinels. The other classes
//! upstream accepts are those of an extension that this port does not have
//! (Relay): a DSN or a `class` option that needs one is refused as
//! PHP refuses a class that does not exist, with upstream's messages.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/RedisTrait.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use psr_cache::Throwable;

use crate::exception::Exception;
use crate::marshaller::{self, MarshallerInterface, PhpException};
use crate::php_redis::{self, Auth, Command, ConnectParams, Redis, TlsOptions};
use crate::php_redis_cluster::{self, RedisCluster};
use crate::value_wrapper::Packed;

/// `RedisArray::class`.
pub const REDIS_ARRAY_CLASS: &str = "RedisArray";
/// `\Predis\Client::class`.
pub const PREDIS_CLIENT_CLASS: &str = "Predis\\Client";

/// A Redis connection, as the pools take it.
#[derive(Debug, Clone)]
pub enum RedisConnection {
    /// `\Redis` or `RedisProxy`.
    Redis(Arc<Redis>),
    /// `\RedisArray`.
    Array(Arc<RedisArray>),
    /// `\RedisCluster` or `RedisClusterProxy`.
    Cluster(Arc<RedisCluster>),
    /// `\Predis\Client`.
    Predis(predis::Client),
}

impl RedisConnection {
    /// `if ($redis instanceof LazyObjectInterface) { $redis->resetLazyObject(); }`:
    /// a lazy connection connects again when used next.
    pub fn reset_lazy_object(&self) {
        match self {
            Self::Redis(redis) => redis.reset_lazy_object(),
            Self::Cluster(cluster) => cluster.reset_lazy_object(),
            Self::Array(_) | Self::Predis(_) => {}
        }
    }

    /// What `RedisTrait::reset(true)` does: a lazy connection connects again
    /// when used next; a Predis client of one server that is not persistent
    /// disconnects.
    pub(crate) fn close_on_shutdown(&self) {
        if let Self::Predis(client) = self {
            if let Some(node) = client.connection().as_node()
                && !node
                    .parameters()
                    .get("persistent")
                    .is_some_and(Value::is_truthy)
            {
                client.disconnect();
            }
        } else {
            self.reset_lazy_object();
        }
    }

    /// `get_class()`.
    pub fn class(&self) -> &'static str {
        match self {
            Self::Redis(redis) => redis.class(),
            Self::Array(_) => REDIS_ARRAY_CLASS,
            Self::Cluster(cluster) => cluster.class(),
            Self::Predis(_) => PREDIS_CLIENT_CLASS,
        }
    }

    /// The `\Redis` of a `Redis` connection.
    pub fn as_redis(&self) -> Option<&Arc<Redis>> {
        match self {
            Self::Redis(redis) => Some(redis),
            Self::Array(_) | Self::Cluster(_) | Self::Predis(_) => None,
        }
    }

    /// The `\RedisArray` of an `Array` connection.
    pub fn as_array(&self) -> Option<&Arc<RedisArray>> {
        match self {
            Self::Array(array) => Some(array),
            Self::Redis(_) | Self::Cluster(_) | Self::Predis(_) => None,
        }
    }

    /// The `\RedisCluster` of a `Cluster` connection.
    pub fn as_cluster(&self) -> Option<&Arc<RedisCluster>> {
        match self {
            Self::Cluster(cluster) => Some(cluster),
            Self::Redis(_) | Self::Array(_) | Self::Predis(_) => None,
        }
    }

    /// The `\Predis\Client` of a `Predis` connection.
    pub fn as_predis(&self) -> Option<&predis::Client> {
        match self {
            Self::Predis(client) => Some(client),
            Self::Redis(_) | Self::Array(_) | Self::Cluster(_) => None,
        }
    }

    /// `init()`'s copy of a `\Predis\Client` whose `exceptions` option is
    /// on: a client over the same connection with the option off (error
    /// replies are then values). Other connections are kept.
    #[must_use]
    pub fn without_predis_exceptions(self) -> Self {
        match self {
            Self::Predis(client) if client.options().exceptions() => {
                let options = client.options().with_exceptions(false);
                Self::Predis(predis::Client::from_connection(
                    client.connection().clone(),
                    options,
                ))
            }
            other => other,
        }
    }

    /// `$redis->$name($key, ...$args)`: a command on one key, sent to
    /// the instance of an array or the node of a cluster that holds it.
    /// An error reply of Predis is `Err` (its `ErrorInterface`); phpredis
    /// gives `false` for one.
    ///
    /// # Errors
    ///
    /// What the client throws.
    pub fn call(&self, name: &'static str, key: &[u8], args: &[&[u8]]) -> Result<Reply, Throwable> {
        let command = Command {
            name,
            args: std::iter::once(key)
                .chain(args.iter().copied())
                .map(<[u8]>::to_vec)
                .collect(),
            keys: vec![0],
        };
        match self {
            Self::Redis(redis) => redis.command(&command).map(Ok),
            Self::Array(array) => array.instance_for(key).command(&command).map(Ok),
            Self::Cluster(cluster) => cluster.command(&command).map(Ok),
            Self::Predis(client) => match client.call(name, predis_arguments(&command.args)) {
                Ok(predis::Response::Error(error)) => Ok(Err(error.message().to_owned())),
                Ok(response) => Ok(Ok(response.to_value())),
                Err(e) => Err(predis_error(e)),
            },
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
            Self::Cluster(cluster) => cluster.set_option(option, value),
            // a \Predis\Client has no setOption()
            Self::Predis(_) => false,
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
        Self::with_tls(hosts, timeout, read_timeout, auth, &TlsOptions::default())
    }

    /// [`new()`](Self::new) with the `stream` option for `tls://` hosts.
    pub fn with_tls(
        hosts: Vec<String>,
        timeout: f64,
        read_timeout: f64,
        auth: Option<&Auth>,
        tls: &TlsOptions,
    ) -> Self {
        let instances = hosts
            .iter()
            .map(|host| {
                let mut params = host_params(host, timeout, read_timeout, auth.cloned());
                params.tls = tls.clone();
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
        tls: TlsOptions::default(),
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

/// `filter_var($value, FILTER_VALIDATE_BOOLEAN, FILTER_NULL_ON_FAILURE)`
/// of the DSN's parameter `name`.
///
/// # Errors
///
/// `InvalidArgumentException` for a value that is no boolean.
fn validate_bool(name: &str, value: &Value) -> Result<Value, Throwable> {
    php2rs_compatibility_tools::value::filter::filter_var(
        value,
        php2rs_compatibility_tools::value::filter::FILTER_VALIDATE_BOOLEAN,
        &Value::Int(php2rs_compatibility_tools::value::filter::FILTER_NULL_ON_FAILURE),
    )
    .ok()
    .filter(|v| !v.is_null())
    .ok_or_else(|| {
        invalid(format!(
            "Invalid Redis DSN: parameter \"{name}\" must be a boolean."
        ))
    })
}

/// The stream options of `ssl` that are booleans.
const BOOLEAN_STREAM_OPTIONS: [&str; 7] = [
    "allow_self_signed",
    "capture_peer_cert",
    "capture_peer_cert_chain",
    "disable_compression",
    "SNI_enabled",
    "verify_peer",
    "verify_peer_name",
];

/// `filterSslOptions($params['ssl'] ?? [])`, for its exception.
fn check_ssl_options(ssl: &Value) -> Result<(), Throwable> {
    let Value::Array(ssl) = ssl else {
        return Ok(());
    };
    for name in BOOLEAN_STREAM_OPTIONS {
        if let Some(value) = get(ssl, name) {
            validate_bool(&format!("ssl[{name}]"), value)?;
        }
    }
    Ok(())
}

/// The options of the `ssl` parameter for a connection of ext-redis.
fn tls_options(ssl: &Value) -> Result<TlsOptions, Throwable> {
    TlsOptions::from_php(ssl).map_err(|e| invalid(format!("Redis connection failed: {e}")))
}

/// The `ssl` of `array` with its boolean stream options given as strings
/// made booleans; `prefix` goes before `ssl[…]` in the message.
fn boolean_stream_options(array: &mut PhpArray, prefix: &str) -> Result<(), Throwable> {
    let Some(Value::Array(ssl)) = get(array, "ssl") else {
        return Ok(());
    };
    let mut ssl = ssl.clone();
    for name in BOOLEAN_STREAM_OPTIONS {
        if let Some(value @ Value::String(_)) = get(&ssl, name) {
            let parameter = if prefix.is_empty() {
                format!("ssl[{name}]")
            } else {
                format!("{prefix}[ssl][{name}]")
            };
            let value = validate_bool(&parameter, value)?;
            ssl.insert(name, value);
        }
    }
    array.insert("ssl", Value::Array(ssl));
    Ok(())
}

/// The scheme and address of a `host[…]` query parameter.
fn host_entry(host: &str, tcp_scheme: &str) -> Result<PhpArray, Throwable> {
    let mut entry = PhpArray::new();
    let Some((name, port)) = host.rsplit_once(':') else {
        entry.insert("scheme", Value::from(tcp_scheme));
        entry.insert("host", Value::from(host));
        entry.insert("port", Value::Int(6379));
        return Ok(entry);
    };
    let number = php2rs_compatibility_tools::value::ops::to_int(&Value::from(port));
    if host.starts_with('/') && number == 0 {
        entry.insert("scheme", Value::from("unix"));
        entry.insert("path", Value::from(name));
    } else if !name.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) && number != 0 {
        entry.insert("scheme", Value::from(tcp_scheme));
        entry.insert("host", Value::from(name));
        entry.insert("port", Value::Int(number));
    } else {
        return Err(invalid(format!(
            "Invalid Redis DSN: query parameter \"host[{host}]\" must be like \"host[hostname:port]\" or \"host[/path/to/socket:]\"."
        )));
    }
    Ok(entry)
}

/// The host of `tls://host:port` or `ssl://host:port`, a key of the query
/// parameter `host`.
fn without_tls_scheme(host: &Key) -> Option<Key> {
    let Key::Str(host) = host else {
        return None;
    };
    let (scheme, rest) = host.as_bytes().split_at_checked(6)?;
    (scheme.eq_ignore_ascii_case(b"tls://") || scheme.eq_ignore_ascii_case(b"ssl://"))
        .then(|| Key::from_bytes(rest))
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
            String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurldecode(
                s.as_bytes(),
            ))
            .into_owned()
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
/// connection or a Sentinel that does not know the service; what Predis
/// throws for `\Predis\Client`.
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
    // parse_url() rejects "//" when no host nor path follows
    let rest = match rest.strip_prefix("file://?") {
        Some(query) => format!("file:?{query}"),
        None => rest,
    };
    let url = php2rs_compatibility_tools::value::url::parse_url(rest.as_bytes())
        .ok_or_else(|| invalid("Invalid Redis DSN."))?;
    let mut params = url.to_array();

    let mut query = PhpArray::new();
    let mut hosts: Vec<PhpArray> = Vec::new();

    let mut tls = scheme == "rediss" || scheme == "valkeys";
    let mut tcp_scheme = if tls { "tls" } else { "tcp" };

    if let Some(q) = &url.query {
        query = php2rs_compatibility_tools::value::vars::parse_str(q);

        if let Some(host_param) = get(&query, "host") {
            let Value::Array(mut host_param) = host_param.clone() else {
                return Err(invalid(
                    "Invalid Redis DSN: query parameter \"host\" must be an array.",
                ));
            };
            if host_param
                .iter()
                .any(|(host, _)| without_tls_scheme(host).is_some())
            {
                // a host written as "tls://host:port" asks for TLS on all connections, like "rediss:"
                tls = true;
                tcp_scheme = "tls";
                host_param = host_param
                    .iter()
                    .map(|(host, parameters)| {
                        let host = without_tls_scheme(host).unwrap_or_else(|| host.clone());
                        (host, parameters.clone())
                    })
                    .collect();
            }
            for (host, parameters) in host_param.iter() {
                let host = match host {
                    Key::Int(_) => {
                        return Err(invalid(
                            "Invalid Redis DSN: query parameter \"host\" must list hosts as keys, like \"host[hostname:port]\".",
                        ));
                    }
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                let mut parameters = match parameters {
                    Value::Array(p) => p.clone(),
                    other => php2rs_compatibility_tools::value::vars::parse_str(
                        other.to_php_string().unwrap_or_default().as_bytes(),
                    ),
                };
                boolean_stream_options(&mut parameters, &format!("host[{host}]"))?;
                let mut entry = host_entry(&host, tcp_scheme)?;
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

    boolean_stream_options(&mut params, "")?;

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

    let sentinel = get(&params, "sentinel")
        .filter(|v| !matches!(v, Value::Null))
        .map(string_of);
    let sentinel_auth = if sentinel.is_none() {
        if !isset(&params, "auth")
            && let Some(auth) = &auth
        {
            params.insert("auth", auth.clone());
        }
        None
    } else {
        let sentinel_auth = get(&params, "auth").cloned().unwrap_or(Value::Null);
        if let Some(auth) = &auth {
            params.insert("auth", auth.clone());
        }
        Some(sentinel_auth)
    };

    for v in [get(&params, "auth"), sentinel_auth.as_ref()] {
        if let Some(Value::Array(v)) = v
            && (!v.is_list() || v.len() != 2)
        {
            return Err(invalid(
                "Invalid Redis DSN: the \"auth\" parameter must be a string, or a list of exactly two elements for ACL, \"[username, password]\".",
            ));
        }
    }

    for option in ["lazy", "persistent", "cluster"] {
        let value = get(&params, option).cloned().unwrap_or(Value::Bool(false));
        let value = match value {
            Value::Bool(_) => value,
            Value::Null if option != "lazy" => Value::Bool(false),
            Value::Null => Value::Null,
            other => validate_bool(option, &other)?,
        };
        params.insert(option, value);
    }

    let cluster = get(&params, "cluster").is_some_and(Value::is_truthy);
    if cluster && sentinel.is_some() {
        return Err(invalid(
            "Cannot use both \"cluster\" and \"sentinel\" at the same time.",
        ));
    }
    let class = match get(&params, "class") {
        Some(Value::Null) | None => {
            if cluster {
                php_redis_cluster::REDIS_CLUSTER_CLASS.to_owned()
            } else if sentinel.is_none() && hosts.len() > 1 {
                REDIS_ARRAY_CLASS.to_owned()
            } else {
                php_redis::REDIS_CLASS.to_owned()
            }
        }
        Some(class) => string_of(class),
    };

    let timeout = php2rs_compatibility_tools::value::ops::to_float(
        get(&params, "timeout").unwrap_or(&Value::Int(30)),
    );
    let read_timeout = php2rs_compatibility_tools::value::ops::to_float(
        get(&params, "read_timeout").unwrap_or(&Value::Int(0)),
    );
    let tcp_keepalive = php2rs_compatibility_tools::value::ops::to_int(
        get(&params, "tcp_keepalive").unwrap_or(&Value::Int(0)),
    );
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
            port: u16::try_from(php2rs_compatibility_tools::value::ops::to_int(
                get(host, "port").unwrap_or(&Value::Int(0)),
            ))
            .unwrap_or(0),
            timeout,
            read_timeout,
            auth,
            tls: TlsOptions::default(),
        };
        // the Sentinels to ask for the master, with the Sentinel's auth
        let sentinels: Vec<ConnectParams> = hosts
            .iter()
            .map(|host| ConnectParams {
                host: match get(host, "host") {
                    Some(h) => tls_host(h),
                    None => string_of(get(host, "path").unwrap_or(&Value::Null)),
                },
                port: u16::try_from(php2rs_compatibility_tools::value::ops::to_int(
                    get(host, "port").unwrap_or(&Value::Int(0)),
                ))
                .unwrap_or(0),
                timeout,
                read_timeout,
                auth: auth_of(sentinel_auth.as_ref()),
                tls: TlsOptions::default(),
            })
            .collect();
        let dbindex = get(&params, "dbindex").cloned().unwrap_or(Value::Int(0));
        let ssl = get(&params, "ssl").cloned().unwrap_or(Value::Null);
        let initializer = move || -> Result<Redis, Throwable> {
            check_ssl_options(&ssl)?;
            let mut connect = connect.clone();
            connect.tls = tls_options(&ssl)?;
            if let Some(service) = &sentinel {
                let address = sentinels.iter().find_map(|params| {
                    let params = ConnectParams {
                        tls: connect.tls.clone(),
                        ..params.clone()
                    };
                    php_redis::RedisSentinel::new(params)
                        .get_master_addr_by_name(service)
                        .ok()
                        .flatten()
                });
                let Some((host, port)) = address else {
                    return Err(invalid(format!(
                        "Failed to retrieve master information from sentinel \"{service}\"."
                    )));
                };
                connect.host = if tls { format!("tls://{host}") } else { host };
                connect.port = port;
            }
            let redis = Redis::new();
            let connected = redis
                .connect(connect)
                .map_err(|e| invalid(format!("Redis connection failed: {e}")))?;
            if !connected || !redis.is_connected() {
                return Err(invalid("Redis connection failed: ."));
            }
            if tcp_keepalive > 0 {
                redis.set_option(php_redis::OPT_TCP_KEEPALIVE, &Value::Int(tcp_keepalive));
            }
            let selected = redis
                .select(php2rs_compatibility_tools::value::ops::to_int(&dbindex))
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
        let ssl = get(&params, "ssl").unwrap_or(&Value::Null);
        check_ssl_options(ssl)?;
        let ssl = tls_options(ssl)?;
        let array = RedisArray::with_tls(hosts, timeout, read_timeout, auth.as_ref(), &ssl);
        if tcp_keepalive > 0 {
            for redis in &array.instances {
                redis.set_option(php_redis::OPT_TCP_KEEPALIVE, &Value::Int(tcp_keepalive));
            }
        }
        return Ok(RedisConnection::Array(Arc::new(array)));
    }

    if normalized.eq_ignore_ascii_case(php_redis_cluster::REDIS_CLUSTER_CLASS)
        || normalized.eq_ignore_ascii_case(php_redis_cluster::REDIS_CLUSTER_PROXY_CLASS)
    {
        let seeds: Vec<String> = hosts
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
        let ssl = get(&params, "ssl").cloned().unwrap_or(Value::Null);
        let initializer = move || -> Result<RedisCluster, Throwable> {
            let ssl = tls_options(&ssl)?;
            let auth = auth.as_ref();
            let cluster = RedisCluster::connect_with(&seeds, timeout, read_timeout, auth, &ssl)
                .map_err(|e| invalid(format!("Redis connection failed: {e}")))?;
            if tcp_keepalive > 0 {
                cluster.set_option(php_redis::OPT_TCP_KEEPALIVE, &Value::Int(tcp_keepalive));
            }
            Ok(cluster)
        };
        let cluster = if get(&params, "lazy").is_some_and(Value::is_truthy) {
            RedisCluster::lazy(Box::new(initializer))
        } else {
            initializer()?
        };
        return Ok(RedisConnection::Cluster(Arc::new(cluster)));
    }

    if normalized.eq_ignore_ascii_case(PREDIS_CLIENT_CLASS) {
        return predis_connection(params, hosts, sentinel_auth.as_ref(), tls);
    }

    // Relay is not ported: PHP without it does not have its classes
    Err(invalid(format!("Class \"{class}\" does not exist.")))
}

/// The Sentinel credentials (`sentinel_auth`) on each Sentinel host that has
/// none of its own.
fn add_sentinel_auth(hosts: &mut [PhpArray], sentinel_auth: Option<&Value>) {
    let Some(auth) = sentinel_auth.filter(|a| !matches!(a, Value::Null)) else {
        return;
    };
    {
        let (username, password) = match auth {
            Value::Array(pair) => {
                let mut items = pair.values();
                (
                    items.next().cloned(),
                    items.next().cloned().unwrap_or(Value::Null),
                )
            }
            password => (None, password.clone()),
        };
        for host in hosts.iter_mut() {
            if !isset(host, "password") {
                host.insert("password", password.clone());
            }
            if let Some(username) = &username
                && !isset(host, "username")
            {
                host.insert("username", username.clone());
            }
        }
    }
}

/// `createConnection()` with a `\Predis\Client` class: the client of the
/// hosts, its options the parameters that are not connection options.
///
/// # Errors
///
/// `NotSupportedException` of Predis for a cluster (not ported).
fn predis_connection(
    mut params: PhpArray,
    mut hosts: Vec<PhpArray>,
    sentinel_auth: Option<&Value>,
    tls: bool,
) -> Result<RedisConnection, Throwable> {
    if get(&params, "cluster").is_some_and(Value::is_truthy) {
        params.insert("cluster", Value::from("redis"));
    } else {
        params.remove(&Key::from("cluster"));
    }
    let sentinel = isset(&params, "sentinel");
    if sentinel {
        params.insert("replication", Value::from("sentinel"));
        let service = get(&params, "sentinel").cloned().unwrap_or(Value::Null);
        params.insert("service", service);
    }
    let mut parameters = match get(&params, "parameters") {
        Some(Value::Array(p)) => p.clone(),
        _ => PhpArray::new(),
    };
    let mut defaults = PhpArray::new();
    defaults.insert(
        "persistent",
        get(&params, "persistent").cloned().unwrap_or(Value::Null),
    );
    defaults.insert(
        "timeout",
        get(&params, "timeout").cloned().unwrap_or(Value::Null),
    );
    defaults.insert(
        "read_write_timeout",
        get(&params, "read_timeout").cloned().unwrap_or(Value::Null),
    );
    defaults.insert("tcp_nodelay", Value::Bool(true));
    add(&mut parameters, &defaults);
    if let Some(dbindex) = get(&params, "dbindex")
        && dbindex.is_truthy()
    {
        parameters.insert("database", dbindex.clone());
    }
    match get(&params, "auth").cloned() {
        Some(Value::Array(pair)) => {
            // ACL
            let mut items = pair.values();
            parameters.insert("username", items.next().cloned().unwrap_or(Value::Null));
            parameters.insert("password", items.next().cloned().unwrap_or(Value::Null));
        }
        Some(Value::Null) | None => {}
        Some(password) => {
            parameters.insert("password", password);
        }
    }
    if tls {
        // the nodes that a Sentinel or a cluster names
        let mut defaults = PhpArray::new();
        defaults.insert("scheme", Value::from("tls"));
        if let Some(ssl) = get(&params, "ssl").filter(|v| !v.is_null()) {
            defaults.insert("ssl", ssl.clone());
        }
        add(&mut parameters, &defaults);
    }
    params.insert("parameters", Value::Array(parameters));

    if sentinel {
        add_sentinel_auth(&mut hosts, sentinel_auth);
    }

    if let Some(ssl) = get(&params, "ssl").filter(|v| !matches!(v, Value::Null)) {
        let ssl = ssl.clone();
        for host in &mut hosts {
            if !isset(host, "ssl") {
                host.insert("ssl", ssl.clone());
            }
        }
    }

    let cluster = isset(&params, "cluster");
    let hosts = if hosts.len() == 1 && !cluster && !sentinel {
        Value::Array(hosts.remove(0))
    } else {
        let failover = string_of(get(&params, "failover").unwrap_or(&Value::Null));
        if matches!(failover.as_str(), "slaves" | "distribute") && !isset(&params, "replication") {
            params.insert("replication", Value::Bool(true));
            if let Some(first) = hosts.first_mut()
                && first.get(&Key::from("alias")).is_none()
            {
                first.insert("alias", Value::from("master"));
            }
        }
        Value::Array(PhpArray::list(hosts.into_iter().map(Value::Array)))
    };
    params.insert("exceptions", Value::Bool(false));

    // array_diff_key($params, array_diff_key(self::$defaultConnectionOptions,
    // ['cluster' => null]))
    let mut options = PhpArray::new();
    let connection_options = default_connection_options();
    for (key, value) in params.iter() {
        let is_connection_option = connection_options.get(key).is_some()
            && !matches!(key, Key::Str(k) if k.as_bytes() == b"cluster");
        if !is_connection_option {
            options.insert(key.clone(), value.clone());
        }
    }
    let client = predis::Client::new(&hosts, &Value::Array(options)).map_err(predis_error)?;
    if sentinel && let Some(replication) = client.connection().as_sentinel() {
        let timeout = php2rs_compatibility_tools::value::ops::to_float(
            get(&params, "timeout").unwrap_or(&Value::Null),
        );
        replication.set_sentinel_timeout(timeout);
    }
    Ok(RedisConnection::Predis(client))
}

/// A Predis exception, thrown as PHP throws it.
fn predis_error(e: predis::Exception) -> Throwable {
    PhpException::thrown(e.class.name(), e.message)
}

/// The arguments of a command, as Predis takes them.
fn predis_arguments(args: &[Vec<u8>]) -> Vec<Value> {
    args.iter()
        .map(|a| Value::String(a.clone().into()))
        .collect()
}

/// `$client->$command(...$args)`.
pub(crate) fn predis_call(
    client: &predis::Client,
    name: &str,
    args: Vec<Value>,
) -> Result<Value, Throwable> {
    client
        .call(name, args)
        .map(|r| r.to_value())
        .map_err(predis_error)
}

/// A reply of Predis' pipeline as phpredis gives it: a status `OK` is
/// `true`, an error reply is its message (the `ErrorInterface` upstream
/// checks for).
fn predis_reply(response: predis::Response) -> Reply {
    match response {
        predis::Response::Status(status) if status.payload() == "OK" => Ok(Value::Bool(true)),
        predis::Response::Error(error) => Err(error.message().to_owned()),
        other => Ok(other.to_value()),
    }
}

/// `getHosts()` of a `\Predis\Client`: a client of each node of a
/// cluster; for a replication, the client once switched to the master
/// (`switchToMaster()`); else the client.
///
/// # Errors
///
/// What asking the cluster for its nodes throws.
pub(crate) fn predis_hosts(client: &predis::Client) -> Result<Vec<predis::Client>, Throwable> {
    let connection = client.connection();
    if connection.is_cluster() {
        return Ok(connection
            .nodes()
            .map_err(predis_error)?
            .into_iter()
            .map(|node| predis::Client::from_connection(node, predis::Options::default()))
            .collect());
    }
    if connection.is_replication() {
        connection.switch_to_master().map_err(predis_error)?;
    }
    Ok(vec![client.clone()])
}

/// `$prefix` of a `\Predis\Client`: its `prefix` option.
pub(crate) fn predis_prefix(client: &predis::Client) -> Vec<u8> {
    client
        .options()
        .prefix()
        .map_or_else(Vec::new, |p| p.prefix().to_vec())
}

/// `$host->info($section)` of a `\Predis\Client`: the sections of the
/// reply, or `null` for an error reply.
pub(crate) fn predis_info(
    client: &predis::Client,
    section: Option<&str>,
) -> Result<Value, Throwable> {
    predis_call(
        client,
        "INFO",
        section.map(Value::from).into_iter().collect(),
    )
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
            RedisConnection::Cluster(cluster) => {
                // phpredis' \RedisCluster has no pipeline: one command at a
                // time
                let cmds: Vec<Command> = commands.iter().map(|(_, c)| c.clone()).collect();
                if is_eval {
                    cluster.clear_last_error();
                }
                let results = cluster.pipeline(&cmds)?;
                let error = if is_eval {
                    cluster.get_last_error()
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
            RedisConnection::Predis(client) => {
                let calls = commands
                    .iter()
                    .map(|(_, c)| (c.name, predis_arguments(&c.args)))
                    .collect();
                let results = client.pipeline(calls).map_err(predis_error)?;
                commands
                    .into_iter()
                    .zip(results)
                    .map(|((id, _), r)| (id, predis_reply(r)))
                    .collect()
            }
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

    /// The `\Redis` of each host (`getHosts()`: the masters of a
    /// cluster, as `RedisClusterNodeProxy` runs commands on them; none for
    /// Predis).
    ///
    /// # Errors
    ///
    /// What connecting a lazy `RedisClusterProxy` throws.
    pub(crate) fn hosts(&self) -> Result<Vec<Arc<Redis>>, Throwable> {
        Ok(match &self.redis {
            RedisConnection::Redis(redis) => vec![Arc::clone(redis)],
            RedisConnection::Array(array) => array.instances.clone(),
            RedisConnection::Cluster(cluster) => cluster.master_connections()?,
            RedisConnection::Predis(_) => Vec::new(),
        })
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
            RedisConnection::Cluster(cluster) => match cluster.mget(ids)? {
                Value::Array(values) if values.len() == ids.len() => {
                    values.iter().map(|(_, v)| v.clone()).collect()
                }
                _ => return Ok(Vec::new()),
            },
            RedisConnection::Predis(client) if client.connection().is_cluster() => {
                // a cluster: one GET per key
                let calls = ids
                    .iter()
                    .map(|id| ("GET", predis_arguments(std::slice::from_ref(id))))
                    .collect();
                client
                    .pipeline(calls)
                    .map_err(predis_error)?
                    .into_iter()
                    .map(|r| predis_reply(r).unwrap_or(Value::Bool(false)))
                    .collect()
            }
            RedisConnection::Predis(client) => {
                match predis_call(client, "MGET", predis_arguments(ids))? {
                    Value::Array(values) if values.len() == ids.len() => {
                        values.iter().map(|(_, v)| v.clone()).collect()
                    }
                    _ => return Ok(Vec::new()),
                }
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
            RedisConnection::Cluster(cluster) => return Ok(cluster.exists(id)?.is_truthy()),
            RedisConnection::Predis(client) => {
                return Ok(
                    predis_call(client, "EXISTS", predis_arguments(&[id.to_vec()]))?.is_truthy(),
                );
            }
        };
        Ok(redis.exists(id)?.is_truthy())
    }

    /// `doClear($namespace)`.
    pub(crate) fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        if let RedisConnection::Predis(client) = &self.redis {
            return self.predis_clear(client, namespace);
        }
        let mut cleared = true;
        for host in self.hosts()? {
            let host_prefix = host.prefix();
            if namespace.is_empty() && host_prefix.is_empty() {
                cleared = host.flush_db()? && cleared;
                continue;
            }
            let info = host.info(Some("Server"))?;
            let version = info
                .get(&Key::from("redis_version"))
                .map_or_else(|| "2.0".to_owned(), string_of);

            let scan_prefix = php2rs_compatibility_tools::value::ops::to_int(
                &host.get_option(php_redis::OPT_SCAN),
            ) & php_redis::SCAN_PREFIX
                != 0;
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
                    cleared = self.do_delete(&keys)? && cleared;
                }
                if cursor == 0 {
                    break;
                }
            }
        }
        Ok(cleared)
    }

    /// `doClear($namespace)` on a `\Predis\Client` (of one server).
    fn predis_clear(&self, client: &predis::Client, namespace: &[u8]) -> Result<bool, Throwable> {
        let prefix = predis_prefix(client);
        let mut cleared = true;
        for host in predis_hosts(client)? {
            cleared = self.predis_clear_host(&host, &prefix, namespace)? && cleared;
        }
        Ok(cleared)
    }

    /// `doClear()` on one `\Predis\Client` of `getHosts()`.
    fn predis_clear_host(
        &self,
        client: &predis::Client,
        prefix: &[u8],
        namespace: &[u8],
    ) -> Result<bool, Throwable> {
        if namespace.is_empty() {
            return Ok(predis_call(client, "FLUSHDB", Vec::new())?.is_truthy());
        }
        let info = predis_info(client, Some("Server"))?;
        let version = match &info {
            Value::Array(info) => {
                let server = match info.get(&Key::from("Server")) {
                    Some(Value::Array(server)) => server,
                    _ => info,
                };
                server
                    .get(&Key::from("redis_version"))
                    .map_or_else(|| "2.0".to_owned(), string_of)
            }
            _ => "2.0".to_owned(),
        };
        let mut pattern = prefix.to_vec();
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
            return Ok(predis_call(
                client,
                "EVAL",
                vec![
                    Value::from(script),
                    Value::Int(0),
                    Value::String(pattern.into()),
                ],
            )?
            .is_truthy());
        }

        let mut cleared = true;
        let mut cursor = Value::Int(0);
        loop {
            let reply = predis_call(
                client,
                "SCAN",
                vec![
                    cursor,
                    Value::from("MATCH"),
                    Value::String(pattern.clone().into()),
                    Value::from("COUNT"),
                    Value::Int(1000),
                ],
            )?;
            let Value::Array(reply) = reply else {
                break;
            };
            let mut items = reply.values();
            cursor = items.next().cloned().unwrap_or(Value::Int(0));
            if let Some(Value::Array(keys)) = items.next()
                && !keys.is_empty()
            {
                let keys: Vec<Vec<u8>> = keys
                    .values()
                    .map(|k| {
                        let k = k.to_php_string().unwrap_or_default();
                        k.as_bytes()
                            .get(prefix.len()..)
                            .map_or_else(Vec::new, <[u8]>::to_vec)
                    })
                    .collect();
                cleared = self.do_delete(&keys)? && cleared;
            }
            if !cursor.is_truthy() {
                break;
            }
        }
        Ok(cleared)
    }

    /// `unlink()`, or `del()` once `UNLINK` failed, on a `\Predis\Client`:
    /// Predis 2.4 has no `UNLINK` command, so the first call fails with a
    /// `ClientException` and `DEL` is used.
    fn predis_delete(client: &predis::Client, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let is_error = |r: &predis::Response| matches!(r, predis::Response::Error(_));
        if client.connection().is_cluster() {
            // one DEL per key (Predis 2.4 has no UNLINK command class)
            let calls = ids
                .iter()
                .map(|id| ("DEL", predis_arguments(std::slice::from_ref(id))))
                .collect();
            let results = client.pipeline(calls).map_err(predis_error)?;
            return Ok(!results.iter().any(is_error));
        }
        if UNLINK.load(Ordering::Relaxed) {
            if let Ok(result) = client.call("UNLINK", predis_arguments(ids)) {
                return Ok(!is_error(&result));
            }
            UNLINK.store(false, Ordering::Relaxed);
        }
        let result = client
            .call("DEL", predis_arguments(ids))
            .map_err(predis_error)?;
        Ok(!is_error(&result))
    }

    /// `unlink()`, or `del()` once `UNLINK` failed: whether the server
    /// took the command.
    fn delete_with(
        unlink: impl FnOnce() -> Result<Value, Throwable>,
        del: impl FnOnce() -> Result<Value, Throwable>,
    ) -> Result<bool, Throwable> {
        if UNLINK.load(Ordering::Relaxed) {
            if unlink().is_ok_and(|v| !matches!(v, Value::Bool(false))) {
                return Ok(true);
            }
            UNLINK.store(false, Ordering::Relaxed);
        }
        Ok(!matches!(del()?, Value::Bool(false)))
    }

    /// `doDelete($ids)`.
    pub(crate) fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        if ids.is_empty() {
            return Ok(true);
        }
        match &self.redis {
            RedisConnection::Redis(redis) => {
                Self::delete_with(|| redis.unlink(ids), || redis.del(ids))
            }
            RedisConnection::Array(array) => {
                let mut ok = true;
                for id in ids {
                    let redis = array.instance_for(id);
                    let id = std::slice::from_ref(id);
                    ok &= Self::delete_with(|| redis.unlink(id), || redis.del(id))?;
                }
                Ok(ok)
            }
            RedisConnection::Cluster(cluster) => {
                Self::delete_with(|| cluster.unlink(ids), || cluster.del(ids))
            }
            RedisConnection::Predis(client) => Self::predis_delete(client, ids),
        }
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
