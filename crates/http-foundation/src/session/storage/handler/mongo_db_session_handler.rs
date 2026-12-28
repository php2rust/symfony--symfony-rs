//! Port of Symfony\Component\HttpFoundation\Session\Storage\Handler\MongoDbSessionHandler.php
//! (feature `mongodb`): sessions in a MongoDB collection, one document per
//! session (id, data as `Binary`, time of the write and expiry as
//! `UTCDateTime`).
//!
//! ext-mongodb's `MongoDB\Driver\Manager` is `symfony_php_mongodb`'s
//! [`Manager`]; a `MongoDB\Client` is a [`ClientInterface`], whose
//! `getManager()` the constructor calls. Session ids, which PHP makes of
//! ASCII characters, are stored as BSON strings.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Session/Storage/Handler/MongoDbSessionHandler.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_php_mongodb::{
    Bson, BulkWrite, ClientInterface, Document, Manager, MongoException, WriteConcern,
};

use super::abstract_session_handler::{AbstractSessionHandler, Backend};
use super::{
    ClearableSessionHandlerInterface, ExistingSession, HandlerResult, SessionHandlerInterface,
    SessionUpdateTimestampHandlerInterface, Ttl, max_lifetime,
};
use crate::exception::{Class, Error};
use crate::streamed_response::Throwable;

/// `MongoDbSessionHandler::class`.
pub const CLASS: &str =
    "Symfony\\Component\\HttpFoundation\\Session\\Storage\\Handler\\MongoDbSessionHandler";

/// `Binary::TYPE_GENERIC`.
const TYPE_GENERIC: u8 = 0;

/// The `$mongo` argument of the constructor.
#[derive(Debug, Clone)]
pub enum Mongo {
    /// A `MongoDB\Client`.
    Client(Arc<dyn ClientInterface>),
    /// A `MongoDB\Driver\Manager`.
    Manager(Arc<Manager>),
}

/// `MongoDbSessionHandler`.
#[derive(Debug)]
pub struct MongoDbSessionHandler {
    parent: AbstractSessionHandler,
    manager: Arc<Manager>,
    namespace: String,
    id_field: String,
    data_field: String,
    time_field: String,
    expiry_field: String,
    ttl: Option<Ttl>,
    existing_session: ExistingSession,
}

fn mongo_error(error: MongoException) -> Throwable {
    Arc::new(error)
}

/// `$options[$name]` when it is set (`isset()`).
fn option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    options
        .get(&Key::from(name))
        .filter(|value| !matches!(value, Value::Null))
}

fn string_option(options: &PhpArray, name: &str, default: &str) -> String {
    option(options, name).map_or_else(
        || default.to_owned(),
        |value| {
            String::from_utf8_lossy(value.to_php_string().unwrap_or_default().as_bytes())
                .into_owned()
        },
    )
}

/// `new UTCDateTime((time() + $additionalSeconds) * 1000)`.
fn utc_date_time(additional_seconds: i64) -> Bson {
    Bson::DateTime(
        time()
            .saturating_add(additional_seconds)
            .saturating_mul(1000),
    )
}

/// A session id as a BSON string.
fn id(session_id: &[u8]) -> Bson {
    Bson::String(String::from_utf8_lossy(session_id).into_owned())
}

impl MongoDbSessionHandler {
    /// `new MongoDbSessionHandler($mongo, $options)`.
    ///
    /// The options are `database` and `collection` (both required),
    /// `id_field` (`_id`), `data_field` (`data`), `time_field` (`time`),
    /// `expiry_field` (`expires_at`) and `ttl` (seconds; a `\Closure` is
    /// given with [`MongoDbSessionHandler::with_ttl`]).
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when `database` or `collection` is
    /// missing.
    pub fn new(mongo: Mongo, options: &PhpArray) -> HandlerResult<Self> {
        let (Some(database), Some(collection)) =
            (option(options, "database"), option(options, "collection"))
        else {
            return Err(Arc::new(Error::new(
                Class::PhpInvalidArgument,
                "You must provide the \"database\" and \"collection\" option for MongoDBSessionHandler.",
            )));
        };
        let manager = match mongo {
            Mongo::Client(client) => client.get_manager(),
            Mongo::Manager(manager) => manager,
        };
        let namespace = format!(
            "{}.{}",
            String::from_utf8_lossy(database.to_php_string().unwrap_or_default().as_bytes()),
            String::from_utf8_lossy(collection.to_php_string().unwrap_or_default().as_bytes()),
        );
        Ok(Self {
            parent: AbstractSessionHandler::default(),
            manager,
            namespace,
            id_field: string_option(options, "id_field", "_id"),
            data_field: string_option(options, "data_field", "data"),
            time_field: string_option(options, "time_field", "time"),
            expiry_field: string_option(options, "expiry_field", "expires_at"),
            ttl: option(options, "ttl")
                .map(|ttl| Ttl::Seconds(php2rs_compatibility_tools::value::numeric::int_cast(ttl))),
            existing_session: ExistingSession::default(),
        })
    }

    /// The `ttl` option as a `\Closure`.
    #[must_use]
    pub fn with_ttl(mut self, ttl: Ttl) -> Self {
        self.ttl = Some(ttl);
        self
    }

