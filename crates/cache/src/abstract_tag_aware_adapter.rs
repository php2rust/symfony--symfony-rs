//! Port of Symfony\Component\Cache\Adapter\AbstractTagAwareAdapter.php:
//! an [`AbstractAdapter`] whose storage keeps the tags of each item beside
//! its value (`['value' => ..., 'tags' => [...], 'meta' => pack('VN',
//! $expiry, $ctime)]`) and the items of each tag, so invalidating a tag
//! deletes its items.
//!
//! The storage is a [`Backend`] whose `tag_storage()` is a [`TagStorage`]
//! (the abstract `doSave()` with tag data, `doDeleteYieldTags()`,
//! `doDeleteTagRelations()` and `doInvalidate()`); the methods of
//! `AbstractAdapterTrait` are [`AbstractAdapter`]'s, which ask for the
//! tag storage where upstream's class overrides them (`$createCacheItem`,
//! `commit()`, `deleteItems()`) and add `invalidate_tags()`. The tags of
//! an item are under the root namespace, so the sub-namespaces of a pool
//! share them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/AbstractTagAwareAdapter.php

use indexmap::IndexMap;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_cache::Throwable;
use symfony_cache_contracts::{METADATA_CTIME, METADATA_EXPIRY, METADATA_TAGS};

use crate::abstract_adapter::{AbstractAdapter, Backend, State, bytes};
use crate::cache_item::{CacheItem, microtime};
use crate::value_wrapper::{METADATA_EXPIRY_OFFSET, Packed};

/// `AbstractTagAwareAdapter::TAGS_PREFIX`.
pub const TAGS_PREFIX: &[u8] = b"\x01tags\x01";

/// The tags of each deleted item (`doDeleteYieldTags()`).
pub type DeletedTags = Vec<(Vec<u8>, Vec<Value>)>;

/// Ids by tag id (`$addTagData`, `$removeTagData`, `$tagData`).
pub type TagData = IndexMap<Vec<u8>, Vec<Vec<u8>>>;

/// The abstract methods an `AbstractTagAwareAdapter` adds.
pub trait TagStorage: Send + Sync {
    /// `static::TAGS_PREFIX`: what turns an item key into the key of its
    /// tag entry. A storage with a place of its own for the tags has an
    /// empty one.
    fn tags_prefix(&self) -> &'static [u8] {
        TAGS_PREFIX
    }

    /// `doSave($values, $lifetime, $addTagData, $removeTagData)`: saves
    /// the values (by id) and adds the ids to, or removes them from, the
    /// tags; the ids that failed.
    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable>;

    /// `doDeleteYieldTags($ids)`: deletes the items, and adds to `tags`
    /// the tags each one had. An error after some items makes
    /// `deleteItems()` try them again one by one; what `tags` got until
    /// then still counts, as what PHP's generator gave.
    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable>;

    /// `doDeleteTagRelations($tagData)`: removes the ids from the tags.
    fn do_delete_tag_relations(&self, tag_data: &TagData) -> Result<bool, Throwable>;

    /// `doInvalidate($tagIds)`: deletes the items of the tags.
    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable>;
}

