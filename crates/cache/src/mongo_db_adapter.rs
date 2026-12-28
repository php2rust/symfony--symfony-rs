//! Port of Symfony\Component\Cache\Adapter\MongoDbAdapter.php (feature
//! `mongodb`): an [`AbstractAdapter`] that stores each item as a document
//! `{_id, data, expires_at}` of a MongoDB collection. With the TTL index
//! that `setup()` creates on `expires_at`, the server removes the expired
//! items by itself.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/MongoDbAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use psr_cache::Throwable;
use symfony_php_mongodb::{BulkWrite, CollectionInterface, Document};

use crate::PruneableInterface;
use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::cache_item::SharedPsrClock;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface};
use crate::mongo_db_trait::{MAX_ID_LENGTH, id_filter, string};
pub use crate::mongo_db_trait::{Mongo, MongoDb, Options, create_connection, parse_dsn};
use crate::value_wrapper::Packed;

/// `MongoDbAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\MongoDbAdapter";

/// `MongoDbAdapter`: an [`AbstractAdapter`] over a MongoDB collection.
pub type MongoDbAdapter = AbstractAdapter<MongoDbItems>;

/// The storage of a [`MongoDbAdapter`].
#[derive(Debug)]
pub struct MongoDbItems(MongoDb);

impl AbstractAdapter<MongoDbItems> {
    /// `new MongoDbAdapter($mongo, $namespace, $defaultLifetime, $options,
    /// $marshaller, $clock)`: an empty namespace falls back to the one of
    /// the DSN.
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
        let marshaller = marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default()));
        let (storage, namespace) = MongoDb::new(mongo, namespace, options, marshaller, clock)?;
        Self::new(MongoDbItems(storage), &namespace, default_lifetime)
    }

    /// `setup()`: creates the TTL index on `expires_at`. Call it once.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    pub fn setup(&self) -> Result<(), Throwable> {
        self.backend().0.setup()
    }

    /// `$this->collection`.
    pub fn collection(&self) -> &Arc<dyn CollectionInterface> {
        self.backend().0.collection()
    }
}

impl Backend for MongoDbItems {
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
        let (values, failed) = self.0.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed.is_empty());
        }
        let expires_at = self.0.expiry(lifetime);

        let mut operations = BulkWrite::unordered();
        for (id, data) in values {
            let id = string(&id)?;
            let filter = id_filter(&id);
            let mut document = Document::new().with("_id", id).with("data", data);
            if let Some(expires_at) = &expires_at {
                document = document.with("expires_at", expires_at.clone());
            }
            // replaceOne
            operations.update(filter, document, true);
        }
        self.0.bulk_write(&operations)?;
        Ok(failed.is_empty())
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn duplicate(&self) -> Self {
        Self(self.0.duplicate())
    }
}

impl PruneableInterface for MongoDbItems {
    /// `prune()`: deletes every expired document; `false` when the driver
    /// throws, which upstream lets through.
    fn prune(&self) -> bool {
        self.0.prune().is_ok()
    }
}
