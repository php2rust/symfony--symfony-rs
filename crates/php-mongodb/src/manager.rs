//! `MongoDB\Driver\Manager`, `Session` and `Cursor` over the port of the
//! extension, which takes and gives BSON as PHP values.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value, php_array};
use php2rs_ext_mongodb::bson::Document as DriverDocument;
use php2rs_ext_mongodb::driver::monitoring::{
    CommandFailedEvent, CommandStartedEvent, CommandSubscriber as DriverSubscriber,
    CommandSucceededEvent, Subscriber,
};
use php2rs_ext_mongodb::driver::{self, Command, Query};

use crate::{
    BulkWrite, Document, MongoException, MongoResult, Write, WriteConcern, WriteError, WriteResult,
};

/// The short names of the extension's exception classes.
const CLASSES: [&str; 14] = [
    "AuthenticationException",
    "BulkWriteException",
    "CommandException",
    "ConnectionException",
    "ConnectionTimeoutException",
    "EncryptionException",
    "ExecutionTimeoutException",
    "InvalidArgumentException",
    "LogicException",
    "RuntimeException",
    "SSLConnectionException",
    "ServerException",
    "UnexpectedValueException",
    "WriteException",
];

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs a call of the driver, which waits for the server. The driver
/// cannot wait on a thread of an async runtime, so another thread does.
fn call<T: Send>(run: impl FnOnce() -> Result<T, Thrown> + Send) -> MongoResult<T> {
    let result = if tokio::runtime::Handle::try_current().is_ok() {
        let joined = std::thread::scope(|scope| scope.spawn(run).join());
        joined.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    } else {
        run()
    };
    result.map_err(|thrown| exception(&thrown))
}

fn exception(thrown: &Thrown) -> MongoException {
    let name = thrown.class.rsplit('\\').next().unwrap_or_default();
    let class = CLASSES.into_iter().find(|class| *class == name);
    let message = thrown.message.to_string_lossy();
    let mut exception =
        MongoException::new(class.unwrap_or("RuntimeException"), message, thrown.code);
    let result = thrown.properties.get(&"writeResult".into());
    if let Some(result) = result
        .and_then(Value::as_object)
        .and_then(|result| result.downcast_ref::<driver::WriteResult>())
    {
        exception.inserted = result.inserted_count().unwrap_or_default();
        exception.has_write_concern_error = result.write_concern_error().is_some();
        exception.write_errors = result
            .write_errors()
            .iter()
            .map(|error| WriteError {
                index: error.index,
                code: error.code,
                message: error.message.clone(),
            })
            .collect();
    }
    exception
}

fn to_driver(document: &Document) -> MongoResult<Value> {
    let document = DriverDocument::from_bson(&document.to_bytes()?);
    Ok(document.map_err(|thrown| exception(&thrown))?.object())
}

fn from_driver(value: &Value) -> MongoResult<Document> {
    let document = value
        .as_object()
        .and_then(|object| object.downcast_ref::<DriverDocument>())
        .ok_or_else(|| {
            MongoException::new("UnexpectedValueException", "The reply is not a document", 0)
        })?;
    let bytes = document.to_bson().map_err(|thrown| exception(&thrown))?;
    Document::from_bytes(&bytes)
}

fn command(document: &Document) -> MongoResult<Command> {
    Command::new(&to_driver(document)?, &PhpArray::new()).map_err(|thrown| exception(&thrown))
}

type Documents = Box<dyn Iterator<Item = Result<Value, Thrown>> + Send>;

/// The documents of a cursor, which stay BSON.
fn documents(cursor: &driver::Cursor) -> Result<Documents, Thrown> {
    cursor.set_type_map(&php_array!["root" => "bson"])?;
    Ok(Box::new(cursor.documents()))
}

/// `new MongoDB\Driver\Manager($uri, $uriOptions, $driverOptions)`.
pub struct Manager {
    uri: String,
    uri_options: PhpArray,
    driver_options: PhpArray,
    driver: OnceLock<MongoResult<driver::Manager>>,
    subscribers: Mutex<Vec<(Arc<dyn CommandSubscriber>, Subscriber)>>,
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
    /// `new Manager($uri)`; it connects on the first command, which also
    /// gives the error of an invalid URI.
    pub fn new(uri: &str) -> Self {
        Self::with_options(uri, PhpArray::new(), PhpArray::new())
    }

    /// `new Manager($uri, $uriOptions, $driverOptions)`.
    pub fn with_options(uri: &str, uri_options: PhpArray, driver_options: PhpArray) -> Self {
        Self {
            uri: uri.to_owned(),
            uri_options,
            driver_options,
            driver: OnceLock::new(),
            subscribers: Mutex::default(),
        }
    }

