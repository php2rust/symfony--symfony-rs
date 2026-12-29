//! Port of Symfony\Component\Cache\Traits\MongoDbTrait.php: what the pools
//! over a MongoDB collection share (feature `mongodb`).
//!
//! The `MongoDB\Client`, `MongoDB\Database` and `MongoDB\Collection`
//! objects of mongodb/mongodb are the traits of the workspace's
//! `symfony-php-mongodb`, whose manager sends the commands. Of the options
//! that upstream forwards to the collection, only `writeConcern` is taken;
//! the manager has no driver options and sends no handshake, so there is no
//! `addDriverInfo()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Traits/MongoDbTrait.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{parse_url, rawurldecode};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_cache::Throwable;
use symfony_php_mongodb::{
    Bson, BulkWrite, ClientInterface, ClientOptions, Collection, CollectionInterface,
    DatabaseInterface, Document, Manager, MongoException, WriteConcern,
};

use crate::cache_item::{self, SharedPsrClock};
use crate::exception::Exception;
use crate::marshaller::{self, MarshallerInterface, PhpException};
use crate::value_wrapper::Packed;

/// `DEFAULT_OPTIONS['database']`.
const DEFAULT_DATABASE: &str = "app";

/// `DEFAULT_OPTIONS['collection']`.
const DEFAULT_COLLECTION: &str = "cache_items";

/// `$this->maxIdLength`.
pub const MAX_ID_LENGTH: usize = 1024;

/// The `$mongo` argument of the constructors.
#[derive(Debug, Clone)]
pub enum Mongo {
    /// A `MongoDB\Collection`.
    Collection(Arc<dyn CollectionInterface>),
    /// A `MongoDB\Client`.
    Client(Arc<dyn ClientInterface>),
    /// A `MongoDB\Database`.
    Database(Arc<dyn DatabaseInterface>),
    /// A DSN (`mongodb://` or `mongodb+srv://`).
    Dsn(String),
}

/// The `$options` of the constructors; `None` is an option that is not set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// `database`, also read from the path of the DSN (default: `app`).
    pub database: Option<String>,
    /// `collection`, also read from the query of the DSN (default:
    /// `cache_items`).
    pub collection: Option<String>,
    /// `namespace`, also read from the query of the DSN.
    pub namespace: Option<String>,
    /// `writeConcern` (default: the server's).
    pub write_concern: Option<WriteConcern>,
    /// `driverOptions`, used with a DSN, and the URI options that
    /// [`create_connection`] gives to its client.
    pub client: ClientOptions,
}

impl Options {
    /// The options of a PHP array: any other option is one of the client's
    /// URI options.
    pub fn from_php(options: &PhpArray) -> Self {
        let mut uri_options = options.clone();
        let mut take = |name: &str| uri_options.remove(&name.into());
        take("lazy");
        let driver_options = match take("driverOptions") {
            Some(Value::Array(driver_options)) => driver_options,
            _ => PhpArray::new(),
        };
        let mut text = |name: &str| {
            take(name)
                .filter(|value| !value.is_null())
                .and_then(|value| value.to_php_string())
                .map(|value| value.to_string_lossy().into_owned())
        };
        Self {
            database: text("database"),
            collection: text("collection"),
            namespace: text("namespace"),
            write_concern: None,
            client: ClientOptions {
                uri_options,
                driver_options,
            },
        }
    }
}

/// `new Client($uri, $uriOptions, self::addDriverInfo($driverOptions))`.
fn new_manager(uri: &str, client: ClientOptions) -> Arc<Manager> {
    Arc::new(client.manager(uri, "symfony-mongodb-cache", env!("CARGO_PKG_VERSION")))
}

