//! `MongoDbStore`: one document per lock in a MongoDB collection (feature
//! `mongodb`), over this crate's `MongoDB\Driver\Manager`
//! ([`crate::mongodb::Manager`]).
//!
//! The `MongoDB\Client`, `MongoDB\Database` and `MongoDB\Collection`
//! objects of mongodb/mongodb are the [`ClientInterface`],
//! [`DatabaseInterface`] and [`CollectionInterface`] traits: the getters
//! the store calls.
//!
//! Upstream: symfony/lock Store/MongoDbStore.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::Value;

use crate::exception::{Exception, ExceptionClass, Result};
use crate::key::Key;
use crate::mongodb::{
    Bson, BulkWrite, ClientOptions, Document, Manager, MongoException, WriteConcern,
};
use crate::persisting_store_interface::PersistingStoreInterface;
use crate::php;
use crate::store::expiring_store_trait::check_not_expired;

/// `MongoDbStore::class`, also the key state that holds the token.
pub const CLASS: &str = "Symfony\\Component\\Lock\\Store\\MongoDbStore";

/// The `MongoDB\Client`, `MongoDB\Database` and `MongoDB\Collection`
/// getters the store calls.
pub use crate::mongodb::{ClientInterface, CollectionInterface, DatabaseInterface};

/// The `$mongo` argument of the constructor.
#[derive(Debug, Clone)]
pub enum Mongo {
    /// A `MongoDB\Collection`.
    Collection(Arc<dyn CollectionInterface>),
    /// A `MongoDB\Database`.
    Database(Arc<dyn DatabaseInterface>),
    /// A `MongoDB\Client`.
    Client(Arc<dyn ClientInterface>),
    /// A `MongoDB\Driver\Manager`.
    Manager(Arc<Manager>),
    /// A connection URI (`mongodb://` or `mongodb+srv://`).
    Uri(String),
}

/// The `$options` of the constructor.
#[derive(Debug, Clone, PartialEq)]
pub struct MongoDbStoreOptions {
    /// `gcProbability`: how often `save()` makes the TTL index (0.0 to 1.0).
    pub gc_probability: f64,
    /// `database`.
    pub database: Option<String>,
    /// `collection`.
    pub collection: Option<String>,
    /// `uriOptions` and `driverOptions`, used with a URI.
    pub client: ClientOptions,
}

impl Default for MongoDbStoreOptions {
    fn default() -> Self {
        Self {
            gc_probability: 0.001,
            database: None,
            collection: None,
            client: ClientOptions::default(),
        }
    }
}

/// `MongoDbStore`.
#[derive(Debug)]
pub struct MongoDbStore {
    manager: OnceLock<Arc<Manager>>,
    namespace: String,
    uri: Option<String>,
    options: MongoDbStoreOptions,
    initial_ttl: f64,
}

/// A driver exception as it goes through the store.
pub fn thrown(e: &MongoException) -> Exception {
    let mut parents: Vec<std::borrow::Cow<'static, str>> =
        e.parents().into_iter().map(Into::into).collect();
    parents.extend(["Exception".into(), "Throwable".into()]);
    Exception::with(
        ExceptionClass::Other {
            class: e.class_name().into(),
            parents,
        },
        e.message.clone(),
        e.code,
        None,
    )
}

/// `isDuplicateKeyException($e)`.
fn is_duplicate_key_exception(e: &MongoException) -> bool {
    let code = if let [error] = e.write_errors.as_slice() {
        error.code
    } else {
        e.code
    };

    // Mongo error E11000 - DuplicateKey
    code == 11000
}

/// `createMongoDateTime($seconds)`.
#[expect(
    clippy::cast_possible_truncation,
    reason = "(int) ($seconds * 1000), as PHP converts it"
)]
fn mongo_date_time(seconds: f64) -> Bson {
    Bson::DateTime((seconds * 1000.0) as i64)
}

