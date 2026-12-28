//! Port of Symfony\Component\Cache\Adapter\RedisTagAwareAdapter.php: a
//! [`RedisAdapter`](crate::redis_adapter::RedisAdapter) that keeps the ids
//! of the items of each tag in a Redis set. The items get a TTL
//! (`DEFAULT_CACHE_TTL` when they have none), so the server must not
//! evict keys without one: the pool refuses to save unless the
//! `maxmemory-policy` is `noeviction` or `volatile-*`. The sets keep the
//! ids of expired or evicted items until `prune()` removes them.
//!
//! Only `\Redis` and `\RedisArray` connections are ported. The failures
//! that upstream logs (`CacheItem::log()`) go to a silenced warning here:
//! the storage does not have the pool's logger.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/RedisTagAwareAdapter.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::abstract_tag_aware_adapter::{DeletedTags, TAGS_PREFIX, TagData, TagStorage};
use crate::cache_item::CacheItem;
use crate::exception::Exception;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface};
use crate::php_redis::{self, Command, Redis};
use crate::redis_trait::{self, RedisConnection, RedisStorage};
use crate::tag_aware_marshaller::TagAwareMarshaller;
use crate::value_wrapper::Packed;
use crate::{PruneableInterface, TagAwareAdapterInterface};

/// `RedisTagAwareAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter";

/// `RedisTagAwareAdapter::DEFAULT_CACHE_TTL`: the TTL of an item saved
/// without one (100 days).
pub const DEFAULT_CACHE_TTL: i64 = 8_640_000;

/// `doDeleteYieldTags()`'s script: deletes an item and gives the tags of
/// its compact format (see [`TagAwareMarshaller`]).
const DELETE_YIELD_TAGS_LUA: &str = include_str!("redis_tag_aware_adapter/delete_yield_tags.lua");

/// `doInvalidate()`'s first script: deletes the items of a tag, then
/// moves the ids left (on other nodes) to a temporary set.
const INVALIDATE_LUA: &str = include_str!("redis_tag_aware_adapter/invalidate.lua");

/// `doInvalidate()`'s second script: removes the ids the client deleted
/// from the temporary set, and gives the next ones.
const INVALIDATE_NEXT_LUA: &str = include_str!("redis_tag_aware_adapter/invalidate_next.lua");

/// `pruneTagSet()`'s script: the next ids of a tag. It gives 0 for a key
/// that is not a set, as an unrelated key can match the scanned pattern.
const PRUNE_TAG_SET_LUA: &str = include_str!("redis_tag_aware_adapter/prune_tag_set.lua");

/// `RedisTagAwareAdapter`: an `AbstractTagAwareAdapter` over Redis.
pub type RedisTagAwareAdapter = AbstractAdapter<RedisTagAware>;

/// The storage of a [`RedisTagAwareAdapter`].
#[derive(Debug)]
pub struct RedisTagAware {
    /// The connection and the [`TagAwareMarshaller`] (`RedisTrait`).
    redis: RedisStorage,
    /// `$this->namespace`.
    namespace: Vec<u8>,
    /// `$this->redisEvictionPolicy`, once known.
    eviction_policy: Mutex<Option<String>>,
}

impl AbstractAdapter<RedisTagAware> {
    /// `new RedisTagAwareAdapter($redis, $namespace, $defaultLifetime,
    /// $marshaller)`: the marshaller is wrapped in a
    /// [`TagAwareMarshaller`]. Our `\Redis` does not compress, so
    /// upstream's check of `Redis::OPT_COMPRESSION` always passes.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+_.A-Za-z0-9]`.
    pub fn create(
        redis: RedisConnection,
        namespace: &[u8],
        default_lifetime: i64,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let inner = marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default()));
        let marshaller: Arc<dyn MarshallerInterface> =
            Arc::new(TagAwareMarshaller::new(Some(inner)));
        let adapter = Self::new(
            RedisTagAware {
                redis: RedisStorage {
                    redis: redis.without_predis_exceptions(),
                    marshaller,
                },
                namespace: namespace.to_vec(),
                eviction_policy: Mutex::new(None),
            },
            namespace,
            default_lifetime,
        )?;
        RedisStorage::check_namespace(namespace)?;
        Ok(adapter)
    }
}

