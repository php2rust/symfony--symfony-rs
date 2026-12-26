//! ext-mongodb's `MongoDB\Driver\Manager`, the part symfony/lock's
//! `MongoDbStore`, symfony/http-foundation's `MongoDbSessionHandler` and
//! symfony/cache's `MongoDbAdapter` call: commands, bulk writes and queries over MongoDB's
//! wire protocol (`OP_MSG` with BSON documents, MongoDB 3.6 and later),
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
//! sessions and transactions, and the URI and driver options.
//!
//! Upstream: none

use std::fmt;
use std::io::{Read as _, Write as _};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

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
}

impl MongoException {
    fn new(class: &'static str, message: impl Into<String>, code: i64) -> Self {
        Self {
            class,
            message: message.into(),
            code,
            write_errors: Vec::new(),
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
    fn get_manager(&self) -> std::sync::Arc<Manager>;
}

/// `MongoDB\Database`: the getters the Symfony ports call.
pub trait DatabaseInterface: Send + Sync + std::fmt::Debug {
    /// `getManager()`.
    fn get_manager(&self) -> std::sync::Arc<Manager>;

    /// `getDatabaseName()`.
    fn get_database_name(&self) -> String;
}

/// `MongoDB\Collection`: the getters the Symfony ports call.
pub trait CollectionInterface: Send + Sync + std::fmt::Debug {
    /// `getManager()`.
    fn get_manager(&self) -> std::sync::Arc<Manager>;

    /// `getDatabaseName()`.
    fn get_database_name(&self) -> String;

    /// `getCollectionName()`.
    fn get_collection_name(&self) -> String;
}

/// A `MongoDB\Collection` of a [`Manager`].
#[derive(Debug, Clone)]
pub struct Collection {
    manager: std::sync::Arc<Manager>,
    database: String,
    name: String,
}

impl Collection {
    /// `new Collection($manager, $databaseName, $collectionName)`.
    pub fn new(manager: std::sync::Arc<Manager>, database: &str, name: &str) -> Self {
        Self {
            manager,
            database: database.to_owned(),
            name: name.to_owned(),
        }
    }
}

impl CollectionInterface for Collection {
    fn get_manager(&self) -> std::sync::Arc<Manager> {
        std::sync::Arc::clone(&self.manager)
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

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `new MongoDB\Driver\Manager($uri)`.
pub struct Manager {
    uri: String,
    stream: Mutex<Option<TcpStream>>,
    request_id: AtomicI32,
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
    fn run(&self, db: &str, command: Document) -> MongoResult<Document> {
        let command = command.with("$db", db);
        let mut body = vec![0, 0, 0, 0, 0];
        body.extend_from_slice(&command.to_bytes()?);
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
        // flagBits, then a section of kind 0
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
        let reply = self.run(db, command)?;
        if reply.get("ok").and_then(Bson::as_i64) != Some(1) {
            return Err(MongoException::new(
                "CommandException",
                reply
                    .get("errmsg")
                    .and_then(Bson::as_str)
                    .unwrap_or_default(),
                reply.get("code").and_then(Bson::as_i64).unwrap_or_default(),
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
        let reply = self.execute_command(db, command)?;
        let mut documents = Vec::new();
        let mut cursor = reply.get("cursor").and_then(Bson::as_document).cloned();
        let mut batch = "firstBatch";
        while let Some(current) = cursor {
            for item in current
                .get(batch)
                .and_then(Bson::as_array)
                .unwrap_or_default()
            {
                if let Bson::Document(document) = item {
                    documents.push(document.clone());
                }
            }
            let id = current.get("id").and_then(Bson::as_i64).unwrap_or_default();
            let namespace = current.get("ns").and_then(Bson::as_str).unwrap_or_default();
            if id == 0 {
                break;
            }
            let collection = namespace.split_once('.').map_or("", |(_, c)| c);
            let more = self.execute_command(
                db,
                Document::new()
                    .with("getMore", Bson::Int64(id))
                    .with("collection", collection),
            )?;
            cursor = more.get("cursor").and_then(Bson::as_document).cloned();
            batch = "nextBatch";
        }
        Ok(documents)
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
        let (db, collection) = split_namespace(namespace)?;
        if bulk.writes.is_empty() {
            return Err(MongoException::new(
                "InvalidArgumentException",
                "Cannot do an empty bulk write",
                0,
            ));
        }
        let mut offset = 0;
        let mut result = WriteResult::default();
        let mut failure: Option<MongoException> = None;
        for group in bulk.writes.chunk_by(|a, b| {
            matches!(
                (a, b),
                (Write::Insert { .. }, Write::Insert { .. })
                    | (Write::Update { .. }, Write::Update { .. })
                    | (Write::Delete { .. }, Write::Delete { .. })
            )
        }) {
            let mut command = write_command(collection, bulk.ordered, group);
            if write_concern == WriteConcern::Majority {
                command = command.with("writeConcern", Document::new().with("w", "majority"));
            }
            let reply = self.execute_command(db, command)?;
            if let Err(e) = bulk_write_errors(&reply, offset) {
                if bulk.ordered {
                    return Err(e);
                }
                // the first message, and the write errors of every command
                match &mut failure {
                    Some(failure) => failure.write_errors.extend(e.write_errors),
                    None => failure = Some(e),
                }
            }
            let n = reply.get("n").and_then(Bson::as_i64).unwrap_or_default();
            match group[0] {
                Write::Insert { .. } => result.inserted += n,
                Write::Update { .. } => {
                    let upserted = reply
                        .get("upserted")
                        .and_then(Bson::as_array)
                        .map_or(0, <[Bson]>::len);
                    let upserted = i64::try_from(upserted).unwrap_or(i64::MAX);
                    result.upserted += upserted;
                    result.matched += n - upserted;
                    result.modified += reply
                        .get("nModified")
                        .and_then(Bson::as_i64)
                        .unwrap_or_default();
                }
                Write::Delete { .. } => result.deleted += n,
            }
            offset += group.len();
        }
        failure.map_or(Ok(result), Err)
    }
}

/// The command for writes of one kind.
fn write_command(collection: &str, ordered: bool, group: &[Write]) -> Document {
    match group {
        [Write::Insert { .. }, ..] => {
            let documents = group
                .iter()
                .filter_map(|write| match write {
                    Write::Insert { document } => Some(Bson::Document(document.clone())),
                    Write::Update { .. } | Write::Delete { .. } => None,
                })
                .collect::<Vec<_>>();
            Document::new()
                .with("insert", collection)
                .with("ordered", ordered)
                .with("documents", documents)
        }
        [Write::Update { .. }, ..] => {
            let updates = group
                .iter()
                .filter_map(|write| match write {
                    Write::Update {
                        filter,
                        update,
                        multi,
                        upsert,
                    } => Some(Bson::Document(
                        Document::new()
                            .with("q", filter.clone())
                            .with("u", update.clone())
                            .with("multi", *multi)
                            .with("upsert", *upsert),
                    )),
                    Write::Insert { .. } | Write::Delete { .. } => None,
                })
                .collect::<Vec<_>>();
            Document::new()
                .with("update", collection)
                .with("ordered", ordered)
                .with("updates", updates)
        }
        [Write::Delete { .. }, ..] | [] => {
            let deletes = group
                .iter()
                .filter_map(|write| match write {
                    Write::Delete { filter, limit } => Some(Bson::Document(
                        Document::new()
                            .with("q", filter.clone())
                            .with("limit", *limit),
                    )),
                    Write::Insert { .. } | Write::Update { .. } => None,
                })
                .collect::<Vec<_>>();
            Document::new()
                .with("delete", collection)
                .with("ordered", ordered)
                .with("deletes", deletes)
        }
    }
}

/// The `BulkWriteException` of a write reply with errors.
fn bulk_write_errors(reply: &Document, offset: usize) -> MongoResult<()> {
    let offset = i64::try_from(offset).unwrap_or(i64::MAX);
    let write_errors: Vec<WriteError> = reply
        .get("writeErrors")
        .and_then(Bson::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Bson::as_document)
        .map(|error| WriteError {
            index: offset
                + error
                    .get("index")
                    .and_then(Bson::as_i64)
                    .unwrap_or_default(),
            code: error.get("code").and_then(Bson::as_i64).unwrap_or_default(),
            message: error
                .get("errmsg")
                .and_then(Bson::as_str)
                .unwrap_or_default()
                .to_owned(),
        })
        .collect();
    let concern_error = reply.get("writeConcernError").and_then(Bson::as_document);
    if write_errors.is_empty() && concern_error.is_none() {
        return Ok(());
    }
    let message = match (write_errors.first(), concern_error) {
        (Some(error), _) => format!(
            "Bulk write failed due to previous {}: {}",
            "MongoDB\\Driver\\WriteError", error.message
        ),
        (None, Some(error)) => format!(
            "Bulk write failed due to previous {}: {}",
            "MongoDB\\Driver\\WriteConcernError",
            error
                .get("errmsg")
                .and_then(Bson::as_str)
                .unwrap_or_default()
        ),
        (None, None) => String::new(),
    };
    Err(MongoException {
        class: "BulkWriteException",
        message,
        code: write_errors.first().map_or(0, |error| error.code),
        write_errors,
    })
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