    fn driver(&self) -> MongoResult<&driver::Manager> {
        let create = || {
            call(|| {
                driver::Manager::with_driver_options(
                    Some(&self.uri),
                    &self.uri_options,
                    &self.driver_options,
                )
            })
        };
        self.driver
            .get_or_init(create)
            .as_ref()
            .map_err(Clone::clone)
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
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the command for this call"
    )]
    pub fn execute_command_in(
        &self,
        db: &str,
        document: Document,
        session: Option<&Session>,
    ) -> MongoResult<Document> {
        let command = command(&document)?;
        let options = Session::options(session)?;
        let driver = self.driver()?;
        let values: Vec<Value> =
            call(|| documents(&driver.execute_command(db, &command, &options)?)?.collect())?;
        first(&values)
    }

    /// `executeWriteCommand($db, new Command($command))`: an error of the
    /// write concern is thrown too.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the command for this call"
    )]
    pub fn execute_write_command(&self, db: &str, document: Document) -> MongoResult<Document> {
        let command = command(&document)?;
        let driver = self.driver()?;
        let values: Vec<Value> = call(|| {
            documents(&driver.execute_write_command(db, &command, &PhpArray::new())?)?.collect()
        })?;
        first(&values)
    }

    /// `executeReadCommand($db, new Command($command))` for a command that
    /// returns a cursor (`listIndexes`, `find`): every document of the
    /// cursor.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the command for this call"
    )]
    pub fn execute_read_command(&self, db: &str, document: Document) -> MongoResult<Vec<Document>> {
        let command = command(&document)?;
        let driver = self.driver()?;
        let values: Vec<Value> = call(|| {
            documents(&driver.execute_read_command(db, &command, &PhpArray::new())?)?.collect()
        })?;
        values.iter().map(from_driver).collect()
    }

    /// `executeReadCommand($db, new Command($command))` for a command that
    /// returns a cursor: the cursor, which reads its documents in batches.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`].
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the command for this call"
    )]
    pub fn cursor(&self, db: &str, document: Document) -> MongoResult<Cursor> {
        let command = command(&document)?;
        let driver = self.driver()?;
        call(|| documents(&driver.execute_read_command(db, &command, &PhpArray::new())?))
            .map(|documents| Cursor { documents })
    }

    /// `executeQuery($namespace, new Query($filter, ['limit' => $limit,
    /// 'projection' => $projection]))`: the documents.
    ///
    /// # Errors
    ///
    /// The errors of [`Manager::execute_command`]; `InvalidArgumentException`
    /// for a namespace without a `.`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the callers build the filter and the projection for this call"
    )]
    pub fn execute_query(
        &self,
        namespace: &str,
        filter: Document,
        limit: Option<i64>,
        projection: Option<Document>,
    ) -> MongoResult<Vec<Document>> {
        let mut options = PhpArray::new();
        if let Some(limit) = limit {
            options.insert("limit", Value::Int(limit));
        }
        if let Some(projection) = &projection {
            options.insert("projection", to_driver(projection)?);
        }
        let query = Query::new(&to_driver(&filter)?, &options);
        let query = query.map_err(|thrown| exception(&thrown))?;
        let driver = self.driver()?;
        let values: Vec<Value> = call(|| {
            documents(&driver.execute_query(namespace, &query, &PhpArray::new())?)?.collect()
        })?;
        values.iter().map(from_driver).collect()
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
        let bulk = driver_bulk(bulk)?;
        let mut options = Session::options(session)?;
        if write_concern == WriteConcern::Majority {
            let majority = driver::WriteConcern::new(&"majority".into(), None, None);
            let majority = majority.map_err(|thrown| exception(&thrown))?;
            options.insert("writeConcern", majority.object());
        }
        let driver = self.driver()?;
        call(|| {
            let result = driver.execute_bulk_write(namespace, &bulk, &options)?;
            Ok(WriteResult {
                inserted: result.inserted_count()?,
                matched: result.matched_count()?,
                modified: result.modified_count()?,
                upserted: result.upserted_count()?,
                deleted: result.deleted_count()?,
            })
        })
    }

    /// `startSession()`; the first call that uses it connects.
    pub fn start_session(self: &Arc<Self>) -> Session {
        Session {
            manager: Arc::clone(self),
            driver: OnceLock::new(),
        }
    }

    /// `addSubscriber($subscriber)`.
    pub fn add_subscriber(&self, subscriber: Arc<dyn CommandSubscriber>) {
        let names: Subscriber = Arc::new(Names(Arc::clone(&subscriber)));
        // The first command gives the error of a manager that is not valid.
        if let Ok(driver) = self.driver() {
            let _ = driver.add_subscriber(Arc::clone(&names));
        }
        lock(&self.subscribers).push((subscriber, names));
    }

    /// `removeSubscriber($subscriber)`.
    pub fn remove_subscriber(&self, subscriber: &Arc<dyn CommandSubscriber>) {
        let removed: Vec<_> = lock(&self.subscribers)
            .extract_if(.., |(known, _)| Arc::ptr_eq(known, subscriber))
            .collect();
        if let Ok(driver) = self.driver() {
            for (_, names) in removed {
                let _ = driver.remove_subscriber(&names);
            }
        }
    }
}

