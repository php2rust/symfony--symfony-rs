//! Port of Symfony\Component\Cache\Adapter\MemcachedAdapter.php: an
//! [`AbstractAdapter`] over ext-memcached's `\Memcached`
//! ([`crate::php_memcached`]), and `createConnection()` with its DSNs and
//! options.
//!
//! The client is always a `\Memcached` (upstream also takes a lazy proxy
//! of one, which has no port here). `createConnection()` turns PHP's
//! warnings into an `ErrorException` and an unknown hash, serializer or
//! distribution name into PHP's `Error`, as upstream does with
//! `set_error_handler()` and `\constant()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/MemcachedAdapter.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOLEAN, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::exception::{Exception, Kind};
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};
use crate::php_memcached::{self as memcached, Deleted, Memcached, Server};
use crate::value_wrapper::Packed;

/// `MemcachedAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\MemcachedAdapter";

/// `RESERVED_MEMCACHED`: the bytes memcached's keys cannot hold.
const RESERVED_MEMCACHED: &[u8] = b" \n\r\t\x0b\x0c\0";
/// `RESERVED_PSR6`: the bytes they become (PSR-6 keys cannot hold them).
const RESERVED_PSR6: &[u8] = b"@()\\{}/";
/// `MAX_KEY_LENGTH`.
const MAX_KEY_LENGTH: usize = 250;

/// `Symfony\Component\Cache\Adapter\MemcachedAdapter`.
pub type MemcachedAdapter = AbstractAdapter<MemcachedBackend>;

/// The client and marshaller behind a [`MemcachedAdapter`].
#[derive(Clone)]
pub struct MemcachedBackend {
    client: Arc<Memcached>,
    marshaller: Arc<dyn MarshallerInterface>,
    max_id_length: usize,
}

impl std::fmt::Debug for MemcachedBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemcachedBackend")
            .field("max_id_length", &self.max_id_length)
            .finish_non_exhaustive()
    }
}

fn cache_exception(message: impl Into<String>) -> Throwable {
    Exception::new(Kind::Cache, message).thrown()
}

impl AbstractAdapter<MemcachedBackend> {
    /// `new MemcachedAdapter($client, $namespace, $defaultLifetime,
    /// $marshaller)`.
    ///
    /// # Errors
    ///
    /// Upstream's `CacheException` when the client's serializer is not
    /// `php` or `igbinary`, or the namespace's `InvalidArgumentException`.
    pub fn create(
        client: Arc<Memcached>,
        namespace: &[u8],
        default_lifetime: i64,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let serializer = php2rs_compatibility_tools::value::ops::to_int(
            &client.get_option(memcached::OPT_SERIALIZER),
        );
        if serializer != memcached::SERIALIZER_PHP && serializer != memcached::SERIALIZER_IGBINARY {
            return Err(cache_exception(
                "MemcachedAdapter: \"serializer\" option must be \"php\" or \"igbinary\".",
            ));
        }
        let prefix = client
            .get_option(memcached::OPT_PREFIX_KEY)
            .to_php_string()
            .unwrap_or_default();
        let marshaller = match marshaller {
            Some(marshaller) => marshaller,
            None => Arc::new(DefaultMarshaller::new(None, false)?),
        };
        let backend = MemcachedBackend {
            client,
            marshaller,
            max_id_length: MAX_KEY_LENGTH.saturating_sub(prefix.len()),
        };
        let adapter = Self::new(backend, namespace, default_lifetime)?;
        adapter.enable_versioning(true);
        Ok(adapter)
    }

    /// `isSupported()`: the extension is there (3.4.0 > 3.1.5).
    pub const fn is_supported() -> bool {
        true
    }

    /// The client.
    pub fn client(&self) -> &Arc<Memcached> {
        &self.backend().client
    }
}

/// `strtr($key, RESERVED_MEMCACHED, RESERVED_PSR6)`.
fn encode_key(key: &[u8]) -> Vec<u8> {
    translate(key, RESERVED_MEMCACHED, RESERVED_PSR6)
}

fn translate(key: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    key.iter()
        .map(|b| from.iter().position(|f| f == b).map_or(*b, |i| to[i]))
        .collect()
}

