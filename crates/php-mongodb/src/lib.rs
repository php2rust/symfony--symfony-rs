//! ext-mongodb's `MongoDB\Driver\Manager`, the part symfony/lock's
//! `MongoDbStore`, symfony/http-foundation's `MongoDbSessionHandler` and
//! symfony/cache's `MongoDbAdapter` and symfony/mongodb-messenger call:
//! commands, bulk writes, queries and sessions over MongoDB's wire protocol (`OP_MSG` with BSON documents, MongoDB 3.6 and later),
//! and the BSON types they use.
//!
//! As the extension's manager, it connects when it is first used, to the
//! first host of its URI that answers. Errors are [`MongoException`]s with
//! the extension's classes (`BulkWriteException` with the write errors of
//! the server, `CommandException`, `ConnectionTimeoutException`).
//!
//! Not ported: authentication (a URI with a user name is refused),
//! TLS, `mongodb+srv://` URIs, replica set discovery and server selection
//! by read preference (the first host that answers takes every command),
//! retries of a write after a network error, and the URI and driver options.
//!
//! Upstream: none

use std::fmt;
use std::io::{Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `MongoDB\BSON\ObjectId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectId([u8; 12]);

impl ObjectId {
    /// `new ObjectId()`: the time, a random value of the process and a
    /// counter.
    #[must_use]
    pub fn new() -> Self {
        static PROCESS: OnceLock<([u8; 5], AtomicU32)> = OnceLock::new();

        let (random, counter) = PROCESS.get_or_init(|| {
            let mut random = [0; 5];
            let mut counter = [0; 4];
            random_bytes(&mut random);
            random_bytes(&mut counter);
            (random, AtomicU32::new(u32::from_be_bytes(counter)))
        });
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs());
        let counter = counter.fetch_add(1, Ordering::Relaxed);

        let mut id = [0; 12];
        id[..4].copy_from_slice(&seconds.to_be_bytes()[4..]);
        id[4..9].copy_from_slice(random);
        id[9..].copy_from_slice(&counter.to_be_bytes()[1..]);
        Self(id)
    }

    /// `new ObjectId($id)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a text that is not 24 hexadecimal
    /// digits.
    pub fn parse(id: &str) -> MongoResult<Self> {
        let digit = |byte: u8| {
            char::from(byte)
                .to_digit(16)
                .and_then(|d| u8::try_from(d).ok())
        };
        let mut bytes = [0; 12];
        let valid = id.len() == 24
            && bytes
                .iter_mut()
                .zip(id.as_bytes().chunks(2))
                .all(|(byte, pair)| match (digit(pair[0]), digit(pair[1])) {
                    (Some(high), Some(low)) => {
                        *byte = high << 4 | low;
                        true
                    }
                    _ => false,
                });
        if !valid {
            return Err(MongoException::new(
                "InvalidArgumentException",
                format!("Error parsing ObjectId string: {id}"),
                0,
            ));
        }

        Ok(Self(bytes))
    }
}

impl Default for ObjectId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for ObjectId {
    /// `(string) $id`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl From<[u8; 12]> for ObjectId {
    fn from(id: [u8; 12]) -> Self {
        Self(id)
    }
}

impl From<ObjectId> for Bson {
    fn from(id: ObjectId) -> Self {
        Self::ObjectId(id.0)
    }
}

/// Random bytes; the zeros of a system without them are still unique with
/// the time.
fn random_bytes(bytes: &mut [u8]) {
    let _ = getrandom::fill(bytes);
}

/// A BSON value.
#[derive(Debug, Clone, PartialEq)]
pub enum Bson {
    /// A double.
    Double(f64),
    /// A UTF-8 string.
    String(String),
    /// An embedded document.
    Document(Document),
    /// An array.
    Array(Vec<Self>),
    /// Binary data: its subtype and bytes.
    Binary(u8, Vec<u8>),
    /// An `ObjectId`.
    ObjectId([u8; 12]),
    /// A boolean.
    Bool(bool),
    /// `MongoDB\BSON\UTCDateTime`: milliseconds since the Unix epoch.
    DateTime(i64),
    /// `null`.
    Null,
    /// `MongoDB\BSON\Regex`: its pattern and flags.
    Regex(String, String),
    /// A 32-bit integer.
    Int32(i32),
    /// A timestamp.
    Timestamp(u64),
    /// A 64-bit integer.
    Int64(i64),
}

impl Bson {
    /// The value as an integer (`Int32`, `Int64` or `Double`).
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int32(value) => Some(i64::from(*value)),
            Self::Int64(value) => Some(*value),
            #[expect(
                clippy::cast_possible_truncation,
                reason = "server numbers such as `ok` and `code` are whole doubles"
            )]
            Self::Double(value) => Some(*value as i64),
            _ => None,
        }
    }

    /// The value as a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    /// The value as a document.
    pub fn as_document(&self) -> Option<&Document> {
        match self {
            Self::Document(value) => Some(value),
            _ => None,
        }
    }

    /// The value as an array.
    pub fn as_array(&self) -> Option<&[Self]> {
        match self {
            Self::Array(value) => Some(value),
            _ => None,
        }
    }
}

impl From<&str> for Bson {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for Bson {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<i32> for Bson {
    fn from(value: i32) -> Self {
        Self::Int32(value)
    }
}

impl From<i64> for Bson {
    fn from(value: i64) -> Self {
        Self::Int64(value)
    }
}

impl From<bool> for Bson {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<Document> for Bson {
    fn from(value: Document) -> Self {
        Self::Document(value)
    }
}

impl From<Vec<Self>> for Bson {
    fn from(value: Vec<Self>) -> Self {
        Self::Array(value)
    }
}

/// A BSON document: its fields in order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Document(Vec<(String, Bson)>);

impl Document {
    /// An empty document.
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// The document with a field added at the end.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Bson>) -> Self {
        self.0.push((name.to_owned(), value.into()));
        self
    }