/// The reply of a command.
fn first(values: &[Value]) -> MongoResult<Document> {
    values
        .first()
        .map_or_else(|| Ok(Document::new()), from_driver)
}

fn driver_bulk(bulk: &BulkWrite) -> MongoResult<driver::BulkWrite> {
    let thrown = |thrown: Thrown| exception(&thrown);
    let mut writes =
        driver::BulkWrite::new(&php_array!["ordered" => bulk.ordered]).map_err(thrown)?;
    for write in &bulk.writes {
        match write {
            Write::Insert { document } => {
                writes.insert(&to_driver(document)?).map_err(thrown)?;
            }
            Write::Update {
                filter,
                update,
                multi,
                upsert,
            } => writes
                .update(
                    &to_driver(filter)?,
                    &to_driver(update)?,
                    &php_array!["multi" => *multi, "upsert" => *upsert],
                )
                .map_err(thrown)?,
            Write::Delete { filter, limit } => writes
                .delete(&to_driver(filter)?, &php_array!["limit" => *limit == 1])
                .map_err(thrown)?,
        }
    }
    Ok(writes)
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

/// The driver's subscriber of a [`CommandSubscriber`].
struct Names(Arc<dyn CommandSubscriber>);

impl DriverSubscriber for Names {
    fn command_started(&self, event: &CommandStartedEvent) -> Result<(), Thrown> {
        self.0.command_started(event.command_name());
        Ok(())
    }

    fn command_succeeded(&self, event: &CommandSucceededEvent) -> Result<(), Thrown> {
        self.0.command_succeeded(event.command_name());
        Ok(())
    }

    fn command_failed(&self, event: &CommandFailedEvent) -> Result<(), Thrown> {
        self.0.command_failed(event.command_name());
        Ok(())
    }
}

/// `MongoDB\Driver\Session`.
pub struct Session {
    manager: Arc<Manager>,
    driver: OnceLock<MongoResult<driver::Session>>,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session").finish_non_exhaustive()
    }
}

impl Session {
    fn driver(&self) -> MongoResult<&driver::Session> {
        let start = || {
            let manager = self.manager.driver()?;
            call(|| manager.start_session(&PhpArray::new()))
        };
        self.driver
            .get_or_init(start)
            .as_ref()
            .map_err(Clone::clone)
    }

    /// The options of an operation in the session.
    fn options(session: Option<&Self>) -> MongoResult<PhpArray> {
        Ok(match session {
            Some(session) => {
                php_array!["session" => Value::new_object(session.driver()?.clone())]
            }
            None => PhpArray::new(),
        })
    }

    /// `isInTransaction()`.
    pub fn is_in_transaction(&self) -> bool {
        matches!(self.driver.get(), Some(Ok(session)) if session.is_in_transaction())
    }

    /// `startTransaction()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` when a transaction is in progress.
    pub fn start_transaction(&self) -> MongoResult<()> {
        let session = self.driver()?;
        call(|| session.start_transaction(&PhpArray::new()))
    }

    /// `commitTransaction()`.
    ///
    /// # Errors
    ///
    /// `RuntimeException` without a transaction, and the errors of
    /// [`Manager::execute_command`].
    pub fn commit_transaction(&self) -> MongoResult<()> {
        let session = self.driver()?;
        call(|| session.commit_transaction())
    }

    /// `abortTransaction()`; the server ends a transaction itself when the
    /// command does not reach it.
    ///
    /// # Errors
    ///
    /// `RuntimeException` without a transaction.
    pub fn abort_transaction(&self) -> MongoResult<()> {
        let session = self.driver()?;
        call(|| session.abort_transaction())
    }
}

/// `MongoDB\Driver\Cursor`: the documents of a reply, read in batches.
pub struct Cursor {
    documents: Documents,
}

impl fmt::Debug for Cursor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Cursor").finish_non_exhaustive()
    }
}

impl Iterator for Cursor {
    type Item = MongoResult<Document>;

    fn next(&mut self) -> Option<Self::Item> {
        let document = call(|| self.documents.next().transpose()).transpose()?;
        Some(document.and_then(|document| from_driver(&document)))
    }
}