impl MemcachedBackend {
    /// `checkResultCode($result)`: success or not found, else upstream's
    /// `CacheException`.
    fn check_result_code(&self) -> Result<(), Throwable> {
        let code = self.client.get_result_code();
        if code == memcached::RES_SUCCESS || code == memcached::RES_NOTFOUND {
            return Ok(());
        }
        Err(cache_exception(format!(
            "MemcachedAdapter client error: {}",
            self.client.get_result_message().to_lowercase()
        )))
    }
}

impl Backend for MemcachedBackend {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(self.max_id_length)
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let encoded: Vec<Vec<u8>> = ids.iter().map(|id| encode_key(id)).collect();
        let keys: Vec<&[u8]> = encoded.iter().map(Vec::as_slice).collect();
        let result = self.client.get_multi(&keys);
        self.check_result_code()?;
        let mut values = Vec::new();
        // array_combine($encodedIds, $ids)
        let by_key: HashMap<&[u8], &Vec<u8>> = keys.iter().copied().zip(ids).collect();
        for (key, value) in result.unwrap_or_default() {
            let bytes = value.to_php_string().unwrap_or_default();
            let value = self.marshaller.unmarshall(bytes.as_bytes())?;
            if let Some(packed) = marshaller::unpack(value) {
                let id = by_key
                    .get(key.as_slice())
                    .map_or_else(|| key.clone(), |id| (*id).clone());
                values.push((id, packed));
            }
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        if self.client.get(&encode_key(id)).is_some() {
            return Ok(true);
        }
        let success = self.client.get_result_code() == memcached::RES_SUCCESS;
        self.check_result_code()?;
        Ok(success)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        // flush() also deletes the keys that do not have the client's prefix
        let has_prefix = self
            .client
            .get_option(memcached::OPT_PREFIX_KEY)
            .to_php_string()
            .is_some_and(|prefix| !prefix.is_empty());
        Ok(namespace.is_empty() && !has_prefix && self.client.flush())
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let encoded: Vec<Vec<u8>> = ids.iter().map(|id| encode_key(id)).collect();
        let keys: Vec<&[u8]> = encoded.iter().map(Vec::as_slice).collect();
        let results = self.client.delete_multi(&keys);
        self.check_result_code()?;
        Ok(results.iter().all(|(_, result)| {
            matches!(
                result,
                Deleted::Yes | Deleted::Code(memcached::RES_NOTFOUND)
            )
        }))
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        let (values, failed) = self.marshaller.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed.is_empty());
        }
        let lifetime = expiration(lifetime);
        let encoded: Vec<(Vec<u8>, Value)> = values
            .into_iter()
            .map(|(key, value)| (encode_key(&key), Value::String(value)))
            .collect();
        let items: Vec<(&[u8], Value)> = encoded
            .iter()
            .map(|(key, value)| (key.as_slice(), value.clone()))
            .collect();
        let stored = self.client.set_multi(&items, lifetime);
        self.check_result_code()?;
        Ok(stored && failed.is_empty())
    }

    /// `reset(true)`: closes the connections to the servers, unless the
    /// client is persistent.
    fn close_on_shutdown(&self) {
        if !self.client.is_persistent() {
            self.client.quit();
        }
    }

    fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// The servers of `createConnection()`: DSNs, or `[$host, $port,
/// $weight]` arrays.
fn servers_of(servers: &Value) -> Vec<Value> {
    match servers {
        Value::Array(list) => list.values().cloned().collect(),
        other => vec![other.clone()],
    }
}

fn invalid(message: &str) -> Throwable {
    Exception::invalid_argument(message)
}

fn text(value: &Value) -> String {
    value
        .to_php_string()
        .map_or_else(String::new, |s| s.to_string_lossy().into_owned())
}

/// `parse_url()` of a DSN after its scheme and credentials, as an array.
fn parse_dsn(dsn: &str) -> Result<PhpArray, Throwable> {
    let rest = &dsn["memcached:".len()..];
    let (slashes, rest) = match rest.strip_prefix("//") {
        Some(rest) => ("//", rest),
        None => ("", rest),
    };
    // `(?:([^@]*+)@)?`: the credentials (no SASL here: they are dropped,
    // as an extension without SASL support cannot use them).
    let rest = rest.find('@').map_or(rest, |at| &rest[at + 1..]);
    let url = php2rs_compatibility_tools::value::url::parse_url(
        format!("file:{slashes}{rest}").as_bytes(),
    )
    .ok_or_else(|| invalid("Invalid Memcached DSN."))?;
    Ok(url.to_array())
}

