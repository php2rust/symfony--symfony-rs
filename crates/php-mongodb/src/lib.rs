//! ext-mongodb's `MongoDB\Driver\Manager`, the part that symfony/lock's
//! `MongoDbStore`, symfony/http-foundation's `MongoDbSessionHandler`,
//! symfony/cache's `MongoDbAdapter` and symfony/mongodb-messenger call:
//! commands, bulk writes, queries and sessions, and the BSON types they use.
//!
//! The port of the extension (`php2rs-ext-mongodb` of
//! php2rust/mongodb--mongo-php-library-rs, on the official Rust driver) does
//! the work: authentication, TLS, `mongodb+srv://` addresses, replica sets
//! and the URI options are its own. Errors are [`MongoException`]s with the
//! extension's classes (`BulkWriteException` with the write errors of the
//! server, `CommandException`, `ConnectionTimeoutException`).
//!
//! Upstream: none

mod client_options;
mod manager;

use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

pub use client_options::{ClientOptions, add_driver_info};
pub use manager::{CommandSubscriber, Cursor, Manager, Session};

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