    /// The value of a field.
    pub fn get(&self, name: &str) -> Option<&Bson> {
        self.0
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
    }

    /// The fields, in order.
    pub fn fields(&self) -> &[(String, Bson)] {
        &self.0
    }

    /// The document's BSON bytes.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a field name with a NUL byte or a
    /// document over 2 GiB.
    pub fn to_bytes(&self) -> MongoResult<Vec<u8>> {
        let mut out = Vec::new();
        encode_document(self, &mut out)?;
        Ok(out)
    }

    /// Reads a document from BSON bytes.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException` for bytes that are not a BSON document.
    pub fn from_bytes(bytes: &[u8]) -> MongoResult<Self> {
        let mut reader = BsonReader(bytes);
        let document = reader.document().ok_or_else(corrupt)?;
        if !reader.0.is_empty() {
            return Err(corrupt());
        }
        Ok(document)
    }
}

fn corrupt() -> MongoException {
    MongoException::new(
        "UnexpectedValueException",
        "Could not convert BSON document to a PHP variable",
        0,
    )
}

fn cstring(value: &str, out: &mut Vec<u8>) -> MongoResult<()> {
    if value.contains('\0') {
        return Err(MongoException::new(
            "InvalidArgumentException",
            format!(
                "BSON keys cannot contain null bytes. Unexpected null byte after \"{}\".",
                value.split('\0').next().unwrap_or_default()
            ),
            0,
        ));
    }
    out.extend_from_slice(value.as_bytes());
    out.push(0);
    Ok(())
}

fn length_prefixed(out: &mut [u8], start: usize) -> MongoResult<()> {
    let length = i32::try_from(out.len() - start)
        .map_err(|_| MongoException::new("InvalidArgumentException", "Document is too large", 0))?;
    out[start..start + 4].copy_from_slice(&length.to_le_bytes());
    Ok(())
}

fn encode_document(document: &Document, out: &mut Vec<u8>) -> MongoResult<()> {
    let start = out.len();
    out.extend_from_slice(&[0; 4]);
    for (name, value) in &document.0 {
        encode_element(name, value, out)?;
    }
    out.push(0);
    length_prefixed(out, start)
}

fn encode_element(name: &str, value: &Bson, out: &mut Vec<u8>) -> MongoResult<()> {
    let kind: u8 = match value {
        Bson::Double(_) => 0x01,
        Bson::String(_) => 0x02,
        Bson::Document(_) => 0x03,
        Bson::Array(_) => 0x04,
        Bson::Binary(..) => 0x05,
        Bson::ObjectId(_) => 0x07,
        Bson::Bool(_) => 0x08,
        Bson::DateTime(_) => 0x09,
        Bson::Null => 0x0a,
        Bson::Regex(..) => 0x0b,
        Bson::Int32(_) => 0x10,
        Bson::Timestamp(_) => 0x11,
        Bson::Int64(_) => 0x12,
    };
    out.push(kind);
    cstring(name, out)?;
    match value {
        Bson::Double(v) => out.extend_from_slice(&v.to_le_bytes()),
        Bson::String(v) => {
            let start = out.len();
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(v.as_bytes());
            out.push(0);
            let length = i32::try_from(out.len() - start - 4).map_err(|_| {
                MongoException::new("InvalidArgumentException", "String is too large", 0)
            })?;
            out[start..start + 4].copy_from_slice(&length.to_le_bytes());
        }
        Bson::Document(v) => encode_document(v, out)?,
        Bson::Array(items) => {
            let array = Document(
                items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| (index.to_string(), item.clone()))
                    .collect(),
            );
            encode_document(&array, out)?;
        }
        Bson::Binary(subtype, bytes) => {
            let length = i32::try_from(bytes.len()).map_err(|_| {
                MongoException::new("InvalidArgumentException", "Binary is too large", 0)
            })?;
            out.extend_from_slice(&length.to_le_bytes());
            out.push(*subtype);
            out.extend_from_slice(bytes);
        }
        Bson::ObjectId(bytes) => out.extend_from_slice(bytes),
        Bson::Bool(v) => out.push(u8::from(*v)),
        Bson::DateTime(v) | Bson::Int64(v) => out.extend_from_slice(&v.to_le_bytes()),
        Bson::Null => {}
        Bson::Regex(pattern, flags) => {
            cstring(pattern, out)?;
            cstring(flags, out)?;
        }
        Bson::Int32(v) => out.extend_from_slice(&v.to_le_bytes()),
        Bson::Timestamp(v) => out.extend_from_slice(&v.to_le_bytes()),
    }
    Ok(())
}

/// Reads BSON; `None` for bytes that are not BSON.
struct BsonReader<'a>(&'a [u8]);

impl BsonReader<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        if self.0.len() < n {
            return None;
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        let mut out = [0; N];
        out.copy_from_slice(self.take(N)?);
        Some(out)
    }

    fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }

    fn length(&mut self) -> Option<usize> {
        usize::try_from(self.i32()?).ok()
    }

    fn cstring(&mut self) -> Option<String> {
        let end = self.0.iter().position(|&b| b == 0)?;
        let text = String::from_utf8(self.take(end)?.to_vec()).ok()?;
        self.take(1)?;
        Some(text)
    }

    fn document(&mut self) -> Option<Document> {
        let length = self.length()?;
        let body = self.take(length.checked_sub(4)?)?;
        let (last, elements) = body.split_last()?;
        if *last != 0 {
            return None;
        }
        let mut reader = BsonReader(elements);
        let mut fields = Vec::new();
        while !reader.0.is_empty() {
            let kind = reader.take(1)?[0];
            let name = reader.cstring()?;
            fields.push((name, reader.value(kind)?));
        }
        Some(Document(fields))
    }

    fn value(&mut self, kind: u8) -> Option<Bson> {
        Some(match kind {
            0x01 => Bson::Double(f64::from_le_bytes(self.array()?)),
            0x02 => {
                let length = self.length()?;
                let bytes = self.take(length)?;
                let (last, text) = bytes.split_last()?;
                if *last != 0 {
                    return None;
                }
                Bson::String(String::from_utf8(text.to_vec()).ok()?)
            }
            0x03 => Bson::Document(self.document()?),
            0x04 => Bson::Array(self.document()?.0.into_iter().map(|(_, v)| v).collect()),
            0x05 => {
                let length = self.length()?;
                let subtype = self.take(1)?[0];
                Bson::Binary(subtype, self.take(length)?.to_vec())
            }
            0x07 => Bson::ObjectId(self.array()?),
            0x08 => Bson::Bool(self.take(1)?[0] != 0),
            0x09 => Bson::DateTime(i64::from_le_bytes(self.array()?)),
            0x0a => Bson::Null,
            0x0b => Bson::Regex(self.cstring()?, self.cstring()?),
            0x10 => Bson::Int32(self.i32()?),
            0x11 => Bson::Timestamp(u64::from_le_bytes(self.array()?)),
            0x12 => Bson::Int64(i64::from_le_bytes(self.array()?)),
            _ => return None,
        })
    }
}