/// `parseDsn($dsn, $options)`: reads the options of the pool from the DSN
/// and removes them from the connection string. The options given win.
///
/// # Errors
///
/// Upstream's `InvalidArgumentException` for a DSN that is not valid and
/// for an empty database or collection.
pub fn parse_dsn(dsn: &str, options: Options) -> Result<(Options, String), Throwable> {
    let invalid = |message: &str| Err(Exception::invalid_argument(message));
    let Some(rest) = dsn
        .strip_prefix("mongodb://")
        .or_else(|| dsn.strip_prefix("mongodb+srv://"))
    else {
        return invalid(
            "The given MongoDB DSN is invalid. Expecting \"mongodb://\" or \"mongodb+srv://\".",
        );
    };

    let Some(params) = parse_url(dsn.as_bytes()) else {
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        return invalid(if authority.contains(',') {
            "The given MongoDB DSN is invalid. When it lists several hosts, add the port of the last one too."
        } else {
            "The given MongoDB DSN is invalid."
        });
    };
    if params.host.as_deref().unwrap_or_default().is_empty() {
        return invalid("The given MongoDB DSN is invalid: no host specified.");
    }

    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let query = params.query.as_deref().map(text);
    let mut from_query = Options::default();
    let mut kept = Vec::new();
    for pair in query.as_deref().unwrap_or_default().split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = text(&rawurldecode(key.as_bytes()));
        let value = text(&rawurldecode(value.as_bytes()));

        if matches!(key.as_str(), "database" | "collection") && value.is_empty() {
            return Err(Exception::invalid_argument(format!(
                "The \"{key}\" DSN option must not be empty."
            )));
        }

        match key.as_str() {
            "database" => from_query.database = Some(value),
            "collection" => from_query.collection = Some(value),
            "namespace" => from_query.namespace = Some(value),
            _ => kept.push(pair),
        }
    }

    if options.database.as_deref() == Some("") {
        return invalid("The \"database\" option must not be empty.");
    }
    if options.collection.as_deref() == Some("") {
        return invalid("The \"collection\" option must not be empty.");
    }

    let path = params.path.unwrap_or_default();
    let start = path.iter().position(|&c| c != b'/').unwrap_or(path.len());
    let database = Some(text(&rawurldecode(&path[start..]))).filter(|name| !name.is_empty());
    let options = Options {
        database: options
            .database
            .or(database)
            .or(from_query.database)
            .or_else(|| Some(DEFAULT_DATABASE.to_owned())),
        collection: options
            .collection
            .or(from_query.collection)
            .or_else(|| Some(DEFAULT_COLLECTION.to_owned())),
        namespace: options
            .namespace
            .or(from_query.namespace)
            .or_else(|| Some(String::new())),
        write_concern: options.write_concern,
        client: options.client,
    };

    let dsn = match &query {
        Some(query) => {
            let kept = if kept.is_empty() {
                String::new()
            } else {
                format!("?{}", kept.join("&"))
            };
            dsn.replace(&format!("?{query}"), &kept)
        }
        None => dsn.to_owned(),
    };

    Ok((options, dsn))
}

/// `createConnection($dsn, $options)`: the collection of a DSN; its client
/// connects on first use.
///
/// # Errors
///
/// The errors of [`parse_dsn`].
pub fn create_connection(dsn: &str, options: Options) -> Result<Collection, Throwable> {
    let (options, uri) = parse_dsn(dsn, options)?;
    Ok(Collection::new(
        new_manager(&uri, options.client),
        options.database.as_deref().unwrap_or(DEFAULT_DATABASE),
        options.collection.as_deref().unwrap_or(DEFAULT_COLLECTION),
    ))
}

fn thrown(e: MongoException) -> Throwable {
    Arc::new(e)
}

/// The part of a pool's storage that `MongoDbTrait` gives.
pub struct MongoDb {
    collection: Arc<dyn CollectionInterface>,
    write_concern: WriteConcern,
    pub(crate) marshaller: Arc<dyn MarshallerInterface>,
    clock: Option<SharedPsrClock>,
}

impl std::fmt::Debug for MongoDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MongoDbTrait")
            .field("collection", &self.collection)
            .finish_non_exhaustive()
    }
}