/// `preg_match('/^(.*[\?&])collection=([^&#]*)&?(([^#]*).*)$/', $uri)`:
/// the prefix, the collection, the rest and the rest up to `#`.
fn match_collection(uri: &str) -> Option<(&str, &str, &str, &str)> {
    // `.` does not match a newline; `$` also matches before a final one
    let body = uri.strip_suffix('\n').unwrap_or(uri);
    if body.contains('\n') {
        return None;
    }
    // `.*` is greedy: the last `collection=` after a `?` or `&`
    let at = body
        .match_indices("collection=")
        .map(|(at, _)| at)
        .filter(|&at| at > 0 && matches!(body.as_bytes()[at - 1], b'?' | b'&'))
        .last()?;
    let prefix = &body[..at];
    let after = &body[at + "collection=".len()..];
    let end = after.find(['&', '#']).unwrap_or(after.len());
    let collection = &after[..end];
    let rest = &after[end..];
    let rest = rest.strip_prefix('&').unwrap_or(rest);
    let before_fragment = &rest[..rest.find('#').unwrap_or(rest.len())];
    Some((prefix, collection, rest, before_fragment))
}

impl MongoDbStore {
    /// `new MongoDbStore($mongo, $options, $initialTtl)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a URI that is not MongoDB's, without
    /// a database or a collection, or a `gcProbability` outside 0 to 1;
    /// `InvalidTtlException` for a TTL that is not positive.
    pub fn new(mongo: Mongo, options: MongoDbStoreOptions, initial_ttl: f64) -> Result<Self> {
        const METHOD: &str = "Symfony\\Component\\Lock\\Store\\MongoDbStore::__construct";
        let mut options = options;
        let manager = OnceLock::new();
        let mut uri = None;

        match mongo {
            Mongo::Collection(collection) => {
                if options.database.is_none() {
                    options.database = Some(collection.get_database_name());
                }
                if options.collection.is_none() {
                    options.collection = Some(collection.get_collection_name());
                }
                let _ = manager.set(collection.get_manager());
            }
            Mongo::Database(database) => {
                if options.database.is_none() {
                    options.database = Some(database.get_database_name());
                }
                let _ = manager.set(database.get_manager());
            }
            Mongo::Client(client) => {
                let _ = manager.set(client.get_manager());
            }
            Mongo::Manager(mongo) => {
                let _ = manager.set(mongo);
            }
            Mongo::Uri(mongo) => {
                uri = Some(Self::skim_uri(&mongo, &mut options)?);
            }
        }

        let Some(database) = options.database.as_deref() else {
            return Err(Exception::invalid_argument(format!(
                "\"{METHOD}()\" requires the \"database\" in the URI path or option."
            )));
        };
        let Some(collection) = options.collection.as_deref() else {
            return Err(Exception::invalid_argument(format!(
                "\"{METHOD}()\" requires the \"collection\" in the URI querystring or option."
            )));
        };
        let namespace = format!("{database}.{collection}");

        if options.gc_probability < 0.0 || options.gc_probability > 1.0 {
            return Err(Exception::invalid_argument(format!(
                "\"{METHOD}()\" gcProbability must be a float from 0.0 to 1.0, \"{:.6}\" given.",
                options.gc_probability
            )));
        }

        if initial_ttl <= 0.0 {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "sprintf('%d') of a float, as PHP converts it"
            )]
            let ttl = initial_ttl as i64;
            return Err(Exception::new(
                ExceptionClass::InvalidTtl,
                format!("\"{METHOD}()\" expects a strictly positive TTL, got \"{ttl}\"."),
            ));
        }

        Ok(Self {
            manager,
            namespace,
            uri,
            options,
            initial_ttl,
        })
    }

    /// `new MongoDbStore($mongo, $options)`: locks of 300 seconds.
    ///
    /// # Errors
    ///
    /// The errors of [`MongoDbStore::new`].
    pub fn with_options(mongo: Mongo, options: MongoDbStoreOptions) -> Result<Self> {
        Self::new(mongo, options, 300.0)
    }

    /// The `uri` property: the URI given to the manager, without
    /// `collection`.
    pub fn uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    /// The `namespace` property: `database.collection`.
    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    /// The `options` property.
    pub const fn options(&self) -> &MongoDbStoreOptions {
        &self.options
    }

    /// `skimUri($uri)`: takes the database (path) and the collection
    /// (query) out of the URI.
    fn skim_uri(uri: &str, options: &mut MongoDbStoreOptions) -> Result<String> {
        if !uri.starts_with("mongodb://") && !uri.starts_with("mongodb+srv://") {
            return Err(Exception::invalid_argument(
                "The given MongoDB Connection URI is invalid. Expecting \"mongodb://\" or \"mongodb+srv://\".",
            ));
        }

        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(uri.as_bytes()) else {
            return Err(Exception::invalid_argument(
                "The given MongoDB Connection URI is invalid.",
            ));
        };
        let path = params.path.unwrap_or_default();
        let trimmed = path
            .iter()
            .position(|&b| b != b'/')
            .map_or(&[][..], |start| &path[start..]);
        let path_db = php2rs_compatibility_tools::value::url::rawurldecode(trimmed);
        if !path_db.is_empty() {
            options.database = Some(String::from_utf8_lossy(&path_db).into_owned());
        }

        if let Some((prefix, collection, rest, before_fragment)) = match_collection(uri) {
            options.collection = Some(collection.to_owned());
            let prefix = if before_fragment.is_empty() {
                &prefix[..prefix.len() - 1]
            } else {
                prefix
            };
            return Ok(format!("{prefix}{rest}"));
        }

        Ok(uri.to_owned())
    }

    /// `getManager()`.
    fn manager(&self) -> &Manager {
        self.manager.get_or_init(|| {
            Arc::new(self.options.client.clone().manager(
                self.uri.as_deref().unwrap_or_default(),
                "symfony-mongodb-lock",
                env!("CARGO_PKG_VERSION"),
            ))
        })
    }

    /// `createTtlIndex($expireAfterSeconds)`.
    ///
    /// # Errors
    ///
    /// The driver's exceptions.
    pub fn create_ttl_index(&self, expire_after_seconds: i64) -> Result<()> {
        let database = self.options.database.as_deref().unwrap_or_default();
        let collection = self.options.collection.as_deref().unwrap_or_default();
        self.manager()
            .execute_command(
                database,
                Document::new().with("createIndexes", collection).with(
                    "indexes",
                    vec![Bson::Document(
                        Document::new()
                            .with("key", Document::new().with("expires_at", 1))
                            .with("name", "expires_at_1")
                            .with("expireAfterSeconds", expire_after_seconds),
                    )],
                ),
            )
            .map(|_| ())
            .map_err(|e| thrown(&e))
    }

    /// `upsert($key, $ttl, $acquiring)`.
    fn upsert(
        &self,
        key: &Key,
        ttl: f64,
        acquiring: bool,
    ) -> std::result::Result<(), MongoException> {
        let now = php::microtime();
        let token = Self::unique_token(key);

        let mut conditions = vec![Bson::Document(
            Document::new().with("token", token.as_str()),
        )];

        if acquiring {
            // Refreshing must not take over the expired lock of another owner, only a new acquisition can
            conditions.push(Bson::Document(Document::new().with(
                "expires_at",
                Document::new().with("$lte", mongo_date_time(now)),
            )));
        }

        let mut write = BulkWrite::new();
        write.update(
            Document::new()
                .with("_id", key.to_string())
                .with("$or", conditions),
            Document::new().with(
                "$set",
                Document::new()
                    .with("_id", key.to_string())
                    .with("token", token.as_str())
                    .with("expires_at", mongo_date_time(now + ttl)),
            ),
            true,
        );

        self.manager()
            .execute_bulk_write(&self.namespace, &write, WriteConcern::Majority)
            .map(|_| ())
    }

    /// `getUniqueToken($key)`.
    fn unique_token(key: &Key) -> String {
        if !key.has_state(CLASS) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(CLASS, Value::from(token));
        }
        match key.get_state(CLASS) {
            Some(Value::String(token)) => token.to_string_lossy().into_owned(),
            _ => String::new(),
        }
    }

    /// `random_int(0, PHP_INT_MAX) / PHP_INT_MAX <= gcProbability`.
    fn gc_due(&self) -> bool {
        let probability = self.options.gc_probability;
        if probability <= 0.0 {
            return false;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "PHP divides the two ints as floats"
        )]
        let draw = php::random_int(0, i64::MAX) as f64 / i64::MAX as f64;
        #[expect(clippy::float_cmp, reason = "upstream's `1.0 === $gcProbability`")]
        let always = probability == 1.0;
        always || draw <= probability
    }
}