impl RedisTagAware {
    /// `$this->redis`.
    pub fn connection(&self) -> &RedisConnection {
        self.redis.connection()
    }

    /// The `\Redis` of each host (`getHosts()`; none for Predis, whose
    /// one host is the client itself).
    fn hosts(&self) -> Result<Vec<Arc<Redis>>, Throwable> {
        self.redis.hosts()
    }

    /// `getRedisEvictionPolicy()`: asked once, then kept.
    ///
    /// # Errors
    ///
    /// A `RedisException` of `info()`.
    pub fn redis_eviction_policy(&self) -> Result<String, Throwable> {
        let mut known = self
            .eviction_policy
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(policy) = known.as_ref() {
            return Ok(policy.clone());
        }
        let policy =
            if let RedisConnection::Predis(client) = self.connection() {
                // a replication answers INFO on its master only
                let hosts = redis_trait::predis_hosts(client)?;
                eviction_policy(hosts.iter().map(|host| {
                    move |section: Option<&str>| redis_trait::predis_info(host, section)
                }))?
            } else {
                let hosts = self.hosts()?;
                eviction_policy(
                    hosts.iter().map(|host| {
                        move |section: Option<&str>| host.info(section).map(Value::Array)
                    }),
                )?
            };
        *known = Some(policy.clone());
        Ok(policy)
    }

    /// `$redis->getOption(Redis::OPT_PREFIX)` (of the first host of a
    /// `\RedisArray`), or the `prefix` option of a `\Predis\Client`.
    fn prefix(&self) -> Result<Vec<u8>, Throwable> {
        Ok(match self.connection() {
            RedisConnection::Predis(client) => redis_trait::predis_prefix(client),
            RedisConnection::Cluster(cluster) => cluster.prefix(),
            _ => self.hosts()?.first().map_or_else(Vec::new, |h| h.prefix()),
        })
    }

    /// The pattern of the keys of the tag sets, after the prefix of the
    /// connection.
    fn tag_set_pattern(&self, prefix: &[u8]) -> Vec<u8> {
        let mut pattern = prefix.to_vec();
        if !self.namespace.is_empty() {
            pattern.extend_from_slice(&self.namespace);
            pattern.push(Self::NS_SEPARATOR);
        }
        pattern.push(b'*');
        pattern.extend_from_slice(TAGS_PREFIX);
        pattern.push(b'*');
        pattern
    }

    /// `prune()`.
    ///
    /// # Errors
    ///
    /// What the connection throws.
    fn prune_tag_sets(&self) -> Result<bool, Throwable> {
        let mut ok = true;
        let mut prune = |keys: Vec<Vec<u8>>, prefix_len: usize| -> Result<(), Throwable> {
            for key in keys {
                let key = key.get(prefix_len..).unwrap_or_default();
                ok = self.prune_tag_set(key)? && ok;
            }
            Ok(())
        };

        if let RedisConnection::Predis(client) = self.connection() {
            let prefix = redis_trait::predis_prefix(client);
            let pattern = self.tag_set_pattern(&prefix);
            for host in redis_trait::predis_hosts(client)? {
                let mut cursor = Value::Int(0);
                loop {
                    let reply = redis_trait::predis_call(
                        &host,
                        "SCAN",
                        vec![
                            cursor,
                            Value::from("MATCH"),
                            Value::String(pattern.clone().into()),
                            Value::from("COUNT"),
                            Value::Int(1000),
                        ],
                    )?;
                    let Some((next, keys)) = scan_result(&reply) else {
                        break;
                    };
                    prune(keys, prefix.len())?;
                    if next == b"0" {
                        break;
                    }
                    cursor = Value::String(next.into());
                }
            }
            return Ok(ok);
        }

        for host in self.hosts()? {
            let scan = php2rs_compatibility_tools::value::ops::to_int(
                &host.get_option(php_redis::OPT_SCAN),
            );
            let prefix = host.prefix();
            let pattern = self.tag_set_pattern(if scan & php_redis::SCAN_PREFIX == 0 {
                &prefix
            } else {
                b""
            });
            let mut cursor = 0;
            loop {
                prune(host.scan(&mut cursor, &pattern, 1000)?, prefix.len())?;
                if cursor == 0 {
                    break;
                }
            }
        }
        Ok(ok)
    }