/// A write error of a `BulkWriteException`
/// (`MongoDB\Driver\WriteError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteError {
    /// `getIndex()`.
    pub index: i64,
    /// `getCode()`.
    pub code: i64,
    /// `getMessage()`.
    pub message: String,
}

/// An exception of the driver (`MongoDB\Driver\Exception\*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MongoException {
    /// The short class name in `MongoDB\Driver\Exception`
    /// (`BulkWriteException`, `CommandException`, ...).
    pub class: &'static str,
    /// `getMessage()`.
    pub message: String,
    /// `getCode()`.
    pub code: i64,
    /// `getWriteResult()->getWriteErrors()` of a `BulkWriteException`.
    pub write_errors: Vec<WriteError>,
    /// `getWriteResult()->getInsertedCount()` of a `BulkWriteException`.
    pub inserted: i64,
    /// Whether `getWriteResult()->getWriteConcernError()` of a
    /// `BulkWriteException` gives an error.
    pub has_write_concern_error: bool,
}

impl MongoException {
    /// An exception of the short class name `class`.
    pub fn new(class: &'static str, message: impl Into<String>, code: i64) -> Self {
        Self {
            class,
            message: message.into(),
            code,
            write_errors: Vec::new(),
            inserted: 0,
            has_write_concern_error: false,
        }
    }

    /// The full class name.
    pub fn class_name(&self) -> String {
        format!("MongoDB\\Driver\\Exception\\{}", self.class)
    }

    /// The parent classes and interfaces, as `instanceof` sees them.
    pub fn parents(&self) -> Vec<String> {
        let parent = match self.class {
            "BulkWriteException" | "CommandException" => {
                &["ServerException", "RuntimeException"][..]
            }
            "ConnectionTimeoutException" => &["ConnectionException", "RuntimeException"][..],
            "AuthenticationException" | "SSLConnectionException" => {
                &["ConnectionException", "RuntimeException"][..]
            }
            _ => &[][..],
        };
        let mut parents: Vec<String> = parent
            .iter()
            .map(|class| format!("MongoDB\\Driver\\Exception\\{class}"))
            .collect();
        parents.push("MongoDB\\Driver\\Exception\\Exception".to_owned());
        parents
    }
}

impl fmt::Display for MongoException {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MongoException {}

/// A result of the driver.
pub type MongoResult<T> = Result<T, MongoException>;

/// A write of a [`BulkWrite`].
#[derive(Debug, Clone, PartialEq)]
enum Write {
    Insert {
        document: Document,
    },
    Update {
        filter: Document,
        update: Document,
        multi: bool,
        upsert: bool,
    },
    Delete {
        filter: Document,
        limit: i32,
    },
}

/// `MongoDB\Driver\BulkWrite`.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkWrite {
    writes: Vec<Write>,
    ordered: bool,
}

impl Default for BulkWrite {
    fn default() -> Self {
        Self::new()
    }
}

impl BulkWrite {
    /// `new BulkWrite()`.
    pub const fn new() -> Self {
        Self {
            writes: Vec::new(),
            ordered: true,
        }
    }

    /// `new BulkWrite(['ordered' => false])`: a write that fails does not
    /// stop the next ones.
    pub const fn unordered() -> Self {
        Self {
            writes: Vec::new(),
            ordered: false,
        }
    }

    /// `insert($document)`.
    pub fn insert(&mut self, document: Document) {
        self.writes.push(Write::Insert { document });
    }

    /// `update($filter, $newObj, ['upsert' => $upsert])`.
    pub fn update(&mut self, filter: Document, update: Document, upsert: bool) {
        self.writes.push(Write::Update {
            filter,
            update,
            multi: false,
            upsert,
        });
    }

    /// `update($filter, $newObj, ['multi' => true])`: updates every
    /// document that matches.
    pub fn update_many(&mut self, filter: Document, update: Document) {
        self.writes.push(Write::Update {
            filter,
            update,
            multi: true,
            upsert: false,
        });
    }

    /// `delete($filter, ['limit' => $limit ? 1 : 0])`.
    pub fn delete(&mut self, filter: Document, limit: bool) {
        self.writes.push(Write::Delete {
            filter,
            limit: i32::from(limit),
        });
    }
}

impl Write {
    const fn command_name(&self) -> &'static str {
        match self {
            Self::Insert { .. } => "insert",
            Self::Update { .. } => "update",
            Self::Delete { .. } => "delete",
        }
    }

    /// The field of the command that has the writes.
    const fn payload_name(&self) -> &'static str {
        match self {
            Self::Insert { .. } => "documents",
            Self::Update { .. } => "updates",
            Self::Delete { .. } => "deletes",
        }
    }

    /// The document of the write in the command.
    fn to_bytes(&self) -> MongoResult<Vec<u8>> {
        match self {
            Self::Insert { document } => document.to_bytes(),
            Self::Update {
                filter,
                update,
                multi,
                upsert,
            } => Document::new()
                .with("q", filter.clone())
                .with("u", update.clone())
                .with("multi", *multi)
                .with("upsert", *upsert)
                .to_bytes(),
            Self::Delete { filter, limit } => Document::new()
                .with("q", filter.clone())
                .with("limit", *limit)
                .to_bytes(),
        }
    }
}