impl PersistingStoreInterface for MongoDbStore {
    fn save(&self, key: &Key) -> Result<()> {
        key.reduce_lifetime(self.initial_ttl);

        if let Err(e) = self.upsert(key, self.initial_ttl, true) {
            if e.class != "BulkWriteException" {
                return Err(thrown(&e));
            }
            if is_duplicate_key_exception(&e) {
                return Err(Exception::with(
                    ExceptionClass::LockConflicted,
                    "Lock was acquired by someone else.",
                    0,
                    Some(thrown(&e)),
                ));
            }
            return Err(Exception::with(
                ExceptionClass::LockAcquiring,
                "Failed to acquire lock.",
                0,
                Some(thrown(&e)),
            ));
        }

        if self.gc_due() {
            self.create_ttl_index(0)?;
        }

        check_not_expired(self, key)
    }

    fn put_off_expiration(&self, key: &Key, ttl: f64) -> Result<()> {
        if !key.has_state(CLASS) {
            return Err(Exception::conflicted());
        }

        key.reduce_lifetime(ttl);

        if let Err(e) = self.upsert(key, ttl, false) {
            if e.class != "BulkWriteException" {
                return Err(thrown(&e));
            }
            if is_duplicate_key_exception(&e) {
                return Err(Exception::with(
                    ExceptionClass::LockConflicted,
                    "Failed to put off the expiration of the lock.",
                    0,
                    Some(thrown(&e)),
                ));
            }
            return Err(Exception::with(
                ExceptionClass::LockStorage,
                e.message.clone(),
                0,
                Some(thrown(&e)),
            ));
        }

        check_not_expired(self, key)
    }

    fn delete(&self, key: &Key) -> Result<()> {
        if !key.has_state(CLASS) {
            return Ok(());
        }

        let mut write = BulkWrite::new();
        write.delete(
            Document::new()
                .with("_id", key.to_string())
                .with("token", Self::unique_token(key)),
            true,
        );

        self.manager()
            .execute_bulk_write(&self.namespace, &write, WriteConcern::Majority)
            .map(|_| ())
            .map_err(|e| thrown(&e))
    }

    fn exists(&self, key: &Key) -> Result<bool> {
        if !key.has_state(CLASS) {
            return Ok(false);
        }

        let documents = self
            .manager()
            .execute_query(
                &self.namespace,
                Document::new()
                    .with("_id", key.to_string())
                    .with("token", Self::unique_token(key))
                    .with(
                        "expires_at",
                        Document::new().with("$gt", mongo_date_time(php::microtime())),
                    ),
                Some(1),
                Some(Document::new().with("_id", 1)),
            )
            .map_err(|e| thrown(&e))?;

        Ok(!documents.is_empty())
    }

    fn debug_type(&self) -> String {
        CLASS.to_owned()
    }
}