    /// The ids whose key exists (or does not).
    fn existing(&self, ids: &[Vec<u8>], exists: bool) -> Result<Vec<Vec<u8>>, Throwable> {
        let commands = ids
            .iter()
            .map(|id| {
                let command = Command {
                    name: "EXISTS",
                    args: vec![id.clone()],
                    keys: vec![0],
                };
                (id.clone(), command)
            })
            .collect();
        Ok(self
            .redis
            .pipeline(commands)?
            .into_iter()
            .filter(|(_, reply)| {
                // an error reply is an object, which is true
                reply.as_ref().map_or(true, Value::is_truthy) == exists
            })
            .map(|(id, _)| id)
            .collect())
    }

    /// `pruneTagSet($setId)`: removes the ids of the items that do not exist
    /// any more from a tag.
    fn prune_tag_set(&self, set_id: &[u8]) -> Result<bool, Throwable> {
        let mut cursor = b"0".to_vec();
        loop {
            let results = self.redis.pipeline(vec![(
                set_id.to_vec(),
                Command::eval(PRUNE_TAG_SET_LUA, vec![set_id.to_vec(), cursor], 1),
            )])?;
            let ids = match results.into_iter().next() {
                Some((_, Err(message))) => {
                    log(
                        &format!("Failed to prune tag set \"{{key}}\": {message}"),
                        set_id,
                    );
                    return Ok(false);
                }
                Some((_, Ok(reply))) => scan_result(&reply),
                None => None,
            };
            let Some((next, ids)) = ids else {
                return Ok(true);
            };
            cursor = next;

            let dead = self.existing(&ids, false)?;
            if !dead.is_empty() {
                let run = |name, ids| {
                    self.redis
                        .pipeline(vec![(set_id.to_vec(), set_command(name, set_id, ids))])
                };
                run("SREM", dead.clone())?;

                // Items saved while pruning might have been removed from
                // the set right after their reference was added to it;
                // checking them again and restoring their reference makes
                // no save be lost
                let revived = self.existing(&dead, true)?;
                if !revived.is_empty() {
                    run("SADD", revived)?;
                }
            }

            if cursor == b"0" {
                return Ok(true);
            }
        }
    }
}

