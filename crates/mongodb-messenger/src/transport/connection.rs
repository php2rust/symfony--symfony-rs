//! Port of Symfony\Component\Messenger\Bridge\MongoDb\Transport\Connection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mongodb-messenger Transport/Connection.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::{bin2hex, parse_url, rawurldecode};
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, clock, numeric, ops,
};
use symfony_clock::PsrClockInterface;
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, WrappedList,
};
use symfony_php_mongodb::{
    Bson, ClientOptions, Document, MongoException, MongoResult, ObjectId, Session, WriteConcern,
};

use super::collection::{Client, ClientInterface, CollectionInterface, WriteOptions};

/// The names of `DEFAULT_OPTIONS`.
const OPTIONS: [&str; 4] = ["database", "collection", "queue_name", "redeliver_timeout"];

/// The arguments of [`Connection::send()`].
#[derive(Debug, Clone, Default)]
pub struct Message {
    pub body: PhpString,
    pub headers: PhpArray,
    /// In milliseconds.
    pub delay: i64,
    pub session: Option<Arc<Session>>,
    /// The queue to send to, the configured queue by default.
    pub queue_name: Option<String>,
}

/// What [`Connection::send_batch()`] did, by the key of the messages.
#[derive(Default)]
pub struct SentBatch {
    /// The ids of the inserted messages.
    pub ids: Vec<(Key, ObjectId)>,
    /// The exceptions that prevented inserting the others.
    pub exceptions: WrappedList,
}

/// The documents of [`ConnectionInterface::find_all()`].
pub type FoundDocuments<'a> = Box<dyn Iterator<Item = Result<Document>> + 'a>;

/// What upstream's `Connection` does, as the receiver and the sender call
/// it (upstream's tests mock the class).
pub trait ConnectionInterface: Send + Sync {
    /// `get($queueNames)`: the next available message, claimed with an
    /// atomic lock.
    ///
    /// The queues are served in FIFO order (sorted by `availableAt`), with
    /// no priority between them.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get(&self, queue_names: Option<&[String]>) -> Result<Option<Document>>;

    /// `send($body, $headers, $delay, $session, $queueName)`: the inserted
    /// id.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn send(&self, message: &Message) -> Result<ObjectId>;

    /// `sendBatch($messages)`: inserts messages with one request per run
    /// of consecutive messages that share the same session.
    ///
    /// The driver splits each request into as many commands as the size
    /// limits of the server require.
    ///
    /// # Errors
    ///
    /// Only what a double of the tests throws.
    fn send_batch(&self, messages: &[(Key, Message)]) -> Result<SentBatch>;

    /// `ack($id)`: whether the document has been deleted.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn ack(&self, id: &str) -> Result<bool>;

    /// `reject($id)`: whether the document has been deleted.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn reject(&self, id: &str) -> Result<bool>;

    /// `keepalive($id, $seconds)`: `seconds` is the minimum duration the
    /// message should be kept alive.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()>;

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn get_message_count(&self) -> Result<i64>;

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn find(&self, id: &str) -> Result<Option<Document>>;

    /// `findAll($limit)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn find_all(&self, limit: Option<i64>) -> Result<FoundDocuments<'_>>;

    /// `setup()`: creates a compound index including the `queueName`,
    /// `availableAt` and `deliveredAt` fields, to speed up the polling
    /// query.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn setup(&self) -> Result<()>;
}

/// The transport configuration of a DSN and its options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    pub database: String,
    pub collection: String,
    pub queue_name: String,
    /// In seconds.
    pub redeliver_timeout: i64,
}

/// The messages of a collection.
pub struct Connection {
    collection: Arc<dyn CollectionInterface>,
    queue_name: String,
    redeliver_timeout: i64,
    clock: Option<Arc<dyn PsrClockInterface>>,
    unique_id: String,
}

/// `new InvalidArgumentException($message)`.
fn invalid(message: impl Into<PhpString>) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

/// An exception of the driver.
fn thrown(e: &MongoException) -> Throwable {
    Arc::new(Thrown::new(
        format!("MongoDB\\Driver\\Exception\\{}", e.class),
        e.message.as_str(),
        e.code,
    ))
}