/// `[$host, $port, $weight]` of a `host[...]` query entry.
fn query_host(host: &Key, weight: &Value) -> Vec<Value> {
    let host = match host {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => s.to_string_lossy().into_owned(),
    };
    let weight = Value::Int(php2rs_compatibility_tools::value::ops::to_int(weight));
    match host.rfind(':') {
        None => vec![Value::from(host.as_str()), Value::Int(11211), weight],
        Some(i) => vec![
            Value::from(&host[..i]),
            Value::Int(php2rs_compatibility_tools::value::ops::to_int(
                &Value::from(&host[i + 1..]),
            )),
            weight,
        ],
    }
}

/// What a DSN names.
struct DsnServers {
    /// The server of the host or the path.
    server: Option<Vec<Value>>,
    /// The servers of the query parameter `host`, which come after all the
    /// others.
    hosts: Vec<Vec<Value>>,
    /// The query without `host`: the options.
    query: PhpArray,
}

/// The servers of a DSN, and its query (options).
fn dsn_servers(dsn: &str) -> Result<DsnServers, Throwable> {
    if !dsn.starts_with("memcached:") {
        return Err(invalid(
            "Invalid Memcached DSN: it does not start with \"memcached:\".",
        ));
    }
    let mut params = parse_dsn(dsn)?;
    let mut query = PhpArray::new();
    let mut hosts = Vec::new();
    if let Some(q) = params.get(&Key::from("query")).cloned() {
        query = php2rs_compatibility_tools::value::vars::parse_str(
            q.to_php_string().unwrap_or_default().as_bytes(),
        );
        if let Some(host_param) = query.remove(&Key::from("host")) {
            let Value::Array(host_param) = host_param else {
                return Err(invalid(
                    "Invalid Memcached DSN: query parameter \"host\" must be an array.",
                ));
            };
            // `$hosts[$host] = ...`: one entry per host, in order.
            let mut unique: Vec<(String, Vec<Value>)> = Vec::new();
            for (host, weight) in host_param.iter() {
                let entry = query_host(host, weight);
                let name = match host {
                    Key::Int(i) => i.to_string(),
                    Key::Str(s) => s.to_string_lossy().into_owned(),
                };
                match unique.iter_mut().find(|(n, _)| *n == name) {
                    Some(slot) => slot.1 = entry,
                    None => unique.push((name, entry)),
                }
            }
            hosts = unique.into_iter().map(|(_, entry)| entry).collect();
            let has_host = params.contains_key(&Key::from("host"));
            let has_path = params.contains_key(&Key::from("path"));
            if !hosts.is_empty() && !has_host && !has_path {
                return Ok(DsnServers {
                    server: None,
                    hosts,
                    query,
                });
            }
        }
    }
    let has_host = params.contains_key(&Key::from("host"));
    if !has_host && !params.contains_key(&Key::from("path")) {
        return Err(invalid("Invalid Memcached DSN: missing host or path."));
    }
    if let Some(path) = params.get(&Key::from("path")).map(text) {
        // preg_match('#/(\d+)$#', $path, $m)
        let digits = path.bytes().rev().take_while(u8::is_ascii_digit).count();
        let before = path.len() - digits;
        if digits > 0 && path[..before].ends_with('/') {
            params.insert("weight", Value::from(&path[before..]));
            params.insert("path", Value::from(&path[..before - 1]));
        }
    }
    let mut defaults = PhpArray::new();
    let host = params
        .get(&Key::from("host"))
        .or_else(|| params.get(&Key::from("path")))
        .cloned()
        .unwrap_or(Value::Null);
    defaults.insert("host", host);
    defaults.insert(
        "port",
        if has_host {
            Value::Int(11211)
        } else {
            Value::Null
        },
    );
    defaults.insert("weight", Value::Int(0));
    params.union(&defaults);
    params.union(&query);
    let get = |key: &str| params.get(&Key::from(key)).cloned().unwrap_or(Value::Null);
    Ok(DsnServers {
        server: Some(vec![get("host"), get("port"), get("weight")]),
        hosts,
        query,
    })
}