impl MongoDb {
    /// `__construct($mongo, $namespace, ..., $options, $marshaller,
    /// $clock)` without its parent's constructor: the storage, and the
    /// namespace that the pool uses.
    pub(crate) fn new(
        mongo: Mongo,
        namespace: &[u8],
        options: Options,
        marshaller: Arc<dyn MarshallerInterface>,
        clock: Option<SharedPsrClock>,
    ) -> Result<(Self, Vec<u8>), Throwable> {
        let (options, uri) = match &mongo {
            Mongo::Dsn(dsn) => parse_dsn(dsn, options)?,
            _ => (options, String::new()),
        };
        let database = options.database.as_deref().unwrap_or(DEFAULT_DATABASE);
        let name = options.collection.as_deref().unwrap_or(DEFAULT_COLLECTION);

        // The positional namespace wins ('0' is false in PHP)
        let namespace = if matches!(namespace, b"" | b"0") {
            options.namespace.unwrap_or_default().into_bytes()
        } else {
            namespace.to_vec()
        };

        let collection: Arc<dyn CollectionInterface> = match mongo {
            Mongo::Collection(collection) => collection,
            Mongo::Database(mongo) => Arc::new(Collection::new(
                mongo.get_manager(),
                &mongo.get_database_name(),
                name,
            )),
            Mongo::Client(client) => {
                Arc::new(Collection::new(client.get_manager(), database, name))
            }
            Mongo::Dsn(_) => Arc::new(Collection::new(
                new_manager(
                    &uri,
                    ClientOptions {
                        uri_options: PhpArray::new(),
                        driver_options: options.client.driver_options,
                    },
                ),
                database,
                name,
            )),
        };
        let storage = Self {
            collection,
            write_concern: options.write_concern.unwrap_or(WriteConcern::Default),
            marshaller,
            clock,
        };
        Ok((storage, namespace))
    }

    /// `$this->collection`.
    pub fn collection(&self) -> &Arc<dyn CollectionInterface> {
        &self.collection
    }

    pub(crate) fn duplicate(&self) -> Self {
        Self {
            collection: Arc::clone(&self.collection),
            write_concern: self.write_concern,
            marshaller: Arc::clone(&self.marshaller),
            clock: self.clock.clone(),
        }
    }

    /// `getNamespace()`: the database and the collection.
    fn namespace(&self) -> String {
        format!(
            "{}.{}",
            self.collection.get_database_name(),
            self.collection.get_collection_name()
        )
    }

    /// `bulkWrite($operations)`.
    pub(crate) fn bulk_write(&self, bulk: &BulkWrite) -> Result<(), Throwable> {
        self.collection
            .get_manager()
            .execute_bulk_write(&self.namespace(), bulk, self.write_concern)
            .map(|_| ())
            .map_err(thrown)
    }

    /// `deleteMany($filter)`.
    pub(crate) fn delete_many(&self, filter: Document) -> Result<(), Throwable> {
        let mut bulk = BulkWrite::new();
        bulk.delete(filter, false);
        self.bulk_write(&bulk)
    }

    /// `createIndex([$field => 1], $options)`, the index on the documents
    /// that have the field.
    pub(crate) fn create_partial_index(
        &self,
        field: &str,
        expire_after_seconds: Option<i64>,
    ) -> Result<(), Throwable> {
        let mut index = Document::new().with("key", Document::new().with(field, 1));
        if let Some(seconds) = expire_after_seconds {
            index = index.with("expireAfterSeconds", seconds);
        }
        let index = index
            .with(
                "partialFilterExpression",
                Document::new().with(field, Document::new().with("$exists", true)),
            )
            .with("name", format!("{field}_1"));
        let mut command = Document::new()
            .with("createIndexes", self.collection.get_collection_name())
            .with("indexes", vec![Bson::Document(index)]);
        if self.write_concern == WriteConcern::Majority {
            command = command.with("writeConcern", Document::new().with("w", "majority"));
        }
        self.collection
            .get_manager()
            .execute_command(&self.collection.get_database_name(), command)
            .map(|_| ())
            .map_err(thrown)
    }

    /// `setup()`: a TTL index on `expires_at`, so that the server removes
    /// the expired entries by itself. The index is partial, so the entries
    /// without an expiration are not in it.
    pub(crate) fn setup(&self) -> Result<(), Throwable> {
        self.create_partial_index("expires_at", Some(0))
    }

    /// `prune()`: deletes every expired document.
    pub(crate) fn prune(&self) -> Result<(), Throwable> {
        self.delete_many(Document::new().with(
            "expires_at",
            Document::new().with("$lte", self.utc_date_time(None)),
        ))
    }

    /// The filter of the documents that are not expired.
    fn alive(&self, id: Document) -> Document {
        let condition = |operator: &str, value: Bson| {
            Bson::Document(
                Document::new().with("expires_at", Document::new().with(operator, value)),
            )
        };
        Document::new().with("_id", id).with(
            "$or",
            vec![
                condition("$exists", Bson::Bool(false)),
                condition("$gt", self.utc_date_time(None)),
            ],
        )
    }