/// `new TransportException($exception->getMessage(), 0, $exception)`.
#[expect(clippy::needless_pass_by_value, reason = "it is given to map_err()")]
fn transport_exception(e: MongoException) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, e.message.as_str())
        .with_previous(thrown(&e))
        .into_throwable()
}

/// `new UTCDateTime($date)` of microseconds.
const fn utc_date_time(microseconds: i64) -> Bson {
    Bson::DateTime(microseconds.div_euclid(1000))
}

/// A PHP string as a BSON string.
fn utf8<'a>(bytes: &'a [u8], path: &str) -> MongoResult<&'a str> {
    std::str::from_utf8(bytes).map_err(|_| {
        MongoException::new(
            "UnexpectedValueException",
            format!(
                "Detected invalid UTF-8 for field path \"{path}\": {}",
                String::from_utf8_lossy(bytes)
            ),
            0,
        )
    })
}

/// The BSON value of a header.
fn to_bson(value: &Value, path: &str) -> MongoResult<Bson> {
    Ok(match value {
        Value::Null => Bson::Null,
        Value::Bool(v) => Bson::Bool(*v),
        Value::Int(v) => i32::try_from(*v).map_or(Bson::Int64(*v), Bson::Int32),
        Value::Float(v) => Bson::Double(*v),
        Value::String(v) => Bson::from(utf8(v.as_bytes(), path)?),
        Value::Array(v) if v.is_list() => Bson::Array(
            v.iter()
                .map(|(key, value)| to_bson(value, &field_path(path, &key.bytes())))
                .collect::<MongoResult<_>>()?,
        ),
        Value::Array(v) => Bson::Document(to_document(v, path)?),
        Value::Object(v) => Bson::Document(to_document(&v.properties(), path)?),
        Value::Resource(_) => {
            return Err(MongoException::new(
                "UnexpectedValueException",
                format!("Got unsupported type 'resource' for field path \"{path}\""),
                0,
            ));
        }
    })
}

fn field_path(path: &str, name: &[u8]) -> String {
    format!("{path}.{}", String::from_utf8_lossy(name))
}

fn to_document(fields: &PhpArray, path: &str) -> MongoResult<Document> {
    let mut document = Document::new();
    for (key, value) in fields.iter() {
        let name = key.bytes();
        let path = field_path(path, &name);
        document = document.with(utf8(&name, &path)?, to_bson(value, &path)?);
    }
    Ok(document)
}

/// Whether a DSN that `parse_url()` refuses lists several hosts:
/// `{^[^:/?#]++://(?:[^/?#@]*+@)?[^/?#,]*+,}`.
fn lists_several_hosts(dsn: &str) -> bool {
    let Some((_, rest)) = dsn.split_once("://") else {
        return false;
    };
    let hosts = match rest.find(['/', '?', '#', '@']) {
        Some(end) if rest.as_bytes()[end] == b'@' => &rest[end + 1..],
        _ => rest,
    };
    hosts
        .find(['/', '?', '#', ','])
        .is_some_and(|end| hosts.as_bytes()[end] == b',')
}