/// `MemcachedAdapter::createConnection($servers, $options)`.
///
/// # Errors
///
/// Upstream's `InvalidArgumentException` for an invalid DSN, PHP's
/// `Error` for an unknown hash, serializer or distribution, and an
/// `ErrorException` for an option the extension refuses.
pub fn create_connection(servers: &Value, options: &PhpArray) -> Result<Memcached, Throwable> {
    let persistent_id = options
        .get(&Key::from("persistent_id"))
        .filter(|v| !v.is_null())
        .and_then(Value::to_php_string);
    let client = Memcached::new(persistent_id.as_ref().map(PhpString::as_bytes));
    let mut options = options.clone();

    let mut list: Vec<Vec<Value>> = Vec::new();
    let mut hosts = Vec::new();
    for server in servers_of(servers) {
        if let Value::Array(server) = server {
            list.push(server.values().cloned().collect());
            continue;
        }
        let dsn = dsn_servers(&text(&server))?;
        list.extend(dsn.server);
        hosts.extend(dsn.hosts);
        if !dsn.query.is_empty() {
            let mut merged = dsn.query;
            merged.union(&options);
            options = merged;
        }
    }
    list.extend(hosts);

    let options = option_ids(options, |option, value| set_option(&client, option, &value))?;
    let pairs: Vec<(i64, Value)> = options
        .iter()
        .filter_map(|(key, value)| match key {
            Key::Int(i) => Some((*i, value.clone())),
            Key::Str(_) => None,
        })
        .collect();
    client.set_options(&pairs).map_err(|e| {
        PhpException::thrown(
            "ErrorException",
            format!("Memcached::setOptions(): {}", e.0),
        )
    })?;

    use_servers(&client, &list);
    Ok(client)
}

/// Calls `Memcached::setOption()` and turns its warning into an `ErrorException`.
fn set_option(client: &Memcached, option: i64, value: &Value) -> Result<(), Throwable> {
    client.set_option(option, value).map_err(|e| {
        PhpException::thrown("ErrorException", format!("Memcached::setOption(): {}", e.0))
    })
}

/// Maps the named options to `Memcached::OPT_*` ids, as `createConnection()` does.
///
/// It also sets the default options through `set`.
fn option_ids(
    mut options: PhpArray,
    set: impl Fn(i64, Value) -> Result<(), Throwable>,
) -> Result<PhpArray, Throwable> {
    for name in ["persistent_id", "username", "password", "weight", "lazy"] {
        options.remove(&Key::from(name));
    }
    // array_change_key_case($options, CASE_UPPER)
    let mut upper = PhpArray::new();
    for (key, value) in options.iter() {
        match key {
            Key::Str(s) => upper.insert(s.to_string_lossy().to_uppercase().as_str(), value.clone()),
            Key::Int(i) => upper.insert(*i, value.clone()),
        }
    }
    let mut options = upper;

    set(memcached::OPT_BINARY_PROTOCOL, Value::Bool(true))?;
    set(memcached::OPT_NO_BLOCK, Value::Bool(true))?;
    set(memcached::OPT_TCP_NODELAY, Value::Bool(true))?;
    if !options.contains_key(&Key::from("LIBKETAMA_COMPATIBLE"))
        && !options.contains_key(&Key::Int(memcached::OPT_LIBKETAMA_COMPATIBLE))
    {
        set(memcached::OPT_LIBKETAMA_COMPATIBLE, Value::Bool(true))?;
    }
    let names: Vec<(String, Value)> = options
        .iter()
        .filter_map(|(key, value)| match key {
            Key::Str(s) => Some((s.to_string_lossy().into_owned(), value.clone())),
            Key::Int(_) => None,
        })
        .collect();
    for (name, mut value) in names {
        if name == "HASH" || name == "SERIALIZER" || name == "DISTRIBUTION" {
            let constant = format!("{name}_{}", text(&value).to_uppercase());
            value = Value::Int(memcached::constant(&constant).ok_or_else(|| {
                PhpException::thrown("Error", format!("Undefined constant Memcached::{constant}"))
            })?);
        } else if let Value::String(string) = &value {
            value = dsn_option(&name, string)?;
        }
        options.remove(&Key::from(name.as_str()));
        if let Some(option) = memcached::constant(&format!("OPT_{name}")) {
            options.insert(option, value);
        }
    }
    let mut serializer = PhpArray::new();
    serializer.insert(
        memcached::OPT_SERIALIZER,
        Value::Int(memcached::SERIALIZER_PHP),
    );
    options.union(&serializer);
    Ok(options)
}