/// The default `doDeleteYieldTags($ids)`: the tags of the values
/// `doFetch()` gives, then `doDelete()`.
pub fn delete_yield_tags<B: Backend>(
    backend: &B,
    ids: &[Vec<u8>],
    tags: &mut DeletedTags,
) -> Result<(), Throwable> {
    for (id, value) in backend.do_fetch(ids)? {
        let list = match value {
            Packed::Value(Value::Array(value)) => match value.get(&Key::from("tags")) {
                Some(Value::Array(list)) => list.iter().map(|(_, tag)| tag.clone()).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        tags.push((id, list));
    }
    backend.do_delete(ids)?;
    Ok(())
}

fn tag_bytes(tag: &Value) -> Vec<u8> {
    tag.to_php_string()
        .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `$createCacheItem($key, $value, $isHit)` of `AbstractTagAwareAdapter`:
/// a taggable item, a hit when the value has the expected structure.
pub(crate) fn create_cache_item(key: &[u8], value: Option<Packed>, is_hit: bool) -> CacheItem {
    let mut item = CacheItem::with_key(key);
    item.is_taggable = true;
    // If structure does not match what we expect return item as is (no
    // value and not a hit)
    let Some(Packed::Value(Value::Array(value))) = value else {
        return item;
    };
    let Some(inner) = value.get(&Key::from("value")) else {
        return item;
    };
    item.is_hit = is_hit;
    // Extract value, tags and meta data from the cache value
    item.value = inner.clone();
    let mut metadata = PhpArray::new();
    let tags: PhpArray = match value.get(&Key::from("tags")) {
        Some(Value::Array(list)) => list
            .iter()
            .map(|(_, tag)| (Key::from_bytes(&tag_bytes(tag)), tag.clone()))
            .collect(),
        _ => PhpArray::new(),
    };
    metadata.insert(METADATA_TAGS, Value::Array(tags));
    if let Some(Value::String(meta)) = value.get(&Key::from("meta"))
        && let Some(meta) = meta.as_bytes().get(..8)
    {
        // For compactness these values are packed, & expiry is offset to
        // reduce size
        let expiry = i64::from(u32::from_le_bytes([meta[0], meta[1], meta[2], meta[3]]));
        let ctime = i64::from(u32::from_be_bytes([meta[4], meta[5], meta[6], meta[7]]));
        metadata.insert(METADATA_EXPIRY, Value::Int(expiry + METADATA_EXPIRY_OFFSET));
        metadata.insert(METADATA_CTIME, Value::Int(ctime));
    }
    item.metadata = metadata.into();
    item
}

/// A value to save, and the tags to add it to or remove it from
/// (`$value['tag-operations']`).
struct Tagged {
    value: Value,
    add: Vec<Vec<u8>>,
    remove: Vec<Vec<u8>>,
}

/// `pack('VN', $expiry, $ctime)`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "pack() keeps the low 32 bits"
)]
fn pack_meta(expiry: i64, ctime: i64) -> Vec<u8> {
    let mut meta = (expiry as u32).to_le_bytes().to_vec();
    meta.extend_from_slice(&(ctime as u32).to_be_bytes());
    meta
}

impl<B: Backend> AbstractAdapter<B> {
    /// Whether the overridden `getId()` of an `AbstractTagAwareAdapter`
    /// refuses the key: an item there would take the place of a tag.
    pub(crate) fn is_reserved(&self, key: &[u8]) -> bool {
        self.backend().tag_storage().is_some_and(|storage| {
            let prefix = storage.tags_prefix();
            !prefix.is_empty() && key.starts_with(prefix)
        })
    }

    /// `$this->getId(static::TAGS_PREFIX.$tag, $this->rootNamespace)`.
    fn tag_id(&self, state: &mut State, tag: &[u8]) -> Result<Vec<u8>, Throwable> {
        let root = state.root_namespace.clone();
        let prefix = self
            .backend()
            .tag_storage()
            .map_or(TAGS_PREFIX, TagStorage::tags_prefix);
        self.get_id_in(state, &[prefix, tag].concat(), Some(&root))
    }

    /// `$mergeByLifetime(...)` of `AbstractTagAwareAdapter`.
    #[expect(
        clippy::type_complexity,
        reason = "the two arrays of upstream's closure"
    )]
    fn merge_by_lifetime_tagged(
        &self,
        state: &mut State,
        deferred: IndexMap<Vec<u8>, CacheItem>,
    ) -> Result<(IndexMap<i64, IndexMap<Vec<u8>, Tagged>>, Vec<Vec<u8>>), Throwable> {
        let mut by_lifetime: IndexMap<i64, IndexMap<Vec<u8>, Tagged>> = IndexMap::new();
        let now = microtime();
        let mut expired_ids = Vec::new();
        for (key, item) in deferred {
            let ttl = match item.expiry {
                None => state.default_lifetime.max(0),
                Some(0.0) => 0,
                Some(expiry) => {
                    #[expect(clippy::cast_possible_truncation, reason = "PHP's (int)")]
                    let ttl = (0.1 + expiry - now) as i64;
                    if ttl <= 0 {
                        expired_ids.push(self.get_id(state, &key)?);
                        continue;
                    }
                    ttl
                }
            };
            // Store Value and Tags on the cache value
            let mut metadata = item.new_metadata.clone();
            let tags = match metadata.remove(&Key::from(METADATA_TAGS)) {
                Some(Value::Array(tags)) => tags,
                _ => PhpArray::new(),
            };
            let mut value = PhpArray::new();
            value.insert("value", item.value.clone());
            if !metadata.is_empty() {
                // For compactness, expiry and creation duration are packed,
                // using magic numbers as separators
                let expiry = metadata
                    .get(&Key::from(METADATA_EXPIRY))
                    .map_or(0.0, php2rs_compatibility_tools::value::ops::to_float);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    reason = "PHP's float arithmetic and (int)"
                )]
                let expiry = (0.1 + expiry - METADATA_EXPIRY_OFFSET as f64) as i64;
                let ctime = metadata
                    .get(&Key::from(METADATA_CTIME))
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                value.insert(
                    "meta",
                    Value::String(PhpString::from(pack_meta(expiry, ctime))),
                );
            }

            // Extract tag changes, these should be removed from values in
            // doSave(). All tags are added, as the item may have been
            // removed from them since it was fetched
            let mut add = Vec::new();
            for (_, tag) in tags.iter() {
                add.push(self.tag_id(state, &tag_bytes(tag))?);
            }
            let mut remove = Vec::new();
            if let Some(Value::Array(old_tags)) = item.metadata.get().get(&Key::from(METADATA_TAGS))
            {
                for (old, removed_tag) in old_tags.iter() {
                    if tags.get(old).is_none() {
                        remove.push(self.tag_id(state, &tag_bytes(removed_tag))?);
                    }
                }
            }
            let list: PhpArray = tags
                .iter()
                .enumerate()
                .map(|(i, (tag, _))| {
                    (
                        Key::Int(i64::try_from(i).unwrap_or(i64::MAX)),
                        Value::String(PhpString::from(key_bytes(tag))),
                    )
                })
                .collect();
            value.insert("tags", Value::Array(list));
            // keep PHP's key order: value, tags, meta
            let mut ordered = PhpArray::new();
            for name in ["value", "tags", "meta"] {
                if let Some(v) = value.get(&Key::from(name)) {
                    ordered.insert(name, v.clone());
                }
            }

            let id = self.get_id(state, &key)?;
            by_lifetime.entry(ttl).or_default().insert(
                id,
                Tagged {
                    value: Value::Array(ordered),
                    add,
                    remove,
                },
            );
            item.metadata.set(item.new_metadata.clone());
        }
        Ok((by_lifetime, expired_ids))
    }

    /// `extractTagData($values, $addTagData, $removeTagData)`.
    fn extract_tag_data(
        values: &[(&Vec<u8>, &Tagged)],
    ) -> (Vec<(Vec<u8>, Value)>, TagData, TagData) {
        let mut add_tag_data = TagData::new();
        let mut remove_tag_data = TagData::new();
        let mut plain = Vec::with_capacity(values.len());
        for (id, value) in values {
            for tag_id in &value.add {
                add_tag_data
                    .entry(tag_id.clone())
                    .or_default()
                    .push((*id).clone());
            }
            for tag_id in &value.remove {
                remove_tag_data
                    .entry(tag_id.clone())
                    .or_default()
                    .push((*id).clone());
            }
            plain.push(((*id).clone(), value.value.clone()));
        }
        (plain, add_tag_data, remove_tag_data)
    }

    /// `commit()` of `AbstractTagAwareAdapter`.
    pub(crate) fn commit_tagged(&self, state: &mut State, storage: &dyn TagStorage) -> bool {
        let mut deferred = std::mem::take(&mut state.deferred);
        let count = deferred.len();
        deferred.retain(|key, _| !self.is_reserved(key));
        let mut ok = deferred.len() == count;
        let Ok((by_lifetime, expired_ids)) = self.merge_by_lifetime_tagged(state, deferred) else {
            return false;
        };

        if !expired_ids.is_empty() {
            // Tags are not cleaned up in this case, however that is done
            // on invalidateTags().
            ok = self.delete_expired(&expired_ids) && ok;
        }
        let mut retry: Vec<(i64, Vec<u8>)> = Vec::new();
        for (lifetime, values) in &by_lifetime {
            let entries: Vec<(&Vec<u8>, &Tagged)> = values.iter().collect();
            let (plain, add, remove) = Self::extract_tag_data(&entries);
            let result = storage.do_save_tagged(&plain, *lifetime, &add, &remove);
            match &result {
                Ok(failed) if failed.is_empty() => {}
                Ok(failed) => {
                    for id in failed {
                        ok = false;
                        let value = values
                            .get(id)
                            .map_or(Packed::Value(Value::from("unknown")), |v| {
                                Packed::Value(v.value.clone())
                            });
                        self.log_tagged_failure(state, id, &value, values.contains_key(id), None);
                    }
                }
                Err(e) if values.len() == 1 => {
                    for (id, value) in values {
                        ok = false;
                        let value = Packed::Value(value.value.clone());
                        self.log_tagged_failure(state, id, &value, true, Some(e));
                    }
                }
                Err(_) => retry.extend(values.keys().map(|id| (*lifetime, id.clone()))),
            }
        }

        // When bulk-save failed, retry each item individually
        for (lifetime, id) in retry {
            let Some(value) = by_lifetime.get(&lifetime).and_then(|v| v.get(&id)) else {
                continue;
            };
            let (plain, add, remove) = Self::extract_tag_data(&[(&id, value)]);
            let result = storage.do_save_tagged(&plain, lifetime, &add, &remove);
            if matches!(&result, Ok(failed) if failed.is_empty()) {
                continue;
            }
            ok = false;
            let packed = Packed::Value(value.value.clone());
            self.log_tagged_failure(state, &id, &packed, true, result.as_ref().err());
        }
        ok
    }

    /// The `Failed to save key "{key}" of type ...` warning: the type is
    /// `unknown` for an id that is not one of the values.
    fn log_tagged_failure(
        &self,
        state: &State,
        id: &[u8],
        value: &Packed,
        known: bool,
        error: Option<&Throwable>,
    ) {
        if known {
            self.log_save_failure(state, id, value, error);
            return;
        }
        let message = format!(
            "Failed to save key \"{{key}}\" of type unknown{}",
            error.map_or_else(|| ".".to_owned(), |e| format!(": {e}"))
        );
        let key = id.get(state.root_namespace.len()..).unwrap_or_default();
        self.log(&message, vec![("key", bytes(key))], error);
    }

    /// `deleteItems($keys)` of `AbstractTagAwareAdapter`, from the ids by
    /// key.
    pub(crate) fn delete_tagged(
        &self,
        ids: &IndexMap<Vec<u8>, Vec<u8>>,
        storage: &dyn TagStorage,
    ) -> bool {
        if ids.is_empty() {
            return true;
        }
        let mut ok = true;
        let mut tag_data = TagData::new();
        let all: Vec<Vec<u8>> = ids.values().cloned().collect();
        let mut list = DeletedTags::new();
        if storage.do_delete_yield_tags(&all, &mut list).is_err() {
            ok = false;
        }
        {
            let mut state = self.state();
            for (id, tags) in list {
                for tag in tags {
                    match self.tag_id(&mut state, &tag_bytes(&tag)) {
                        Ok(tag_id) => tag_data.entry(tag_id).or_default().push(id.clone()),
                        Err(_) => ok = false,
                    }
                }
            }
        }

        let related =
            tag_data.is_empty() || matches!(storage.do_delete_tag_relations(&tag_data), Ok(true));
        if related && ok {
            return true;
        }

        ok = true;

        // When bulk-delete failed, retry each item individually
        for (key, id) in ids {
            let result = self.backend().do_delete(std::slice::from_ref(id));
            if matches!(result, Ok(true)) {
                continue;
            }
            let error = result.err();
            let message = format!(
                "Failed to delete key \"{{key}}\"{}",
                error
                    .as_ref()
                    .map_or_else(|| ".".to_owned(), |e| format!(": {e}"))
            );
            self.log(&message, vec![("key", bytes(key))], error.as_ref());
            ok = false;
        }
        ok
    }

    /// `invalidateTags($tags)` of `AbstractTagAwareAdapter`: `false`
    /// without tags or without a tag storage.
    pub fn invalidate_tags_of(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        let Some(storage) = self.backend().tag_storage() else {
            return Ok(false);
        };
        if tags.is_empty() {
            return Ok(false);
        }
        let mut tag_ids: Vec<Vec<u8>> = Vec::new();
        {
            let mut state = self.state();
            let mut seen: Vec<&[u8]> = Vec::new();
            for &tag in tags {
                if seen.contains(&tag) {
                    continue;
                }
                seen.push(tag);
                tag_ids.push(self.tag_id(&mut state, tag)?);
            }
        }
        match storage.do_invalidate(&tag_ids) {
            Ok(true) => Ok(true),
            Ok(false) => Ok(false),
            Err(e) => {
                self.log(
                    &format!("Failed to invalidate tags: {e}"),
                    Vec::new(),
                    Some(&e),
                );
                Ok(false)
            }
        }
    }
}