/// `parseDsn($dsn)`: the DSN without the transport options, the query
/// options and the path.
///
/// URI options are kept in order, including repeated options such as
/// `readPreferenceTags`.
fn parse_dsn(dsn: &str) -> Result<(String, PhpArray, Vec<u8>)> {
    let params = parse_url(dsn.as_bytes()).ok_or_else(|| {
        invalid(format!(
            "The given MongoDB DSN is invalid.{}",
            if lists_several_hosts(dsn) {
                " When it lists several hosts, add the port of the last one too."
            } else {
                ""
            }
        ))
    })?;

    if params.host.unwrap_or_default().is_empty() {
        return Err(invalid(
            "The given MongoDB DSN is invalid: no host specified.",
        ));
    }

    let mut query = PhpArray::new();
    let mut kept: Vec<&[u8]> = Vec::new();
    let raw_query = params.query.as_deref();
    for pair in raw_query.unwrap_or_default().split(|byte| *byte == b'&') {
        if pair.is_empty() {
            continue;
        }

        let eq = pair.iter().position(|byte| *byte == b'=');
        let key = rawurldecode(&pair[..eq.unwrap_or(pair.len())]);
        let value = eq.map_or_else(Vec::new, |eq| rawurldecode(&pair[eq + 1..]));

        if (key == b"database" || key == b"collection") && value.is_empty() {
            return Err(invalid(format!(
                "The \"{}\" DSN option must not be empty.",
                String::from_utf8_lossy(&key)
            )));
        }

        if !OPTIONS.iter().any(|option| option.as_bytes() == key) {
            kept.push(pair);
        }
        query.insert(Key::from(PhpString::from(key)), Value::string(value));
    }

    let uri = raw_query.map_or_else(
        || dsn.to_owned(),
        |raw_query| {
            let mut replacement = Vec::new();
            if !kept.is_empty() {
                replacement.push(b'?');
                replacement.extend(kept.join(&b'&'));
            }
            dsn.replace(
                &format!("?{}", String::from_utf8_lossy(raw_query)),
                &String::from_utf8_lossy(&replacement),
            )
        },
    );

    Ok((uri, query, params.path.unwrap_or_default()))
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\MongoDb\\Transport\\Connection";

    /// `new Connection($collection, $queueName, $redeliverTimeout, $clock)`;
    /// the timeout is in seconds.
    ///
    /// # Errors
    ///
    /// A `RandomException` when the system has no random bytes.
    pub fn new(
        collection: Arc<dyn CollectionInterface>,
        queue_name: &str,
        redeliver_timeout: i64,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Self> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| -> Throwable {
            Arc::new(Thrown::new(
                "Random\\RandomException",
                "Could not gather sufficient random data",
                0,
            ))
        })?;

        Ok(Self {
            collection,
            queue_name: queue_name.to_owned(),
            redeliver_timeout,
            clock,
            unique_id: format!("consumer_{}", String::from_utf8_lossy(&bin2hex(&bytes))),
        })
    }

    /// `fromDsn($dsn, $options, $client, $clock)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN or an option that is not
    /// valid.
    pub fn from_dsn(
        dsn: &str,
        options: &PhpArray,
        client: Option<&dyn ClientInterface>,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Self> {
        let (configuration, uri) = Self::build_configuration(dsn, options)?;

        let (database, collection) = (&configuration.database, &configuration.collection);
        let collection = client.map_or_else(
            || {
                Client::with_options(&uri, ClientOptions::default())
                    .get_collection(database, collection)
            },
            |client| client.get_collection(database, collection),
        );

        Self::new(
            collection,
            &configuration.queue_name,
            configuration.redeliver_timeout,
            clock,
        )
    }

    /// `buildConfiguration($dsn, $options)`: the transport configuration,
    /// and the DSN stripped from the transport-specific query parameters,
    /// ready to be passed to the MongoDB client.
    ///
    /// The database is read from the DSN path, the other settings from the
    /// DSN query string or from the options, the latter taking precedence.
    /// Query parameters that are not transport settings are kept and passed
    /// to the MongoDB driver.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a DSN or an option that is not
    /// valid.
    pub fn build_configuration(dsn: &str, options: &PhpArray) -> Result<(Configuration, String)> {
        if !dsn.starts_with("mongodb://") && !dsn.starts_with("mongodb+srv://") {
            return Err(invalid(
                "The given MongoDB Messenger DSN is invalid. Expecting \"mongodb://\" or \"mongodb+srv://\".",
            ));
        }

        let (uri, query, path) = parse_dsn(dsn)?;

        let invalid_options = options
            .keys()
            .map(|key| String::from_utf8_lossy(&key.bytes()).into_owned())
            .filter(|key| !OPTIONS.contains(&key.as_str()))
            .collect::<Vec<_>>();
        if !invalid_options.is_empty() {
            return Err(invalid(format!(
                "Unknown option found: [{}]. Allowed options are [{}].",
                invalid_options.join(", "),
                OPTIONS.join(", ")
            )));
        }

        let option = |name: &str| options.get(&Key::from(name)).filter(|v| !v.is_null());
        for name in ["database", "collection"] {
            if matches!(option(name), Some(Value::String(value)) if value.as_bytes().is_empty()) {
                return Err(invalid(format!("The \"{name}\" option must not be empty.")));
            }
        }

        let text = |value: &Value| {
            ops::to_string(value)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let setting = |name: &str| option(name).or_else(|| query.get(&Key::from(name)));
        let slashes = path.iter().take_while(|byte| **byte == b'/').count();
        let path = rawurldecode(&path[slashes..]);
        let database = match option("database") {
            Some(database) => text(database),
            None if !path.is_empty() => String::from_utf8_lossy(&path).into_owned(),
            None => setting("database").map_or_else(|| "app".to_owned(), text),
        };
        let redeliver_timeout = setting("redeliver_timeout")
            .cloned()
            .unwrap_or(Value::Int(3600));
        let is_numeric = match &redeliver_timeout {
            Value::Int(_) | Value::Float(_) => true,
            Value::String(value) => numeric::is_numeric(value.as_bytes()),
            _ => false,
        };
        if !is_numeric {
            return Err(invalid(format!(
                "The \"redeliver_timeout\" option must be an integer, \"{}\" given.",
                redeliver_timeout.debug_type()
            )));
        }

        Ok((
            Configuration {
                database,
                collection: setting("collection")
                    .map_or_else(|| "messenger_messages".to_owned(), text),
                queue_name: setting("queue_name").map_or_else(|| "default".to_owned(), text),
                redeliver_timeout: ops::to_int(&redeliver_timeout),
            },
            uri,
        ))
    }

    /// `getUniqueId()`.
    #[must_use]
    pub fn get_unique_id(&self) -> &str {
        &self.unique_id
    }

    /// The clock that the connection was given.
    #[must_use]
    pub const fn get_clock(&self) -> Option<&Arc<dyn PsrClockInterface>> {
        self.clock.as_ref()
    }

    /// `deleteAll()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn delete_all(&self) -> Result<()> {
        self.collection
            .delete_many(Document::new().with("queueName", self.queue_name.as_str()))
            .map(|_| ())
            .map_err(transport_exception)
    }

    /// `now()`, in microseconds.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "microseconds since 1970 fit in an i64"
    )]
    fn now(&self) -> i64 {
        self.clock.as_ref().map_or_else(
            || (clock::microtime() * 1_000_000.0).round() as i64,
            |clock| {
                let now = clock.now();
                now.get_timestamp() * 1_000_000 + i64::from(now.get_microsecond())
            },
        )
    }

    /// Waits for the server with asynchronous signal dispatching
    /// suspended: PHP's engine loses a signal that is raised during a call
    /// that ends by throwing. symfony/console's `pcntl` emulation, the
    /// source of the signals here, does not.
    fn hold_signals<T>(fetch: impl FnOnce() -> Result<T>) -> Result<T> {
        #[cfg(feature = "console")]
        let async_signals = symfony_console::pcntl::pcntl_async_signals(Some(false));

        let fetched = fetch();

        #[cfg(feature = "console")]
        if async_signals {
            symfony_console::pcntl::pcntl_async_signals(Some(true));
            symfony_console::pcntl::pcntl_signal_dispatch()
                .map_err(|e| Arc::new(e.into_thrown()) as Throwable)?;
        }

        fetched
    }

    /// `createAvailableMessagesQuery($queueNames)`.
    fn create_available_messages_query(&self, queue_names: Option<&[String]>) -> Document {
        let queue_names = queue_names.map_or_else(
            || vec![Bson::from(self.queue_name.as_str())],
            |names| names.iter().map(|name| Bson::from(name.as_str())).collect(),
        );
        let now = self.now();
        let redeliver_limit = now.saturating_sub(self.redeliver_timeout.saturating_mul(1_000_000));
        let expired = Document::new().with("$lt", utc_date_time(redeliver_limit));

        Document::new()
            .with(
                "$or",
                vec![
                    Bson::from(Document::new().with("deliveredAt", Bson::Null)),
                    Bson::from(Document::new().with("deliveredAt", expired)),
                ],
            )
            .with(
                "availableAt",
                Document::new().with("$lte", utc_date_time(now)),
            )
            .with("queueName", Document::new().with("$in", queue_names))
    }

    /// `createDocument($now, $body, $headers, $delay, $queueName)`.
    fn create_document(&self, now: i64, message: &Message) -> MongoResult<Document> {
        let available_at = now.saturating_add(message.delay.saturating_mul(1000));
        let queue_name = message.queue_name.as_ref().unwrap_or(&self.queue_name);

        Ok(Document::new()
            .with("body", utf8(message.body.as_bytes(), "body")?)
            .with("headers", to_document(&message.headers, "headers")?)
            .with("queueName", queue_name.as_str())
            .with("createdAt", utc_date_time(now))
            .with("availableAt", utc_date_time(available_at)))
    }

    /// `insertMany()` of messages of one session.
    fn insert(&self, now: i64, request: &[(Key, Message)], ids: &[ObjectId]) -> MongoResult<()> {
        let documents = request
            .iter()
            .zip(ids)
            .map(|((_, message), id)| Ok(self.create_document(now, message)?.with("_id", *id)))
            .collect::<MongoResult<Vec<_>>>()?;
        let session = request
            .first()
            .and_then(|(_, message)| message.session.as_ref());

        self.collection
            .insert_many(documents, false, &write_options(session))
    }

    /// `deleteOne()` of the document of a message.
    fn delete(&self, id: &str) -> Result<bool> {
        ObjectId::parse(id)
            .and_then(|id| {
                self.collection
                    .delete_one(Document::new().with("_id", id), &write_options(None))
            })
            .map(|deleted| 0 < deleted)
            .map_err(transport_exception)
    }
}

