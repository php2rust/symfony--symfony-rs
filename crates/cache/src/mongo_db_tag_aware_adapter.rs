//! Port of Symfony\Component\Cache\Adapter\MongoDbTagAwareAdapter.php
//! (feature `mongodb`): a pool over a MongoDB collection, as
//! [`MongoDbAdapter`](crate::mongo_db_adapter::MongoDbAdapter), whose
//! documents have an array of the tags of the item. The invalidation of a
//! tag is a single delete query on the field `tags`. `setup()` creates the
//! indexes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/MongoDbTagAwareAdapter.php

use std::collections::HashMap;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;
use symfony_php_mongodb::{Bson, BulkWrite, CollectionInterface, Document};

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::abstract_tag_aware_adapter::{DeletedTags, TagData, TagStorage, delete_yield_tags};
use crate::cache_item::SharedPsrClock;
use crate::marshaller::{self, MarshallerInterface};
use crate::mongo_db_trait::{MAX_ID_LENGTH, Mongo, MongoDb, Options, id_filter, id_list, string};
use crate::tag_aware_marshaller::TagAwareMarshaller;
use crate::value_wrapper::Packed;
use crate::{PruneableInterface, TagAwareAdapterInterface};

/// `MongoDbTagAwareAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\MongoDbTagAwareAdapter";

/// `MongoDbTagAwareAdapter`: an `AbstractTagAwareAdapter` over a MongoDB
/// collection.
pub type MongoDbTagAwareAdapter = AbstractAdapter<MongoDbTagAware>;

/// The storage of a [`MongoDbTagAwareAdapter`].
#[derive(Debug)]
pub struct MongoDbTagAware(MongoDb);

impl AbstractAdapter<MongoDbTagAware> {
    /// `new MongoDbTagAwareAdapter($mongo, $namespace, $defaultLifetime,
    /// $options, $marshaller, $clock)`: the marshaller is wrapped in a
    /// [`TagAwareMarshaller`].
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a DSN or a namespace that
    /// is not valid.
    pub fn create(
        mongo: Mongo,
        namespace: &[u8],
        default_lifetime: i64,
        options: Options,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
        clock: Option<SharedPsrClock>,
    ) -> Result<Self, Throwable> {
        let marshaller = Arc::new(TagAwareMarshaller::new(marshaller));
        let (storage, namespace) = MongoDb::new(mongo, namespace, options, marshaller, clock)?;
        Self::new(MongoDbTagAware(storage), &namespace, default_lifetime)
    }

    /// `setup()`: creates the TTL index on `expires_at` and an index on the
    /// tags. Call it once.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    pub fn setup(&self) -> Result<(), Throwable> {
        self.backend().0.setup()?;
        // A partial multikey index skips items stored without any tag.
        self.backend().0.create_partial_index("tags", None)
    }

    /// `$this->collection`.
    pub fn collection(&self) -> &Arc<dyn CollectionInterface> {
        self.backend().0.collection()
    }
}

impl Backend for MongoDbTagAware {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(MAX_ID_LENGTH)
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.0.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.0.do_have(id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        self.0.do_clear(namespace)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.0.do_delete(ids)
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

    fn duplicate(&self) -> Self {
        Self(self.0.duplicate())
    }
}

impl TagStorage for MongoDbTagAware {
    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let (values, failed) = self.0.marshall(values)?;
        if values.is_empty() {
            return Ok(failed);
        }
        let expires_at = self.0.expiry(lifetime);

        // group the tags to add per item id
        let mut added_tags: HashMap<&[u8], Vec<Bson>> = HashMap::new();
        for (tag_id, ids) in add_tag_data {
            for id in ids {
                if !failed.contains(id) {
                    added_tags.entry(id).or_default().push(string(tag_id)?);
                }
            }
        }

        let mut operations = BulkWrite::unordered();
        for (id, data) in values {
            let tags = added_tags.remove(id.as_slice());
            let id = string(&id)?;
            let filter = id_filter(&id);
            let mut set = Document::new().with("data", data);
            let mut update = Document::new().with("$setOnInsert", Document::new().with("_id", id));
            if let Some(expires_at) = &expires_at {
                set = set.with("expires_at", expires_at.clone());
            } else {
                update = update.with("$unset", Document::new().with("expires_at", ""));
            }
            update = update.with("$set", set);
            if let Some(tags) = tags {
                update = update.with(
                    "$addToSet",
                    Document::new().with("tags", Document::new().with("$each", tags)),
                );
            }
            // updateOne
            operations.update(filter, update, true);
        }

        for (tag_id, ids) in remove_tag_data {
            let ids: Vec<Vec<u8>> = ids
                .iter()
                .filter(|id| !failed.contains(id))
                .cloned()
                .collect();
            if !ids.is_empty() {
                operations.update_many(
                    Document::new().with("_id", Document::new().with("$in", id_list(&ids)?)),
                    Document::new().with(
                        "$pull",
                        Document::new()
                            .with("tags", Document::new().with("$in", vec![string(tag_id)?])),
                    ),
                );
            }
        }

        self.0.bulk_write(&operations)?;
        Ok(failed)
    }

    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable> {
        delete_yield_tags(self, ids, tags)
    }

    /// The tags are embedded in the documents of the items, so the deletion
    /// of an item removes its tags at the same time.
    fn do_delete_tag_relations(&self, _tag_data: &TagData) -> Result<bool, Throwable> {
        Ok(true)
    }

    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.0.delete_many(
            Document::new().with("tags", Document::new().with("$in", id_list(tag_ids)?)),
        )?;
        Ok(true)
    }
}

impl PruneableInterface for MongoDbTagAware {
    /// `prune()`: deletes every expired document; `false` when the driver
    /// throws, which upstream lets through.
    fn prune(&self) -> bool {
        self.0.prune().is_ok()
    }
}

impl TagAwareAdapterInterface for MongoDbTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

impl symfony_cache_contracts::TagAwareCacheInterface for MongoDbTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}