/// `getRedisEvictionPolicy()` over the `info($section)` of each host
/// (`false` or an array, as phpredis or Predis give it): the reported
/// `maxmemory_policy`, `volatile-lru` for `ElastiCache` Serverless (which
/// does not report it), else `''`.
///
/// # Errors
///
/// What `info()` throws.
pub fn eviction_policy<I, F>(hosts: I) -> Result<String, Throwable>
where
    I: IntoIterator<Item = F>,
    F: FnMut(Option<&str>) -> Result<Value, Throwable>,
{
    for mut info in hosts {
        let memory = match info(Some("Memory"))? {
            Value::Array(memory) => match memory.get(&Key::from("Memory")) {
                Some(Value::Array(section)) => section.clone(),
                Some(v) if !matches!(v, Value::Null) => PhpArray::new(),
                _ => memory,
            },
            _ => PhpArray::new(),
        };
        if let Some(policy) = isset(&memory, "maxmemory_policy") {
            return Ok(string_of(policy));
        }

        // ElastiCache Serverless doesn't report its maxmemory-policy,
        // which is always volatile-lru
        let Value::Array(all) = info(None)? else {
            continue;
        };
        let server = isset(&all, "Server").map_or(Value::Array(all.clone()), Value::clone);
        let replication =
            isset(&all, "Replication").map_or(Value::Array(all.clone()), Value::clone);
        let get = |array: &Value, key: &str| match array {
            Value::Array(array) => isset(array, key).cloned(),
            _ => None,
        };
        let is_str = |v: Option<Value>, s: &str| matches!(v, Some(Value::String(v)) if v.as_bytes() == s.as_bytes());
        if is_str(get(&server, "redis_mode"), "cluster")
            && get(&server, "run_id").map_or_else(String::new, |v| string_of(&v)) == "0"
            && (is_str(get(&server, "os"), "Amazon ElastiCache")
                || serverless_replica(
                    &get(&replication, "slave0").map_or_else(String::new, |v| string_of(&v)),
                ))
        {
            return Ok("volatile-lru".to_owned());
        }
    }
    Ok(String::new())
}

/// `$array[$key]` when it is set (not `null`).
fn isset<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array
        .get(&Key::from(key))
        .filter(|v| !matches!(v, Value::Null))
}