/// `getWriteOptions($session)`.
fn write_options(session: Option<&Arc<Session>>) -> WriteOptions {
    WriteOptions {
        write_concern: if session.is_some_and(|session| session.is_in_transaction()) {
            WriteConcern::Default
        } else {
            WriteConcern::Majority
        },
        session: session.cloned(),
    }
}

/// Sets the exceptions of the messages that a failed `insertMany()` did
/// not insert: the exception that stopped it, if any.
fn failures(e: MongoException, exceptions: &mut [Option<Throwable>]) -> Option<Throwable> {
    // a write concern error fails all the documents, as it fails send()
    let has_result = e.class == "BulkWriteException" && !e.has_write_concern_error;
    let (write_errors, inserted) = if has_result {
        (e.write_errors.as_slice(), e.inserted)
    } else {
        (&[][..], 0)
    };

    for error in write_errors {
        let index = usize::try_from(error.index).unwrap_or(usize::MAX);
        if let Some(exception) = exceptions.get_mut(index) {
            let rejected =
                MessengerException::new(ExceptionClass::Transport, error.message.as_str());
            *exception = Some(rejected.into_throwable());
        }
    }

    // unordered inserts go on after a rejected document; the driver sends the documents in order until an error stops it
    let processed = usize::try_from(inserted).unwrap_or_default() + write_errors.len();
    let unsent = exceptions
        .get_mut(processed..)
        .filter(|unsent| !unsent.is_empty())?;
    let exception = transport_exception(e);
    for unsent in unsent {
        unsent.get_or_insert_with(|| Arc::clone(&exception));
    }

    Some(exception)
}

