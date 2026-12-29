//! Port of PHP's ext-redis `\RedisCluster` (phpredis 6.3) and of Symfony's
//! lazy `RedisClusterProxy` (feature `redis`), as `RedisTrait` uses them.
//!
//! The cluster is read from a seed with `CLUSTER SLOTS`; each master is
//! a [`Redis`] (the `php_redis` port), and a key goes to the master of its
//! hash slot (CRC16 of the key, or of its `{...}` part, modulo 16384), as
//! phpredis routes it. Commands with several keys (`MGET`, `DEL`,
//! `UNLINK`) are split by master and their replies put back together.
//! The options (`OPT_PREFIX`, `OPT_SCAN`) are the cluster's and every
//! master has them. A redirection (`MOVED`, `ASK`) after the cluster
//! changes is not followed: the slots are read once.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/RedisClusterProxy.php Traits/RedisClusterNodeProxy.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::Throwable;

use crate::marshaller::PhpException;
use crate::php_redis::{Auth, Command, ConnectParams, OPT_PREFIX, OPT_SCAN, Redis, TlsOptions};

/// `\RedisCluster::class`.
pub const REDIS_CLUSTER_CLASS: &str = "RedisCluster";
/// `RedisClusterProxy::class`.
pub const REDIS_CLUSTER_PROXY_CLASS: &str = "Symfony\\Component\\Cache\\Traits\\RedisClusterProxy";

/// The number of hash slots of a Redis cluster.
const SLOTS: u16 = 16384;

/// A `RedisClusterException` with a message.
pub fn redis_cluster_exception(message: impl Into<String>) -> Throwable {
    PhpException::thrown("RedisClusterException", message)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// CRC16 (XMODEM) of a key, as Redis Cluster hashes it.
fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &byte in data {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 == 0 {
                crc << 1
            } else {
                (crc << 1) ^ 0x1021
            };
        }
    }
    crc
}

/// The master of a slot and the positions of the keys in it.
type SlotGroup = (Arc<Redis>, Vec<usize>);

/// The hash slot of a key: of its `{...}` part when that part is not
/// empty.
pub fn key_slot(key: &[u8]) -> u16 {
    let hashed = key
        .iter()
        .position(|&c| c == b'{')
        .and_then(|open| {
            let rest = &key[open + 1..];
            rest.iter()
                .position(|&c| c == b'}')
                .filter(|&len| len > 0)
                .map(|len| &rest[..len])
        })
        .unwrap_or(key);
    crc16(hashed) % SLOTS
}

/// The masters of a cluster and the slots each one serves.
#[derive(Debug)]
struct Nodes {
    /// `[host, port]` and the connection of each master, in the order of
    /// `CLUSTER SLOTS`.
    masters: Vec<(String, u16, Arc<Redis>)>,
    /// The master of each slot.
    slots: Vec<usize>,
}

/// The options of a cluster, given to each master.
#[derive(Debug, Default, Clone)]
struct Options {
    prefix: Option<Value>,
    scan: Option<Value>,
}

/// Builds the connected `\RedisCluster` of a [`RedisCluster::lazy`]
/// proxy.
pub type ClusterInitializer = Box<dyn Fn() -> Result<RedisCluster, Throwable> + Send + Sync>;

/// PHP's `\RedisCluster`, or Symfony's lazy `RedisClusterProxy` of it.
pub struct RedisCluster {
    nodes: Mutex<Option<Arc<Nodes>>>,
    initializer: Mutex<Option<ClusterInitializer>>,
    options: Mutex<Options>,
    last_error: Mutex<Option<String>>,
    proxy: bool,
}

impl std::fmt::Debug for RedisCluster {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(self.class()).finish_non_exhaustive()
    }
}

/// A seed of `new \RedisCluster(null, $seeds, ...)`: `host:port` or
/// `tls://host:port`.
fn seed_params(
    seed: &str,
    timeout: f64,
    read_timeout: f64,
    auth: Option<Auth>,
    tls: TlsOptions,
) -> ConnectParams {
    let (host, port) = match seed.rfind(':') {
        Some(at) => (seed[..at].to_owned(), seed[at + 1..].parse().unwrap_or(0)),
        None => (seed.to_owned(), 6379),
    };
    ConnectParams {
        host,
        port,
        timeout,
        read_timeout,
        auth,
        tls,
    }
}

/// The host that a node of the cluster is connected to: over TLS when the
/// seeds are, which phpredis does when it is given a stream context.
fn node_host(host: &str, tls: bool) -> String {
    if tls {
        format!("tls://{host}")
    } else {
        host.to_owned()
    }
}