/// `MongoDB\Driver\WriteResult`: the counts of a bulk write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WriteResult {
    /// `getInsertedCount()`.
    pub inserted: i64,
    /// `getMatchedCount()`.
    pub matched: i64,
    /// `getModifiedCount()`.
    pub modified: i64,
    /// `getUpsertedCount()`.
    pub upserted: i64,
    /// `getDeletedCount()`.
    pub deleted: i64,
}

impl WriteResult {
    /// Adds the counts of the reply to writes like `write`.
    fn merge(&mut self, write: &Write, reply: &Document) {
        let n = integer(reply, "n");
        match write {
            Write::Insert { .. } => self.inserted += n,
            Write::Update { .. } => {
                let upserted = reply
                    .get("upserted")
                    .and_then(Bson::as_array)
                    .map_or(0, <[Bson]>::len);
                let upserted = i64::try_from(upserted).unwrap_or(i64::MAX);
                self.upserted += upserted;
                self.matched += n - upserted;
                self.modified += integer(reply, "nModified");
            }
            Write::Delete { .. } => self.deleted += n,
        }
    }
}

/// `MongoDB\Driver\WriteConcern`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteConcern {
    /// The server's default.
    Default,
    /// `new WriteConcern(WriteConcern::MAJORITY)`.
    Majority,
}

// mongodb/mongodb's classes, as their users mock them.

/// `MongoDB\Client`: the getter the Symfony ports call.
pub trait ClientInterface: Send + Sync + std::fmt::Debug {
    /// `getManager()`.
    fn get_manager(&self) -> Arc<Manager>;
}

/// `MongoDB\Database`: the getters the Symfony ports call.
pub trait DatabaseInterface: Send + Sync + std::fmt::Debug {
    /// `getManager()`.
    fn get_manager(&self) -> Arc<Manager>;

    /// `getDatabaseName()`.
    fn get_database_name(&self) -> String;
}

/// `MongoDB\Collection`: the getters the Symfony ports call.
pub trait CollectionInterface: Send + Sync + std::fmt::Debug {
    /// `getManager()`.
    fn get_manager(&self) -> Arc<Manager>;

    /// `getDatabaseName()`.
    fn get_database_name(&self) -> String;

    /// `getCollectionName()`.
    fn get_collection_name(&self) -> String;
}

/// A `MongoDB\Collection` of a [`Manager`].
#[derive(Debug, Clone)]
pub struct Collection {
    manager: Arc<Manager>,
    database: String,
    name: String,
}

impl Collection {
    /// `new Collection($manager, $databaseName, $collectionName)`.
    pub fn new(manager: Arc<Manager>, database: &str, name: &str) -> Self {
        Self {
            manager,
            database: database.to_owned(),
            name: name.to_owned(),
        }
    }
}

impl CollectionInterface for Collection {
    fn get_manager(&self) -> Arc<Manager> {
        Arc::clone(&self.manager)
    }

    fn get_database_name(&self) -> String {
        self.database.clone()
    }

    fn get_collection_name(&self) -> String {
        self.name.clone()
    }
}

const OP_MSG: i32 = 2013;
const DEFAULT_PORT: u16 = 27017;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const SOCKET_TIMEOUT: Duration = Duration::from_secs(300);
/// `maxBsonObjectSize` of every server, and what a command adds to it.
const MAX_DOCUMENT_SIZE: usize = 16 * 1024 * 1024;
const DOCUMENT_ALLOWANCE: usize = 16 * 1024;
/// `maxMessageSizeBytes` and `maxWriteBatchSize` of every server.
const MAX_MESSAGE_SIZE: usize = 48_000_000;
const MAX_BATCH_DOCUMENTS: usize = 100_000;
/// The longest message of a `bson_error_t`.
const MAX_ERROR_LENGTH: usize = 502;
const EXCEEDED_TIME_LIMIT: i64 = 50;
/// `MONGOC_ERROR_TRANSACTION_INVALID_STATE` and `MONGOC_ERROR_BSON_INVALID`.
const TRANSACTION_INVALID_STATE: i64 = 53;
const BSON_INVALID: i64 = 18;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `new MongoDB\Driver\Manager($uri)`.
pub struct Manager {
    uri: String,
    stream: Mutex<Option<TcpStream>>,
    request_id: AtomicI32,
    subscribers: Mutex<Vec<Arc<dyn CommandSubscriber>>>,
}

impl fmt::Debug for Manager {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // the URI may hold credentials
        f.debug_struct("Manager").finish_non_exhaustive()
    }
}

impl Default for Manager {
    /// `new Manager()`: `mongodb://127.0.0.1/`.
    fn default() -> Self {
        Self::new("mongodb://127.0.0.1/")
    }
}

impl Manager {
    /// `new Manager($uri)`; it connects on the first command.
    pub fn new(uri: &str) -> Self {
        Self {
            uri: uri.to_owned(),
            stream: Mutex::new(None),
            request_id: AtomicI32::new(1),
            subscribers: Mutex::new(Vec::new()),
        }
    }