/// `$a === $b`.
fn same_session(a: Option<&Arc<Session>>, b: Option<&Arc<Session>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (a, b) => a.is_none() && b.is_none(),
    }
}

impl ConnectionInterface for Connection {
    fn get(&self, queue_names: Option<&[String]>) -> Result<Option<Document>> {
        if queue_names.is_some_and(<[String]>::is_empty) {
            return Err(invalid("At least one queue name is required."));
        }

        let update_statement = Document::new().with(
            "$set",
            Document::new()
                .with("deliveredTo", self.unique_id.as_str())
                .with("deliveredAt", utc_date_time(self.now())),
        );

        let updated_document = Self::hold_signals(|| {
            self.collection
                .find_one_and_update(
                    self.create_available_messages_query(queue_names),
                    update_statement,
                    Document::new().with("availableAt", 1),
                    &write_options(None),
                )
                .map_err(transport_exception)
        })?;

        // concurrency issue - some other consumer got to this message while we were updating it
        Ok(updated_document.filter(|document| {
            document.get("deliveredTo").and_then(Bson::as_str) == Some(&self.unique_id)
        }))
    }

    fn send(&self, message: &Message) -> Result<ObjectId> {
        self.create_document(self.now(), message)
            .and_then(|document| {
                self.collection
                    .insert_one(document, &write_options(message.session.as_ref()))
            })
            .map_err(transport_exception)
    }