/// `(string) $value`.
fn string_of(value: &Value) -> String {
    value
        .to_php_string()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `preg_match('~^ip=[a-z0-9.-]+\.serverless\.[a-z0-9-]+\.cache\.amazonaws\.com(?:\.cn)?(?:,|$)~iD',
/// $slave0)`.
fn serverless_replica(slave0: &str) -> bool {
    const SERVERLESS: &str = ".serverless.";
    const DOMAIN: &str = ".cache.amazonaws.com";
    let text = slave0.to_ascii_lowercase();
    let Some(host) = text.strip_prefix("ip=") else {
        return false;
    };
    let ends = |rest: &str| rest.is_empty() || rest.starts_with(',');
    host.match_indices(SERVERLESS).any(|(at, _)| {
        let name_ok = at > 0
            && host[..at]
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
        let after = &host[at + SERVERLESS.len()..];
        let region = after
            .bytes()
            .take_while(|&c| c.is_ascii_alphanumeric() || c == b'-')
            .count();
        let Some(rest) = after[region..].strip_prefix(DOMAIN) else {
            return false;
        };
        name_ok && region > 0 && (ends(rest) || rest.strip_prefix(".cn").is_some_and(ends))
    })
}

/// `$ids` without the ids in `$failed` (`array_diff()`).
fn without(ids: &[Vec<u8>], failed: &[Vec<u8>]) -> Vec<Vec<u8>> {
    ids.iter()
        .filter(|id| !failed.contains(id))
        .cloned()
        .collect()
}

/// `sAdd($key, ...$members)` / `sRem(...)`: only the set is a key.
fn set_command(name: &'static str, key: &[u8], members: Vec<Vec<u8>>) -> Command {
    let mut args = vec![key.to_vec()];
    args.extend(members);
    Command {
        name,
        args,
        keys: vec![0],
    }
}

/// The `[$cursor, $ids]` an `SSCAN` gives.
fn scan_result(value: &Value) -> Option<(Vec<u8>, Vec<Vec<u8>>)> {
    let Value::Array(result) = value else {
        return None;
    };
    let mut parts = result.iter().map(|(_, v)| v);
    let cursor = parts.next()?.to_php_string()?.as_bytes().to_vec();
    let ids = match parts.next()? {
        Value::Array(ids) => ids
            .iter()
            .filter_map(|(_, id)| id.to_php_string().map(|s| s.as_bytes().to_vec()))
            .collect(),
        _ => Vec::new(),
    };
    Some((cursor, ids))
}

/// `CacheItem::log($this->logger, $message, ['key' => ..., 'exception'
/// => ...])` without a logger; the key is the whole id here.
fn log(message: &str, key: &[u8]) {
    let _ = CacheItem::log(
        None,
        message,
        vec![("key", Value::String(PhpString::from(key.to_vec())))],
    );
}

impl Backend for RedisTagAware {
    const CLASS: &'static str = CLASS;

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.redis.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.redis.do_have(id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        self.redis.do_clear(namespace)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.redis.do_delete(ids)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        Ok(self
            .do_save_tagged(&values, lifetime, &TagData::new(), &TagData::new())?
            .is_empty())
    }

    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        Some(self)
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn close_on_shutdown(&self) {
        self.redis.redis.close_on_shutdown();
    }

    fn duplicate(&self) -> Self {
        Self {
            redis: RedisStorage {
                redis: self.redis.redis.clone(),
                marshaller: Arc::clone(&self.redis.marshaller),
            },
            namespace: self.namespace.clone(),
            eviction_policy: Mutex::new(
                self.eviction_policy
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            ),
        }
    }
}

impl TagStorage for RedisTagAware {
    /// `doSave()`: `setEx()` for each value, `sAdd()` and `sRem()` for the
    /// tags, in one pipeline.
    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let eviction = self.redis_eviction_policy()?;
        if eviction != "noeviction" && !eviction.starts_with("volatile-") {
            return Err(Exception::logic(format!(
                "Redis maxmemory-policy setting \"{eviction}\" is *not* supported by RedisTagAwareAdapter, use \"noeviction\" or \"volatile-*\" eviction policies."
            )));
        }

        // serialize values
        let (serialized, mut failed) = self.redis.marshaller.marshall(values)?;
        if serialized.is_empty() {
            return Ok(failed);
        }

        // Store cache items, force a ttl if none is set, as there is no
        // MSETEX we need to set each one
        let ttl = if lifetime <= 0 {
            DEFAULT_CACHE_TTL
        } else {
            lifetime
        };
        let mut commands: Vec<(Vec<u8>, Command)> = serialized
            .iter()
            .map(|(id, value)| {
                let data = marshaller::php_bytes(value.as_bytes());
                (id.clone(), Command::set_ex(id, ttl, &data))
            })
            .collect();

        // Add and Remove Tags
        for (name, tag_data) in [("SADD", add_tag_data), ("SREM", remove_tag_data)] {
            for (tag_id, ids) in tag_data {
                let ids = without(ids, &failed);
                if !ids.is_empty() {
                    commands.push((tag_id.clone(), set_command(name, tag_id, ids)));
                }
            }
        }

        for (id, result) in self.redis.pipeline(commands)? {
            // Skip results of SADD/SREM operations, they'll be 1 or 0
            // depending on if set value already existed or not
            if matches!(result, Ok(Value::Int(_))) {
                continue;
            }
            // setEx results
            if result != Ok(Value::Bool(true)) {
                failed.push(id);
            }
        }
        Ok(failed)
    }

    /// `doDeleteYieldTags()`: a script per item deletes it and gives the
    /// tags of its compact format.
    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable> {
        if ids.is_empty() {
            return Ok(());
        }
        let commands = ids
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Command::eval(DELETE_YIELD_TAGS_LUA, vec![id.clone()], 1),
                )
            })
            .collect();
        let mut failed = false;
        for (id, result) in self.redis.pipeline(commands)? {
            let result = match result {
                Ok(Value::Bool(false)) | Err(_) => {
                    failed = true;
                    continue;
                }
                Ok(result) => result,
            };
            let list = match result {
                Value::String(data) if !data.is_empty() => {
                    match self.redis.marshaller.unmarshall(data.as_bytes()) {
                        Ok(Value::Array(list)) => list.iter().map(|(_, t)| t.clone()).collect(),
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            };
            tags.push((id, list));
        }
        if failed {
            // Make deleteItems() retry deleting the items one by one
            return Err(Exception::cache("Failed to delete some keys."));
        }
        Ok(())
    }

    /// `doDeleteTagRelations()`: `sRem()` the ids from each tag.
    fn do_delete_tag_relations(&self, tag_data: &TagData) -> Result<bool, Throwable> {
        let commands: Vec<_> = tag_data
            .iter()
            .map(|(tag_id, ids)| (tag_id.clone(), set_command("SREM", tag_id, ids.clone())))
            .collect();
        if !commands.is_empty() {
            self.redis.pipeline(commands)?;
        }
        Ok(true)
    }

    /// `doInvalidate()`: a script per tag deletes its items; the ids it
    /// gives back (on other nodes) are deleted by the client.
    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        if tag_ids.is_empty() {
            return Ok(true);
        }
        let prefix = self.prefix()?;
        // declared so that servers enforcing KEYS (e.g. Dragonfly) accept
        // the script; same hash slot as the id
        let tmp_id = |id: &[u8]| [b"{", prefix.as_slice(), id, b"}", id].concat();
        let commands = tag_ids
            .iter()
            .map(|id| {
                (
                    id.clone(),
                    Command::eval(
                        INVALIDATE_LUA,
                        vec![id.clone(), tmp_id(id), prefix.clone(), b"1".to_vec()],
                        2,
                    ),
                )
            })
            .collect();

        let mut success = true;
        for (id, values) in self.redis.pipeline(commands)? {
            let values = match values {
                Ok(values) => values,
                Err(message) => {
                    log(
                        &format!("Failed to invalidate key \"{{key}}\": {message}"),
                        &id,
                    );
                    success = false;
                    continue;
                }
            };
            let Some((mut cursor, mut ids)) = scan_result(&values) else {
                continue;
            };
            while !ids.is_empty() || cursor != b"0" {
                self.redis.do_delete(&ids)?;

                let mut args = vec![id.clone(), tmp_id(&id)];
                args.append(&mut ids);
                args.push(cursor);
                let next = self.redis.pipeline(vec![(
                    id.clone(),
                    Command::eval(INVALIDATE_NEXT_LUA, args, 2),
                )])?;
                let Some((next_cursor, next_ids)) = next
                    .into_iter()
                    .next()
                    .and_then(|(_, r)| r.ok())
                    .as_ref()
                    .and_then(scan_result)
                else {
                    break;
                };
                cursor = next_cursor;
                ids = next_ids;
            }
        }
        Ok(success)
    }
}