    /// The hosts of the URI, `host:port`.
    fn hosts(&self) -> MongoResult<Vec<String>> {
        let invalid = |reason: &str| {
            MongoException::new(
                "InvalidArgumentException",
                format!("Failed to parse MongoDB URI: {reason}"),
                0,
            )
        };
        let Some(rest) = self.uri.strip_prefix("mongodb://") else {
            return Err(invalid("only mongodb:// URIs are supported here"));
        };
        let authority = rest.split(['/', '?']).next().unwrap_or_default();
        if authority.contains('@') {
            return Err(MongoException::new(
                "AuthenticationException",
                "Authentication is not supported by this driver",
                11,
            ));
        }
        let hosts: Vec<String> = authority
            .split(',')
            .filter(|host| !host.is_empty())
            .map(|host| {
                // a host without a port: a name, IPv4 or a bracketed IPv6
                let has_port = if host.starts_with('[') {
                    !host.ends_with(']')
                } else {
                    host.contains(':')
                };
                if has_port {
                    host.to_owned()
                } else {
                    format!("{host}:{DEFAULT_PORT}")
                }
            })
            .collect();
        if hosts.is_empty() {
            return Err(invalid("the URI has no host"));
        }
        Ok(hosts)
    }

    /// The open connection, or a new one to the first host that answers.
    fn connection(&self) -> MongoResult<MutexGuard<'_, Option<TcpStream>>> {
        let mut guard = lock(&self.stream);
        if guard.is_some() {
            return Ok(guard);
        }
        let hosts = self.hosts()?;
        for host in &hosts {
            let Ok(addresses) = host.to_socket_addrs() else {
                continue;
            };
            for address in addresses {
                if let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
                    let _ = stream.set_read_timeout(Some(SOCKET_TIMEOUT));
                    let _ = stream.set_nodelay(true);
                    *guard = Some(stream);
                    return Ok(guard);
                }
            }
        }
        Err(MongoException::new(
            "ConnectionTimeoutException",
            format!(
                "No suitable servers found (`serverSelectionTryOnce` set): [connection refused calling hello on '{}']",
                hosts.join(",")
            ),
            13053,
        ))
    }

    /// Runs a command on a database: the server's reply, `ok` or not.
    fn send(
        &self,
        db: &str,
        command: Document,
        session: Option<&Session>,
        payload: Option<&Payload<'_>>,
    ) -> MongoResult<Document> {
        let name = command
            .fields()
            .first()
            .map_or_else(String::new, |(name, _)| name.clone());
        let command = match session {
            Some(session) => session.add_to(command),
            None => command,
        };
        let subscribers = lock(&self.subscribers).clone();
        for subscriber in &subscribers {
            subscriber.command_started(&name);
        }
        let reply = self.run(&command.with("$db", db), payload);
        let succeeded = reply.as_ref().is_ok_and(|reply| check(reply).is_ok());
        for subscriber in &subscribers {
            if succeeded {
                subscriber.command_succeeded(&name);
            } else {
                subscriber.command_failed(&name);
            }
        }
        reply
    }

    fn run(&self, command: &Document, payload: Option<&Payload<'_>>) -> MongoResult<Document> {
        // flagBits, then a section of kind 0
        let mut body = vec![0, 0, 0, 0, 0];
        body.extend_from_slice(&command.to_bytes()?);
        if let Some(payload) = payload {
            payload.write(&mut body)?;
        }
        let request_id = self.request_id.fetch_add(1, Ordering::SeqCst);

        let mut guard = self.connection()?;
        let Some(stream) = guard.as_mut() else {
            return Err(lost());
        };
        let reply = exchange(stream, request_id, &body);
        if reply.is_err() {
            *guard = None;
        }
        drop(guard);
        let reply = reply.map_err(|_| lost())?;
        if reply.len() < 5 || reply[4] != 0 {
            return Err(corrupt());
        }
        Document::from_bytes(&reply[5..])
    }

    /// `selectServer()->executeCommand($db, new Command($command))`: the
    /// reply.
    ///
    /// # Errors
    ///
    /// `CommandException` for a reply that is not `ok`, and the errors of
    /// the connection.
    pub fn execute_command(&self, db: &str, command: Document) -> MongoResult<Document> {
        self.execute_command_in(db, command, None)
    }

    /// `executeCommand($db, new Command($command), ['session' => $session])`.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    pub fn execute_command_in(
        &self,
        db: &str,
        command: Document,
        session: Option<&Session>,
    ) -> MongoResult<Document> {
        let reply = self.send(db, command, session, None)?;
        check(&reply)?;
        Ok(reply)
    }

    /// `executeWriteCommand($db, new Command($command))`: an error of the
    /// write concern is thrown too.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    pub fn execute_write_command(&self, db: &str, command: Document) -> MongoResult<Document> {
        let reply = self.execute_command(db, command)?;
        if let Some(error) = reply.get("writeConcernError").and_then(Bson::as_document) {
            return Err(MongoException::new(
                "CommandException",
                format!("Write Concern error: {}", text(error, "errmsg")),
                integer(error, "code"),
            ));
        }
        Ok(reply)
    }

    /// `executeReadCommand($db, new Command($command))` for a command that
    /// returns a cursor (`listIndexes`, `find`): every document of the
    /// cursor.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    pub fn execute_read_command(&self, db: &str, command: Document) -> MongoResult<Vec<Document>> {
        let mut batches = Batches::new(self, db, command)?;
        std::iter::from_fn(|| batches.next(self)).collect()
    }

    /// `executeReadCommand($db, new Command($command))` for a command that
    /// returns a cursor: the cursor, which reads its documents in batches.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    pub fn cursor(self: &Arc<Self>, db: &str, command: Document) -> MongoResult<Cursor> {
        Ok(Cursor {
            batches: Batches::new(self, db, command)?,
            manager: Arc::clone(self),
        })
    }

    /// `executeQuery($namespace, new Query($filter, ['limit' => $limit,
    /// 'projection' => $projection]))`, read on the primary: the documents.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`]; `InvalidArgumentException`
    /// for a namespace without a `.`.
    pub fn execute_query(
        &self,
        namespace: &str,
        filter: Document,
        limit: Option<i64>,
        projection: Option<Document>,
    ) -> MongoResult<Vec<Document>> {
        let (db, collection) = split_namespace(namespace)?;
        let mut command = Document::new()
            .with("find", collection)
            .with("filter", filter);
        if let Some(limit) = limit {
            command = command.with("limit", Bson::Int64(limit));
            if limit == 1 {
                command = command.with("singleBatch", true);
            }
        }
        if let Some(projection) = projection {
            command = command.with("projection", projection);
        }
        self.execute_read_command(db, command)
    }

    /// `executeBulkWrite($namespace, $bulk, ['writeConcern' => ...])`.
    ///
    /// # Errors
    ///
    /// `BulkWriteException` with the server's write errors (or its write
    /// concern error), and the errors of the connection.
    pub fn execute_bulk_write(
        &self,
        namespace: &str,
        bulk: &BulkWrite,
        write_concern: WriteConcern,
    ) -> MongoResult<WriteResult> {
        self.execute_bulk_write_in(namespace, bulk, write_concern, None)
    }

    /// `executeBulkWrite($namespace, $bulk, ['writeConcern' => ...,
    /// 'session' => ...])`.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_bulk_write`].
    pub fn execute_bulk_write_in(
        &self,
        namespace: &str,
        bulk: &BulkWrite,
        write_concern: WriteConcern,
        session: Option<&Session>,
    ) -> MongoResult<WriteResult> {
        let (db, collection) = split_namespace(namespace)?;
        if bulk.writes.is_empty() {
            return Err(MongoException::new(
                "InvalidArgumentException",
                "Cannot do an empty bulk write",
                0,
            ));
        }
        // an exception of the server selection is thrown as it is
        drop(self.connection()?);

        let mut offset = 0;
        let mut result = WriteResult::default();
        let mut failure = Failure::default();
        for group in bulk.writes.chunk_by(|a, b| {
            matches!(
                (a, b),
                (Write::Insert { .. }, Write::Insert { .. })
                    | (Write::Update { .. }, Write::Update { .. })
                    | (Write::Delete { .. }, Write::Delete { .. })
            )
        }) {
            let mut command = Document::new()
                .with(group[0].command_name(), collection)
                .with("ordered", bulk.ordered);
            if write_concern == WriteConcern::Majority {
                command = command.with("writeConcern", Document::new().with("w", "majority"));
            }
            let documents = group
                .iter()
                .map(Write::to_bytes)
                .collect::<MongoResult<Vec<_>>>()?;

            for batch in batches(&documents) {
                let Some(batch) = batch else {
                    failure.error = Some(too_large(offset, &documents));
                    break;
                };
                let payload = Payload {
                    identifier: group[0].payload_name(),
                    documents: batch,
                };
                let lost = match self.send(db, command.clone(), session, Some(&payload)) {
                    Ok(reply) => {
                        result.merge(&group[0], &reply);
                        failure.merge(&reply, offset);
                        false
                    }
                    Err(e) => {
                        failure.error = Some(e);
                        true
                    }
                };
                offset += batch.len();
                if lost || (bulk.ordered && failure.failed()) {
                    return Err(failure.into_exception(&result));
                }
            }
            if bulk.ordered && failure.failed() {
                break;
            }
        }
        if failure.failed() {
            return Err(failure.into_exception(&result));
        }
        Ok(result)
    }

    /// `startSession()`.
    pub fn start_session(self: &Arc<Self>) -> Session {
        let mut id = [0; 16];
        random_bytes(&mut id);
        // a UUID, version 4
        id[6] = id[6] & 0x0f | 0x40;
        id[8] = id[8] & 0x3f | 0x80;
        Session {
            manager: Arc::clone(self),
            id,
            transaction: Mutex::new(Transaction::default()),
        }
    }

    /// `addSubscriber($subscriber)`.
    pub fn add_subscriber(&self, subscriber: Arc<dyn CommandSubscriber>) {
        lock(&self.subscribers).push(subscriber);
    }

    /// `removeSubscriber($subscriber)`.
    pub fn remove_subscriber(&self, subscriber: &Arc<dyn CommandSubscriber>) {
        lock(&self.subscribers).retain(|known| !Arc::ptr_eq(known, subscriber));
    }
}