/// The options that `createConnection()` reads as booleans.
const BOOLEAN_OPTIONS: [&str; 16] = [
    "AUTO_EJECT_HOSTS",
    "BINARY_PROTOCOL",
    "BUFFER_WRITES",
    "CACHE_LOOKUPS",
    "COMPRESSION",
    "HASH_WITH_PREFIX_KEY",
    "LIBKETAMA_COMPATIBLE",
    "NO_BLOCK",
    "NOREPLY",
    "RANDOMIZE_REPLICA_READ",
    "REMOVE_FAILED_SERVERS",
    "SORT_HOSTS",
    "TCP_KEEPALIVE",
    "TCP_NODELAY",
    "USE_UDP",
    "VERIFY_KEY",
];

/// The value of an option given as a string: the constant it names
/// (`COMPRESSION_TYPE`, `LIBKETAMA_HASH`), a boolean or an integer.
/// ext-memcached reads the other options as integers, which turns strings
/// like `"true"` into 0.
fn dsn_option(name: &str, string: &PhpString) -> Result<Value, Throwable> {
    let prefix = match name {
        "COMPRESSION_TYPE" => Some("COMPRESSION_"),
        "LIBKETAMA_HASH" => Some("HASH_"),
        _ => None,
    };
    let value = Value::String(string.clone());
    if let Some(prefix) = prefix
        && let Some(id) = memcached::constant(&format!(
            "{prefix}{}",
            string.to_string_lossy().to_uppercase()
        ))
    {
        return Ok(Value::Int(id));
    }
    if name == "PREFIX_KEY" || memcached::constant(&format!("OPT_{name}")).is_none() {
        return Ok(value);
    }
    let (filter, kind) = if BOOLEAN_OPTIONS.contains(&name) {
        (FILTER_VALIDATE_BOOLEAN, "a boolean")
    } else {
        (FILTER_VALIDATE_INT, "an integer")
    };
    match filter_var(&value, filter, &Value::Int(FILTER_NULL_ON_FAILURE)) {
        Ok(value) if !value.is_null() => Ok(value),
        _ => Err(Exception::invalid_argument(format!(
            "Invalid Memcached DSN: parameter \"{}\" must be {kind}.",
            name.to_lowercase()
        ))),
    }
}

/// Adds the servers, or replaces a persistent client's different server list.
fn use_servers(client: &Memcached, list: &[Vec<Value>]) {
    let servers: Vec<Server> = list
        .iter()
        .map(|server| Server {
            host: server
                .first()
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec()),
            port: server
                .get(1)
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int),
            weight: server
                .get(2)
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int),
        })
        .collect();
    if client.is_pristine() {
        client.add_servers(&servers);
    } else {
        let old: Vec<(Vec<u8>, i64)> = client
            .get_server_list()
            .into_iter()
            .map(|s| (s.host, s.port))
            .collect();
        let new: Vec<(Vec<u8>, i64)> = servers.iter().map(|s| (s.host.clone(), s.port)).collect();
        if old != new {
            client.reset_server_list();
            client.add_servers(&servers);
        }
    }
}

/// The expiration that memcached gets for a lifetime: it reads one longer
/// than 30 days as a Unix timestamp, which its text protocol parses as a
/// 32-bit signed integer.
fn expiration(lifetime: i64) -> i64 {
    if lifetime > 30 * 86400 {
        lifetime
            .saturating_add(php2rs_compatibility_tools::value::clock::time())
            .min(i64::from(i32::MAX))
    } else {
        lifetime
    }
}

#[cfg(test)]
mod tests {
    use super::expiration;

    /// `testLifetimeEndingAfter2038()` of `MemcachedAdapterTest.php`,
    /// whose stub of `\Memcached` records the expiration.
    #[test]
    #[expect(non_snake_case, reason = "the test name is PHPUnit's")]
    fn testLifetimeEndingAfter2038() {
        let _clock = php2rs_compatibility_tools::value::clock::mock(1_700_000_000);
        assert_eq!(2_147_483_647, expiration(100 * 365 * 86400));
        assert_eq!(1_702_592_001, expiration(30 * 86400 + 1));
        assert_eq!(30 * 86400, expiration(30 * 86400));
    }
}