    fn execute_bulk_write(
        &self,
        write: &BulkWrite,
    ) -> HandlerResult<symfony_php_mongodb::WriteResult> {
        self.manager
            .execute_bulk_write(&self.namespace, write, WriteConcern::Default)
            .map_err(mongo_error)
    }
}

impl Backend for MongoDbSessionHandler {
    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        self.parent.read(self, session_id)
    }

    /// `doRead($sessionId)`: the data of the session, `''` when it is
    /// missing or expired.
    fn do_read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        let documents = self
            .manager
            .execute_query(
                &self.namespace,
                Document::new().with(&self.id_field, id(session_id)).with(
                    &self.expiry_field,
                    Document::new().with("$gte", utc_date_time(0)),
                ),
                Some(1),
                Some(
                    Document::new()
                        .with("_id", false)
                        .with(&self.data_field, true),
                ),
            )
            .map_err(mongo_error)?;
        // Not found: ''
        let data = match documents
            .first()
            .and_then(|document| document.get(&self.data_field))
        {
            Some(Bson::Binary(_, data)) => PhpString::from(data.as_slice()),
            Some(Bson::String(data)) => PhpString::from(data.as_str()),
            _ => PhpString::default(),
        };
        self.existing_session.set_read(session_id, data.as_bytes());
        Ok(Some(data))
    }

    /// `doWrite($sessionId, $data)`: an upsert of the data, the time and
    /// the expiry.
    fn do_write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        let expiry = utc_date_time(max_lifetime(self.ttl.as_ref()));
        let fields = Document::new()
            .with(&self.time_field, utc_date_time(0))
            .with(&self.expiry_field, expiry)
            .with(&self.data_field, Bson::Binary(TYPE_GENERIC, data.to_vec()));
        let mut write = BulkWrite::new();
        write.update(
            Document::new().with(&self.id_field, id(session_id)),
            Document::new().with("$set", fields),
            // A session destroyed after it was read, for example by a concurrent logout, must not be recreated
            !self.existing_session.is(session_id),
        );
        self.execute_bulk_write(&write)?;
        Ok(true)
    }

    /// `doDestroy($sessionId)`.
    fn do_destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.existing_session.forget(session_id);
        let mut write = BulkWrite::new();
        write.delete(Document::new().with(&self.id_field, id(session_id)), true);
        self.execute_bulk_write(&write)?;
        Ok(true)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        self.parent.destroy(self, session_id)
    }
}

impl ClearableSessionHandlerInterface for MongoDbSessionHandler {
    fn clear(&self) -> HandlerResult<()> {
        let mut write = BulkWrite::new();
        write.delete(Document::new(), false);
        self.execute_bulk_write(&write)?;
        Ok(())
    }
}

impl SessionHandlerInterface for MongoDbSessionHandler {
    fn as_clearable(&self) -> Option<&dyn ClearableSessionHandlerInterface> {
        Some(self)
    }

    fn class(&self) -> String {
        CLASS.to_owned()
    }

    fn write_class(&self) -> String {
        super::abstract_session_handler::CLASS.to_owned()
    }

    fn open(&self, save_path: &[u8], session_name: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.open(save_path, session_name))
    }

    fn close(&self) -> HandlerResult<bool> {
        Ok(true)
    }

    fn read(&self, session_id: &[u8]) -> HandlerResult<Option<PhpString>> {
        Backend::read(self, session_id)
    }

    fn write(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        self.parent.write(self, session_id, data)
    }

    fn destroy(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Backend::destroy(self, session_id)
    }

    /// `gc($maxlifetime)`: deletes the expired sessions and gives their
    /// number.
    fn gc(&self, _max_lifetime: i64) -> HandlerResult<Option<i64>> {
        let mut write = BulkWrite::new();
        write.delete(
            Document::new().with(
                &self.expiry_field,
                Document::new().with("$lt", utc_date_time(0)),
            ),
            false,
        );
        Ok(Some(self.execute_bulk_write(&write)?.deleted))
    }

    fn as_update_timestamp(&self) -> Option<&dyn SessionUpdateTimestampHandlerInterface> {
        Some(self)
    }
}

impl SessionUpdateTimestampHandlerInterface for MongoDbSessionHandler {
    fn validate_id(&self, session_id: &[u8]) -> HandlerResult<bool> {
        Ok(self.parent.validate_id(self, session_id))
    }

    /// `updateTimestamp($sessionId, $data)`: a new time and expiry; empty
    /// data destroys the session.
    fn update_timestamp(&self, session_id: &[u8], data: &[u8]) -> HandlerResult<bool> {
        // PHP 8.6 calls updateTimestamp() instead of write() for a session that is still empty
        if data.is_empty() {
            return Backend::destroy(self, session_id);
        }
        let expiry = utc_date_time(max_lifetime(self.ttl.as_ref()));
        let mut write = BulkWrite::new();
        write.update(
            Document::new().with(&self.id_field, id(session_id)),
            Document::new().with(
                "$set",
                Document::new()
                    .with(&self.time_field, utc_date_time(0))
                    .with(&self.expiry_field, expiry),
            ),
            false,
        );
        self.execute_bulk_write(&write)?;
        Ok(true)
    }
}