/// `MongoDB\Driver\Monitoring\CommandSubscriber`: it is told the name of
/// each command.
pub trait CommandSubscriber: Send + Sync {
    /// `commandStarted($event)`.
    fn command_started(&self, command_name: &str);

    /// `commandSucceeded($event)`.
    fn command_succeeded(&self, _command_name: &str) {}

    /// `commandFailed($event)`.
    fn command_failed(&self, _command_name: &str) {}
}

/// The transaction of a [`Session`].
#[derive(Debug, Clone, Copy, Default)]
struct Transaction {
    number: i64,
    state: TransactionState,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum TransactionState {
    #[default]
    None,
    /// Started, before its first command.
    Starting,
    InProgress,
}

/// `MongoDB\Driver\Session`.
pub struct Session {
    manager: Arc<Manager>,
    id: [u8; 16],
    transaction: Mutex<Transaction>,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

impl Session {
    /// `isInTransaction()`.
    pub fn is_in_transaction(&self) -> bool {
        lock(&self.transaction).state != TransactionState::None
    }

    /// `startTransaction()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when a transaction is in progress.
    pub fn start_transaction(&self) -> MongoResult<()> {
        let mut transaction = lock(&self.transaction);
        if transaction.state != TransactionState::None {
            return Err(MongoException::new(
                "RuntimeException",
                "Transaction already in progress",
                TRANSACTION_INVALID_STATE,
            ));
        }
        *transaction = Transaction {
            number: transaction.number + 1,
            state: TransactionState::Starting,
        };
        Ok(())
    }

    /// `commitTransaction()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` without a transaction, and the errors of
    /// [`Manager::execute_command`].
    pub fn commit_transaction(&self) -> MongoResult<()> {
        self.end_transaction("commitTransaction")
    }