/// The masters of a `CLUSTER SLOTS` reply, and the master of each slot.
fn nodes_of(
    reply: &Value,
    tls: Option<&TlsOptions>,
    timeout: f64,
    read_timeout: f64,
    auth: Option<&Auth>,
) -> Option<Nodes> {
    let Value::Array(ranges) = reply else {
        return None;
    };
    let mut masters: Vec<(String, u16, Arc<Redis>)> = Vec::new();
    let mut slots = vec![usize::MAX; usize::from(SLOTS)];
    for (_, range) in ranges.iter() {
        let Value::Array(range) = range else {
            return None;
        };
        let mut parts = range.values();
        let start = usize::try_from(php2rs_compatibility_tools::value::ops::to_int(
            parts.next()?,
        ))
        .ok()?;
        let end = usize::try_from(php2rs_compatibility_tools::value::ops::to_int(
            parts.next()?,
        ))
        .ok()?;
        let Value::Array(master) = parts.next()? else {
            return None;
        };
        let mut fields = master.values();
        let host = fields
            .next()?
            .to_php_string()?
            .to_string_lossy()
            .into_owned();
        let port = u16::try_from(php2rs_compatibility_tools::value::ops::to_int(
            fields.next()?,
        ))
        .ok()?;
        let index = if let Some(i) = masters
            .iter()
            .position(|(h, p, _)| *h == host && *p == port)
        {
            i
        } else {
            let params = ConnectParams {
                host: node_host(&host, tls.is_some()),
                port,
                timeout,
                read_timeout,
                auth: auth.cloned(),
                tls: tls.cloned().unwrap_or_default(),
            };
            let redis = Redis::lazy_connect(Box::new(move || {
                let redis = Redis::new();
                redis.connect(params.clone())?;
                Ok(redis)
            }));
            masters.push((host, port, Arc::new(redis)));
            masters.len() - 1
        };
        for slot in slots.iter_mut().take(end + 1).skip(start) {
            *slot = index;
        }
    }
    if masters.is_empty() || slots.contains(&usize::MAX) {
        return None;
    }
    Some(Nodes { masters, slots })
}

impl RedisCluster {
    /// `new \RedisCluster(null, $seeds, $timeout, $readTimeout,
    /// $persistent, $auth)`: the slots are read from the first seed that
    /// answers `CLUSTER SLOTS`.
    ///
    /// # Errors
    ///
    /// phpredis' `RedisClusterException("Couldn't map cluster keyspace
    /// using any provided seed")` when no seed answers.
    pub fn connect(
        seeds: &[String],
        timeout: f64,
        read_timeout: f64,
        auth: Option<&Auth>,
    ) -> Result<Self, Throwable> {
        Self::connect_with(seeds, timeout, read_timeout, auth, &TlsOptions::default())
    }

    /// [`connect()`](Self::connect) with the `$context` of the `tls://`
    /// seeds.
    ///
    /// # Errors
    ///
    /// As for [`connect()`](Self::connect).
    pub fn connect_with(
        seeds: &[String],
        timeout: f64,
        read_timeout: f64,
        auth: Option<&Auth>,
        tls: &TlsOptions,
    ) -> Result<Self, Throwable> {
        for seed in seeds {
            let node_tls = seed.starts_with("tls://").then_some(tls);
            let redis = Redis::new();
            if redis
                .connect(seed_params(
                    seed,
                    timeout,
                    read_timeout,
                    auth.cloned(),
                    tls.clone(),
                ))
                .is_err()
            {
                continue;
            }
            let Ok(reply) = redis.command(&Command::raw("CLUSTER", [b"SLOTS".to_vec()])) else {
                continue;
            };
            if let Some(nodes) = nodes_of(&reply, node_tls, timeout, read_timeout, auth) {
                return Ok(Self {
                    nodes: Mutex::new(Some(Arc::new(nodes))),
                    initializer: Mutex::new(None),
                    options: Mutex::new(Options::default()),
                    last_error: Mutex::new(None),
                    proxy: false,
                });
            }
        }
        Err(redis_cluster_exception(
            "Couldn't map cluster keyspace using any provided seed",
        ))
    }

    /// `RedisClusterProxy::createLazyProxy($initializer)`: a
    /// `\RedisCluster` that runs the initializer on first use.
    pub fn lazy(initializer: ClusterInitializer) -> Self {
        Self {
            nodes: Mutex::new(None),
            initializer: Mutex::new(Some(initializer)),
            options: Mutex::new(Options::default()),
            last_error: Mutex::new(None),
            proxy: true,
        }
    }