    fn send_batch(&self, messages: &[(Key, Message)]) -> Result<SentBatch> {
        let now = self.now();
        let mut batch = SentBatch::default();
        let requests = messages
            .chunk_by(|(_, a), (_, b)| same_session(a.session.as_ref(), b.session.as_ref()));

        let mut stopped: Option<Throwable> = None;
        for request in requests {
            if let Some(exception) = &stopped {
                let unsent = request
                    .iter()
                    .map(|(key, _)| (key.clone(), Arc::clone(exception)));
                batch.exceptions.extend(unsent);
                continue;
            }

            // generated like the driver does, to know the ids of the documents inserted before a failure
            let ids = request.iter().map(|_| ObjectId::new()).collect::<Vec<_>>();
            let mut exceptions: Vec<Option<Throwable>> = vec![None; request.len()];
            if let Err(e) = self.insert(now, request, &ids) {
                stopped = failures(e, &mut exceptions);
            }

            for (((key, _), id), exception) in request.iter().zip(ids).zip(exceptions) {
                match exception {
                    Some(exception) => batch.exceptions.push((key.clone(), exception)),
                    None => batch.ids.push((key.clone(), id)),
                }
            }
        }

        Ok(batch)
    }

    fn ack(&self, id: &str) -> Result<bool> {
        self.delete(id)
    }

    fn reject(&self, id: &str) -> Result<bool> {
        self.delete(id)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        if let Some(seconds) = seconds
            && self.redeliver_timeout < seconds
        {
            return Err(MessengerException::new(
                ExceptionClass::Transport,
                format!(
                    "MongoDB redeliver_timeout ({}s) cannot be smaller than the keepalive interval ({seconds}s).",
                    self.redeliver_timeout
                ),
            )
            .into_throwable());
        }

        ObjectId::parse(id)
            .and_then(|id| {
                self.collection.update_one(
                    Document::new()
                        .with("_id", id)
                        .with("deliveredTo", self.unique_id.as_str()),
                    Document::new().with(
                        "$set",
                        Document::new().with("deliveredAt", utc_date_time(self.now())),
                    ),
                    &write_options(None),
                )
            })
            .map_err(transport_exception)
    }

    fn get_message_count(&self) -> Result<i64> {
        self.collection
            .count_documents(self.create_available_messages_query(None))
            .map_err(transport_exception)
    }

    fn find(&self, id: &str) -> Result<Option<Document>> {
        ObjectId::parse(id)
            .and_then(|id| self.collection.find_one(Document::new().with("_id", id)))
            .map_err(transport_exception)
    }

    fn find_all(&self, limit: Option<i64>) -> Result<FoundDocuments<'_>> {
        let documents = self
            .collection
            .find(self.create_available_messages_query(None), limit)
            .map_err(transport_exception)?;

        // the driver's exceptions while the cursor is read are not wrapped
        Ok(Box::new(
            documents.map(|document| document.map_err(|e| thrown(&e))),
        ))
    }

    fn setup(&self) -> Result<()> {
        self.collection
            .create_index(
                Document::new()
                    .with("availableAt", 1)
                    .with("queueName", 1)
                    .with("deliveredAt", 1),
                false,
            )
            .map(|_| ())
            .map_err(transport_exception)
    }
}