    pub(crate) fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let documents = self
            .collection
            .get_manager()
            .execute_query(
                &self.namespace(),
                self.alive(Document::new().with("$in", id_list(ids)?)),
                None,
                Some(Document::new().with("_id", 1).with("data", 1)),
            )
            .map_err(thrown)?;
        let mut values = Vec::with_capacity(documents.len());
        for document in documents {
            let (Some(Bson::String(id)), Some(Bson::Binary(_, data))) =
                (document.get("_id"), document.get("data"))
            else {
                continue;
            };
            let value = self
                .marshaller
                .unmarshall(&marshaller::from_php_bytes(data))?;
            let packed = marshaller::unpack(value).ok_or_else(|| {
                PhpException::thrown("DomainException", "Failed to unserialize values.")
            })?;
            values.push((id.clone().into_bytes(), packed));
        }
        Ok(values)
    }

    pub(crate) fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let documents = self
            .collection
            .get_manager()
            .execute_query(
                &self.namespace(),
                self.alive(Document::new().with("$eq", string(id)?)),
                Some(1),
                Some(Document::new().with("_id", 1)),
            )
            .map_err(thrown)?;
        Ok(!documents.is_empty())
    }

    pub(crate) fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        let filter = if namespace.is_empty() {
            Document::new()
        } else {
            let pattern = php2rs_compatibility_tools::regex::preg_quote(namespace, None);
            Document::new().with(
                "_id",
                Bson::Regex(
                    format!("^{}", String::from_utf8_lossy(&pattern)),
                    String::new(),
                ),
            )
        };
        self.delete_many(filter)?;
        Ok(true)
    }

    pub(crate) fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.delete_many(Document::new().with("_id", Document::new().with("$in", id_list(ids)?)))?;
        Ok(true)
    }

    fn now(&self) -> f64 {
        cache_item::now(self.clock.as_deref())
    }

    /// `createUtcDateTime($seconds)`.
    #[expect(clippy::cast_possible_truncation, reason = "PHP's (int)")]
    fn utc_date_time(&self, seconds: Option<f64>) -> Bson {
        Bson::DateTime((seconds.unwrap_or_else(|| self.now()) * 1000.0) as i64)
    }

    /// `expiry($lifetime)`: the date of expiry, or `None` to persist until
    /// manual cleaning.
    #[expect(clippy::cast_precision_loss, reason = "PHP adds the int to a float")]
    pub(crate) fn expiry(&self, lifetime: i64) -> Option<Bson> {
        (lifetime > 0).then(|| self.utc_date_time(Some(self.now() + lifetime as f64)))
    }

    /// `marshall($values, $failed)`: the documents' binary data by id, and
    /// the ids that failed.
    #[expect(clippy::type_complexity, reason = "the two results of marshall()")]
    pub(crate) fn marshall(
        &self,
        values: &[(Vec<u8>, Value)],
    ) -> Result<(Vec<(Vec<u8>, Bson)>, Vec<Vec<u8>>), Throwable> {
        let (values, failed) = self.marshaller.marshall(values)?;
        let values = values
            .into_iter()
            .map(|(id, data)| (id, Bson::Binary(0, marshaller::php_bytes(data.as_bytes()))))
            .collect();
        Ok((values, failed))
    }
}

/// A PHP string as a BSON string.
///
/// # Errors
///
/// The driver's `InvalidArgumentException` for a string that is not UTF-8.
pub(crate) fn string(bytes: &[u8]) -> Result<Bson, Throwable> {
    std::str::from_utf8(bytes).map(Bson::from).map_err(|_| {
        thrown(MongoException::new(
            "UnexpectedValueException",
            format!(
                "Detected invalid UTF-8 for field path \"_id\": {}",
                String::from_utf8_lossy(bytes)
            ),
            0,
        ))
    })
}

/// `array_values($ids)`.
pub(crate) fn id_list(ids: &[Vec<u8>]) -> Result<Vec<Bson>, Throwable> {
    ids.iter().map(|id| string(id)).collect()
}

/// `['_id' => ['$eq' => $id]]`.
pub(crate) fn id_filter(id: &Bson) -> Document {
    Document::new().with("_id", Document::new().with("$eq", id.clone()))
}