    /// `get_class()`: `RedisCluster`, or `RedisClusterProxy` for a lazy
    /// one.
    pub const fn class(&self) -> &'static str {
        if self.proxy {
            REDIS_CLUSTER_PROXY_CLASS
        } else {
            REDIS_CLUSTER_CLASS
        }
    }

    /// `resetLazyObject()` of a `RedisClusterProxy`: drops the connections,
    /// so that the proxy connects again when used next. A `\RedisCluster`
    /// that is not such a proxy stays connected.
    pub fn reset_lazy_object(&self) {
        if self.proxy && lock(&self.nodes).take().is_some() {
            *lock(&self.options) = Options::default();
            *lock(&self.last_error) = None;
        }
    }

    /// The masters, the initializer of a lazy proxy run once.
    fn nodes(&self) -> Result<Arc<Nodes>, Throwable> {
        let mut nodes = lock(&self.nodes);
        if let Some(nodes) = nodes.as_ref() {
            return Ok(Arc::clone(nodes));
        }
        let initializer = lock(&self.initializer);
        let Some(init) = initializer.as_ref() else {
            return Err(redis_cluster_exception(
                "Couldn't map cluster keyspace using any provided seed",
            ));
        };
        let cluster = init()?;
        let connected = cluster.nodes()?;
        let options = lock(&self.options).clone();
        apply_options(&connected, &options);
        *nodes = Some(Arc::clone(&connected));
        Ok(connected)
    }

    /// `_masters()`: `[host, port]` of each master.
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn masters(&self) -> Result<Vec<(String, u16)>, Throwable> {
        Ok(self
            .nodes()?
            .masters
            .iter()
            .map(|(h, p, _)| (h.clone(), *p))
            .collect())
    }

    /// The connection of each master: the hosts `RedisClusterNodeProxy`
    /// runs commands on (`flushDb($node)`, `info($node)`,
    /// `scan($it, $node, ...)`).
    ///
    /// # Errors
    ///
    /// What connecting a lazy proxy throws.
    pub fn master_connections(&self) -> Result<Vec<Arc<Redis>>, Throwable> {
        Ok(self
            .nodes()?
            .masters
            .iter()
            .map(|(_, _, r)| Arc::clone(r))
            .collect())
    }

    /// `getOption($option)`.
    pub fn get_option(&self, option: i64) -> Value {
        let options = lock(&self.options);
        let value = match option {
            OPT_PREFIX => options.prefix.clone(),
            OPT_SCAN => options.scan.clone(),
            _ => None,
        };
        value.unwrap_or(match option {
            OPT_SCAN => Value::Int(0),
            _ => Value::Null,
        })
    }

    /// `setOption($option, $value)`: on the cluster and each master.
    pub fn set_option(&self, option: i64, value: &Value) -> bool {
        {
            let mut options = lock(&self.options);
            match option {
                OPT_PREFIX => options.prefix = Some(value.clone()),
                OPT_SCAN => options.scan = Some(value.clone()),
                _ => {}
            }
        }
        if let Some(nodes) = lock(&self.nodes).as_ref() {
            for (_, _, redis) in &nodes.masters {
                redis.set_option(option, value);
            }
        }
        true
    }

    /// The prefix of the keys (`OPT_PREFIX`).
    pub fn prefix(&self) -> Vec<u8> {
        lock(&self.options)
            .prefix
            .as_ref()
            .and_then(Value::to_php_string)
            .map_or_else(Vec::new, |p| p.as_bytes().to_vec())
    }

    /// `getLastError()`.
    pub fn get_last_error(&self) -> Option<String> {
        lock(&self.last_error).clone()
    }

    /// `clearLastError()`.
    pub fn clear_last_error(&self) {
        *lock(&self.last_error) = None;
    }

    /// The master of a key (before the prefix).
    fn master_for(&self, nodes: &Nodes, key: &[u8]) -> Arc<Redis> {
        let mut full = self.prefix();
        full.extend_from_slice(key);
        let index = nodes.slots[usize::from(key_slot(&full))];
        Arc::clone(&nodes.masters[index].2)
    }

    /// Runs a command on a master, and keeps its error text.
    fn run_on(&self, redis: &Redis, command: &Command) -> Result<Value, Throwable> {
        redis.clear_last_error();
        let result = redis.command(command)?;
        if let Some(error) = redis.get_last_error() {
            *lock(&self.last_error) = Some(error);
        }
        Ok(result)
    }

    /// One command, on the master of its first key (or the first master
    /// for a command without keys).
    ///
    /// # Errors
    ///
    /// A `RedisException` for a transport error, or what connecting a
    /// lazy proxy throws.
    pub fn command(&self, command: &Command) -> Result<Value, Throwable> {
        let nodes = self.nodes()?;
        let redis = match command.keys.first().and_then(|&i| command.args.get(i)) {
            Some(key) => self.master_for(&nodes, key),
            None => Arc::clone(&nodes.masters[0].2),
        };
        self.run_on(&redis, command)
    }

    /// The commands one after the other: phpredis' `\RedisCluster` has
    /// no pipeline, and upstream runs each command on its own.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn pipeline(&self, commands: &[Command]) -> Result<Vec<Value>, Throwable> {
        commands.iter().map(|c| self.command(c)).collect()
    }

    /// The keys grouped by slot (as phpredis does: a multi-key command
    /// must not cross slots), with the master of each slot and the key
    /// positions.
    fn by_slot(&self, keys: &[Vec<u8>]) -> Result<Vec<SlotGroup>, Throwable> {
        let nodes = self.nodes()?;
        let prefix = self.prefix();
        let mut groups: Vec<(u16, SlotGroup)> = Vec::new();
        for (i, key) in keys.iter().enumerate() {
            let mut full = prefix.clone();
            full.extend_from_slice(key);
            let slot = key_slot(&full);
            if let Some((_, (_, list))) = groups.iter_mut().find(|(s, _)| *s == slot) {
                list.push(i);
            } else {
                let master = &nodes.masters[nodes.slots[usize::from(slot)]].2;
                groups.push((slot, (Arc::clone(master), vec![i])));
            }
        }
        Ok(groups.into_iter().map(|(_, group)| group).collect())
    }

    /// `mget($keys)`: the values, `false` for a missing key.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn mget(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        let mut values = vec![Value::Bool(false); keys.len()];
        for (redis, positions) in self.by_slot(keys)? {
            let group: Vec<Vec<u8>> = positions.iter().map(|&i| keys[i].clone()).collect();
            let reply = self.run_on(&redis, &Command::keys("MGET", group))?;
            let Value::Array(reply) = reply else {
                return Ok(Value::Bool(false));
            };
            for (&i, value) in positions.iter().zip(reply.values()) {
                values[i] = value.clone();
            }
        }
        Ok(Value::Array(PhpArray::list(values)))
    }

    /// A command over keys in several slots: the sum of the replies.
    fn sum_by_slot(&self, name: &'static str, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        let mut total = 0;
        for (redis, positions) in self.by_slot(keys)? {
            let group: Vec<Vec<u8>> = positions.iter().map(|&i| keys[i].clone()).collect();
            match self.run_on(&redis, &Command::keys(name, group))? {
                Value::Bool(false) => return Ok(Value::Bool(false)),
                reply => total += php2rs_compatibility_tools::value::ops::to_int(&reply),
            }
        }
        Ok(Value::Int(total))
    }

    /// `get($key)`.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn get(&self, key: &[u8]) -> Result<Value, Throwable> {
        self.command(&Command::keys("GET", [key.to_vec()]))
    }

    /// `exists($key)`.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn exists(&self, key: &[u8]) -> Result<Value, Throwable> {
        self.command(&Command::keys("EXISTS", [key.to_vec()]))
    }

    /// `unlink($keys)`.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn unlink(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        self.sum_by_slot("UNLINK", keys)
    }

    /// `del($keys)`.
    ///
    /// # Errors
    ///
    /// As [`Self::command`].
    pub fn del(&self, keys: &[Vec<u8>]) -> Result<Value, Throwable> {
        self.sum_by_slot("DEL", keys)
    }
}