impl PruneableInterface for RedisTagAware {
    /// `prune()`: removes the references to expired or evicted items from
    /// all the tag sets of the pool; Redis deletes the sets that are empty.
    /// `false` when the connection throws, which upstream lets through.
    fn prune(&self) -> bool {
        self.prune_tag_sets().unwrap_or(false)
    }
}

impl TagAwareAdapterInterface for RedisTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

impl symfony_cache_contracts::TagAwareCacheInterface for RedisTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

#[cfg(test)]
mod tests {
    use super::serverless_replica;

    #[test]
    fn serverless_replica_matches_the_upstream_pattern() {
        for (slave0, matched) in [
            ("ip=xxx.serverless.euw1.cache.amazonaws.com,port=6380", true),
            ("ip=xxx.serverless.euw1.cache.amazonaws.com", true),
            ("IP=X.Serverless.EUW1.cache.amazonaws.com.cn,port=1", true),
            (
                "ip=xxx.serverless.euw1.cache.amazonaws.com.example.org,port=6380",
                false,
            ),
            ("ip=xxx.cache.amazonaws.com,port=6380", false),
            ("ip=.serverless.euw1.cache.amazonaws.com", false),
            ("", false),
        ] {
            assert_eq!(matched, serverless_replica(slave0), "{slave0}");
        }
    }
}