    /// `abortTransaction()`; the server ends a transaction itself when the
    /// command does not reach it.
    ///
    /// # Errors
    ///
    /// `RuntimeException` without a transaction.
    pub fn abort_transaction(&self) -> MongoResult<()> {
        match self.end_transaction("abortTransaction") {
            Err(e) if e.code == TRANSACTION_INVALID_STATE => Err(e),
            _ => Ok(()),
        }
    }

    fn end_transaction(&self, command_name: &str) -> MongoResult<()> {
        let state = lock(&self.transaction).state;
        let ended = match state {
            TransactionState::None => {
                return Err(MongoException::new(
                    "RuntimeException",
                    "No transaction started",
                    TRANSACTION_INVALID_STATE,
                ));
            }
            // the server does not know of it
            TransactionState::Starting => Ok(()),
            TransactionState::InProgress => self
                .manager
                .execute_command_in("admin", Document::new().with(command_name, 1), Some(self))
                .map(|_| ()),
        };
        lock(&self.transaction).state = TransactionState::None;
        ended
    }

    /// The command as a part of the session, and of its transaction.
    fn add_to(&self, command: Document) -> Document {
        let command = command.with(
            "lsid",
            Document::new().with("id", Bson::Binary(4, self.id.to_vec())),
        );
        let mut transaction = lock(&self.transaction);
        let starts = match transaction.state {
            TransactionState::None => return command,
            TransactionState::Starting => true,
            TransactionState::InProgress => false,
        };
        transaction.state = TransactionState::InProgress;
        let command = command
            .with("txnNumber", Bson::Int64(transaction.number))
            .with("autocommit", false);
        if starts {
            command.with("startTransaction", true)
        } else {
            command
        }
    }
}

/// The documents of a command that a message has after the command.
struct Payload<'a> {
    identifier: &'static str,
    documents: &'a [Vec<u8>],
}

impl Payload<'_> {
    /// Adds the section of kind 1 to a message.
    fn write(&self, out: &mut Vec<u8>) -> MongoResult<()> {
        out.push(1);
        let start = out.len();
        out.extend_from_slice(&[0; 4]);
        cstring(self.identifier, out)?;
        for document in self.documents {
            out.extend_from_slice(document);
        }
        length_prefixed(out, start)
    }
}

/// The documents of each message: at most [`MAX_BATCH_DOCUMENTS`], and
/// [`MAX_MESSAGE_SIZE`] together. `None` when the next document is larger
/// than the server takes.
fn batches(documents: &[Vec<u8>]) -> impl Iterator<Item = Option<&[Vec<u8>]>> {
    let mut rest = documents;
    std::iter::from_fn(move || {
        let mut size = 0;
        let count = rest
            .iter()
            .take(MAX_BATCH_DOCUMENTS)
            .take_while(|document| {
                size += document.len();
                document.len() <= MAX_DOCUMENT_SIZE + DOCUMENT_ALLOWANCE
                    && size <= MAX_MESSAGE_SIZE - DOCUMENT_ALLOWANCE
            })
            .count();
        if rest.is_empty() {
            return None;
        }
        let (batch, next) = rest.split_at(count);
        rest = next;
        Some((0 < count).then_some(batch))
    })
}

/// The error of the document `index`, the first of `documents` that is too
/// large.
fn too_large(index: usize, documents: &[Vec<u8>]) -> MongoException {
    let length = documents
        .iter()
        .map(Vec::len)
        .find(|length| MAX_DOCUMENT_SIZE + DOCUMENT_ALLOWANCE < *length)
        .unwrap_or_default();
    MongoException::new(
        "RuntimeException",
        format!(
            "Document {index} is too large for the cluster. Document is {length} bytes, max is {MAX_DOCUMENT_SIZE}."
        ),
        BSON_INVALID,
    )
}

/// What went wrong during a bulk write.
#[derive(Default)]
struct Failure {
    write_errors: Vec<WriteError>,
    write_concern_errors: Vec<(i64, String)>,
    /// The error of a command as a whole.
    error: Option<MongoException>,
}

impl Failure {
    const fn failed(&self) -> bool {
        !self.write_errors.is_empty()
            || !self.write_concern_errors.is_empty()
            || self.error.is_some()
    }

    /// Adds the errors of a reply to the documents from `offset` on.
    fn merge(&mut self, reply: &Document, offset: usize) {
        if let Err(e) = check(reply) {
            self.error = Some(e);
        }
        let offset = i64::try_from(offset).unwrap_or(i64::MAX);
        let errors = reply
            .get("writeErrors")
            .and_then(Bson::as_array)
            .unwrap_or_default();
        self.write_errors
            .extend(
                errors
                    .iter()
                    .filter_map(Bson::as_document)
                    .map(|error| WriteError {
                        index: offset + integer(error, "index"),
                        code: integer(error, "code"),
                        message: text(error, "errmsg").to_owned(),
                    }),
            );
        if let Some(error) = reply.get("writeConcernError").and_then(Bson::as_document) {
            self.write_concern_errors
                .push((integer(error, "code"), text(error, "errmsg").to_owned()));
        }
    }

    /// The `BulkWriteException`. An error that is not the server's has its
    /// class in the message.
    fn into_exception(self, result: &WriteResult) -> MongoException {
        let write_errors = self
            .write_errors
            .iter()
            .map(|error| (error.code, error.message.as_str()))
            .collect::<Vec<_>>();
        let concern_errors = self
            .write_concern_errors
            .iter()
            .map(|(code, message)| (*code, message.as_str()))
            .collect::<Vec<_>>();
        let (code, message) = compound_error("write", &write_errors)
            .or_else(|| {
                self.error.as_ref().map(|error| {
                    if error.class == "CommandException" {
                        return (error.code, error.message.clone());
                    }
                    (
                        0,
                        format!(
                            "Bulk write failed due to previous MongoDB\\Driver\\Exception\\{}: {}",
                            error.class, error.message
                        ),
                    )
                })
            })
            .or_else(|| compound_error("write concern", &concern_errors))
            .unwrap_or_default();

        MongoException {
            class: "BulkWriteException",
            message,
            code,
            write_errors: self.write_errors,
            inserted: result.inserted,
            has_write_concern_error: !self.write_concern_errors.is_empty(),
        }
    }
}