/// Gives a cluster's options to its masters.
fn apply_options(nodes: &Nodes, options: &Options) {
    for (_, _, redis) in &nodes.masters {
        if let Some(prefix) = &options.prefix {
            redis.set_option(OPT_PREFIX, prefix);
        }
        if let Some(scan) = &options.scan {
            redis.set_option(OPT_SCAN, scan);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{key_slot, node_host};

    /// `testCreateTlsClusterConnection()` of `RedisAdapterTest.php`: the
    /// nodes that the cluster names are connected to as the seeds are.
    #[test]
    #[expect(non_snake_case, reason = "the test name is PHPUnit's")]
    fn testCreateTlsClusterConnection() {
        assert_eq!("tls://h2", node_host("h2", true));
        assert_eq!("h2", node_host("h2", false));
    }

    #[test]
    fn slots_are_redis_cluster_slots() {
        // the examples of the Redis Cluster specification
        assert_eq!(12182, key_slot(b"foo"));
        assert_eq!(key_slot(b"user1000"), key_slot(b"{user1000}.following"));
        assert_eq!(key_slot(b"{}user"), crc16_of(b"{}user"));
        assert_eq!(key_slot(b"bar"), key_slot(b"foo{bar}{zap}"));
    }

    fn crc16_of(data: &[u8]) -> u16 {
        super::crc16(data) % super::SLOTS
    }
}