/// The driver's one error for the errors of a reply: the first code, and
/// every message.
fn compound_error(kind: &str, errors: &[(i64, &str)]) -> Option<(i64, String)> {
    let code = errors
        .iter()
        .map(|(code, _)| *code)
        .find(|code| *code != 0)?;
    let mut message = match errors {
        [(_, message)] => (*message).to_owned(),
        errors => format!(
            "Multiple {kind} errors: {}",
            errors
                .iter()
                .map(|(_, message)| format!("\"{message}\""))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    };
    message.truncate(message.floor_char_boundary(MAX_ERROR_LENGTH));
    Some((code, message))
}

fn integer(document: &Document, name: &str) -> i64 {
    document
        .get(name)
        .and_then(Bson::as_i64)
        .unwrap_or_default()
}

fn text<'a>(document: &'a Document, name: &str) -> &'a str {
    document
        .get(name)
        .and_then(Bson::as_str)
        .unwrap_or_default()
}

/// The `CommandException` of a reply that is not `ok`.
fn check(reply: &Document) -> MongoResult<()> {
    if integer(reply, "ok") == 1 {
        return Ok(());
    }
    let code = integer(reply, "code");
    Err(MongoException::new(
        if code == EXCEEDED_TIME_LIMIT {
            "ExecutionTimeoutException"
        } else {
            "CommandException"
        },
        text(reply, "errmsg"),
        code,
    ))
}

/// The documents of a reply, read in batches.
#[derive(Debug)]
struct Batches {
    db: String,
    collection: String,
    /// The server's cursor, `0` when it has no more documents.
    id: i64,
    documents: std::vec::IntoIter<Document>,
}

impl Batches {
    fn new(manager: &Manager, db: &str, command: Document) -> MongoResult<Self> {
        let reply = manager.execute_command(db, command)?;
        let mut batches = Self {
            db: db.to_owned(),
            collection: String::new(),
            id: 0,
            documents: Vec::new().into_iter(),
        };
        batches.read(&reply, "firstBatch");
        Ok(batches)
    }

    /// Takes the documents of a reply.
    fn read(&mut self, reply: &Document, batch: &str) {
        let cursor = reply.get("cursor").and_then(Bson::as_document);
        self.id = cursor.map_or(0, |cursor| integer(cursor, "id"));
        cursor
            .and_then(|cursor| text(cursor, "ns").split_once('.'))
            .map_or("", |(_, collection)| collection)
            .clone_into(&mut self.collection);
        self.documents = cursor
            .and_then(|cursor| cursor.get(batch))
            .and_then(Bson::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Bson::as_document)
            .cloned()
            .collect::<Vec<_>>()
            .into_iter();
    }

    fn next(&mut self, manager: &Manager) -> Option<MongoResult<Document>> {
        loop {
            if let Some(document) = self.documents.next() {
                return Some(Ok(document));
            }
            if self.id == 0 {
                return None;
            }
            let command = Document::new()
                .with("getMore", Bson::Int64(self.id))
                .with("collection", self.collection.as_str());
            match manager.execute_command(&self.db, command) {
                Ok(reply) => self.read(&reply, "nextBatch"),
                Err(e) => {
                    self.id = 0;
                    return Some(Err(e));
                }
            }
        }
    }
}

/// `MongoDB\Driver\Cursor`: the documents of a reply, read in batches.
#[derive(Debug)]
pub struct Cursor {
    manager: Arc<Manager>,
    batches: Batches,
}

impl Iterator for Cursor {
    type Item = MongoResult<Document>;

    fn next(&mut self) -> Option<Self::Item> {
        self.batches.next(&self.manager)
    }
}

impl Drop for Cursor {
    fn drop(&mut self) {
        if self.batches.id != 0 {
            let command = Document::new()
                .with("killCursors", self.batches.collection.as_str())
                .with("cursors", vec![Bson::Int64(self.batches.id)]);
            let _ = self.manager.execute_command(&self.batches.db, command);
        }
    }
}

fn lost() -> MongoException {
    MongoException::new(
        "ConnectionTimeoutException",
        "Failed to send or read a message on the connection to the server",
        13053,
    )
}

/// `database.collection`.
fn split_namespace(namespace: &str) -> MongoResult<(&str, &str)> {
    namespace.split_once('.').ok_or_else(|| {
        MongoException::new(
            "InvalidArgumentException",
            format!("Invalid namespace provided: {namespace}"),
            0,
        )
    })
}

/// Sends an `OP_MSG` and reads the reply to it: its body after the
/// header.
fn exchange(stream: &mut TcpStream, request_id: i32, body: &[u8]) -> std::io::Result<Vec<u8>> {
    let length = i32::try_from(16 + body.len()).map_err(|_| std::io::ErrorKind::InvalidInput)?;
    let mut message = Vec::with_capacity(16 + body.len());
    message.extend_from_slice(&length.to_le_bytes());
    message.extend_from_slice(&request_id.to_le_bytes());
    message.extend_from_slice(&0_i32.to_le_bytes());
    message.extend_from_slice(&OP_MSG.to_le_bytes());
    message.extend_from_slice(body);
    stream.write_all(&message)?;
    loop {
        let mut header = [0; 16];
        stream.read_exact(&mut header)?;
        let word =
            |i: usize| i32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);
        let length = usize::try_from(word(0))
            .ok()
            .and_then(|length| length.checked_sub(16))
            .ok_or(std::io::ErrorKind::InvalidData)?;
        let mut reply = vec![0; length];
        stream.read_exact(&mut reply)?;
        if word(8) == request_id {
            if word(12) != OP_MSG {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            return Ok(reply);
        }
    }
}
