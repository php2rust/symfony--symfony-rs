//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Transport\Connection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Transport/Connection.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpString, Thrown, Value, base64, json, ops,
};
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, downcast,
};

use super::backend::{BackendInterface, StoredMessage};
use crate::sql::{SqlConnection, SqlError, SqlTransaction, rows_of};

// 400 parameters per statement, far below the limit of every backend
const MAX_BATCH_ROWS: usize = 100;
// keeps the statements of a batch below the packet size limit of the server
const MAX_BATCH_SIZE: usize = 1_048_576;
const LISTING_BATCH_SIZE: usize = 100;

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// Creates the connection on first use and after [`Connection::close()`].
pub type ConnectionFactory = Box<dyn Fn() -> Result<Arc<dyn SqlConnection>> + Send + Sync>;

/// The arguments of [`Connection::send()`]: the body, the headers and the
/// delay in milliseconds.
pub type Message = (PhpString, PhpArray, i64);

/// The options of a [`Connection`] (`Connection::DEFAULT_OPTIONS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Configuration {
    pub auto_setup: bool,
    pub queue_name: PhpString,
    /// In seconds.
    pub redeliver_timeout: i64,
    pub table_name: String,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            auto_setup: true,
            queue_name: PhpString::from("default"),
            redeliver_timeout: 3600,
            table_name: "messenger_amp_messages".to_owned(),
        }
    }
}

/// A message that was read from the table.
#[derive(Debug, Clone, PartialEq)]
pub struct ReadMessage {
    /// An int, or a string of digits.
    pub id: Value,
    pub body: PhpString,
    /// Strings by the name of their header.
    pub headers: PhpArray,
}

/// Completed once a closed connection is closed.
#[derive(Default)]
struct Closing {
    closed: Mutex<bool>,
    changed: Condvar,
}

impl Closing {
    fn complete(&self) {
        *self.closed.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    fn wait(&self) {
        let closed = self.closed.lock().unwrap_or_else(PoisonError::into_inner);
        drop(
            self.changed
                .wait_while(closed, |closed| !*closed)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

struct State {
    auto_setup: bool,
    connection: Option<Arc<dyn SqlConnection>>,
    closing: Option<Arc<Closing>>,
}

/// The queue in a table of a database.
#[expect(
    clippy::struct_field_names,
    reason = "upstream's $connectionFactory property"
)]
pub struct Connection {
    connection_factory: ConnectionFactory,
    backend: Box<dyn BackendInterface>,
    queue_name: PhpString,
    redeliver_timeout: i64,
    table_name: String,
    version_validated: AtomicBool,
    state: Mutex<State>,
}

/// `new \UnexpectedValueException($message)`.
fn unexpected_value(message: &str) -> Throwable {
    Arc::new(Thrown::new("UnexpectedValueException", message, 0))
}

/// `is_int($value) || is_string($value) && ctype_digit($value)`.
fn is_id(value: &Value) -> bool {
    match value {
        Value::Int(_) => true,
        Value::String(value) => is_digits(value),
        _ => false,
    }
}

/// `ctype_digit($value)`.
pub(super) fn is_digits(value: &PhpString) -> bool {
    !value.as_bytes().is_empty() && value.as_bytes().iter().all(u8::is_ascii_digit)
}

/// `createTransportException($message, $previous)`: the previous exception
/// without its trace, which has the contents of the messages.
fn create_transport_exception(message: String, previous: Throwable) -> Throwable {
    if previous.is_a(TRANSPORT_EXCEPTION) {
        return previous;
    }
    let mut exception = MessengerException::new(ExceptionClass::Transport, message);
    if let Some(error) = downcast::<SqlError>(&previous) {
        exception = exception.with_previous(error.clone().into_throwable());
    }
    exception.into_throwable()
}

/// `json_encode($headers, JSON_THROW_ON_ERROR)`.
fn json_encode(headers: &PhpArray) -> Result<String> {
    let encoded = json::encode(
        &Value::Array(headers.clone()),
        json::JSON_THROW_ON_ERROR,
        512,
    )
    .map_err(|e| match e {
        json::EncodeFailure::Json { error, .. } => {
            Arc::new(Thrown::new("JsonException", error.message(), 0)) as Throwable
        }
        json::EncodeFailure::Thrown(thrown) => Arc::new(thrown),
    })?;
    encoded
        .json
        .ok_or_else(|| unexpected_value("The headers cannot be encoded."))
}

/// The message as it is stored.
fn stored((body, headers, delay): &Message) -> Result<StoredMessage> {
    Ok((
        base64::encode(body.as_bytes()),
        json_encode(headers)?,
        *delay,
    ))
}

/// Splits the messages into the ones of each statement.
fn batches(messages: &[(Key, Message)]) -> Result<Vec<Vec<(&Key, StoredMessage)>>> {
    let mut batches = Vec::new();
    let mut batch = Vec::new();
    let mut batch_size = 0;

    for (key, message) in messages {
        let message = stored(message)?;
        let size = message.0.len() + message.1.len();

        if !batch.is_empty()
            && (batch.len() == MAX_BATCH_ROWS || MAX_BATCH_SIZE < batch_size + size)
        {
            batches.push(std::mem::take(&mut batch));
            batch_size = 0;
        }

        batch.push((key, message));
        batch_size += size;
    }

    batches.push(batch);
    Ok(batches)
}

fn rollback(transaction: &dyn SqlTransaction) {
    if transaction.is_active() {
        let _ = transaction.rollback();
    }
}

fn column(row: &PhpArray, name: &str) -> Value {
    row.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// `normalizeRow($row)`.
fn normalize_row(row: &PhpArray) -> Result<ReadMessage> {
    let invalid_types = || unexpected_value("The AMPHP SQL message has invalid storage types.");
    let invalid_headers = || unexpected_value("The AMPHP SQL message headers are invalid.");

    let Value::String(encoded_body) = column(row, "body") else {
        return Err(invalid_types());
    };
    let body = base64::decode_strict(encoded_body.as_bytes()).ok_or_else(invalid_types)?;
    let Value::String(encoded_headers) = column(row, "headers") else {
        return Err(invalid_types());
    };

    let headers = json::decode_assoc(encoded_headers.as_bytes(), 512, false)
        .map_err(|error| Arc::new(Thrown::new("JsonException", error.message(), 0)) as Throwable)?;
    let Value::Array(headers) = headers else {
        return Err(invalid_headers());
    };
    if headers
        .iter()
        .any(|(_, value)| !matches!(value, Value::String(_)))
    {
        return Err(invalid_headers());
    }

    Ok(ReadMessage {
        id: normalize_id(column(row, "id"))?,
        body: PhpString::from(body),
        headers,
    })
}

/// `normalizeId($id)`.
fn normalize_id(id: Value) -> Result<Value> {
    if is_id(&id) {
        return Ok(id);
    }

    Err(unexpected_value("The AMPHP SQL message ID is invalid."))
}

fn normalize_rows(rows: &[PhpArray]) -> Result<Vec<ReadMessage>> {
    rows.iter().map(normalize_row).collect()
}

impl Connection {
    /// `new Connection($connectionFactory, $backend, $configuration)`.
    pub fn new(
        connection_factory: ConnectionFactory,
        backend: Box<dyn BackendInterface>,
        configuration: Configuration,
    ) -> Self {
        Self {
            connection_factory,
            backend,
            queue_name: configuration.queue_name,
            redeliver_timeout: configuration.redeliver_timeout,
            table_name: configuration.table_name,
            version_validated: AtomicBool::new(false),
            state: Mutex::new(State {
                auto_setup: configuration.auto_setup,
                connection: None,
                closing: None,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `send($body, $headers, $delay)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn send(&self, message: &Message) -> Result<Value> {
        self.ensure_setup()?;

        self.in_transaction(|transaction| {
            normalize_id(self.backend.insert(
                transaction,
                &self.table_name,
                &stored(message)?,
                &self.queue_name,
            )?)
        })
        .map_err(|e| {
            create_transport_exception("Could not send the message to AMPHP SQL.".to_owned(), e)
        })
    }

    /// `sendBatch($messages)`: inserts messages in one transaction, with as
    /// few statements as possible. The result has the inserted IDs by the
    /// key of the messages, when the backend tells them.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn send_batch(&self, messages: &[(Key, Message)]) -> Result<Vec<(Key, Value)>> {
        self.ensure_setup()?;

        batches(messages)
            .and_then(|batches| {
                self.in_transaction(|transaction| {
                    let mut ids = Vec::new();
                    for batch in batches {
                        let (keys, rows): (Vec<&Key>, Vec<StoredMessage>) =
                            batch.into_iter().unzip();
                        let batch_ids = self.backend.insert_batch(
                            transaction,
                            &self.table_name,
                            &rows,
                            &self.queue_name,
                        )?;
                        if batch_ids.is_empty() {
                            continue;
                        }
                        if batch_ids.len() != keys.len() {
                            return Err(Arc::new(Thrown::new(
                                "ValueError",
                                "array_combine(): Argument #1 ($keys) and argument #2 ($values) must have the same number of elements",
                                0,
                            )) as Throwable);
                        }
                        for (key, id) in keys.into_iter().zip(batch_ids) {
                            ids.push((key.clone(), normalize_id(id)?));
                        }
                    }
                    Ok(ids)
                })
            })
            .map_err(|e| {
                create_transport_exception(
                    "Could not send the messages to AMPHP SQL.".to_owned(),
                    e,
                )
            })
    }

    /// `get($fetchSize)`: claims messages.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn get(&self, fetch_size: i64) -> Result<Vec<ReadMessage>> {
        self.ensure_setup()?;

        self.in_transaction(|transaction| self.claim(transaction, fetch_size))
            // rows are normalized after the claim is committed so that an undecodable
            // row is claimed anyway and cannot block the queue until its claim expires
            .and_then(|rows| normalize_rows(&rows))
            .map_err(|e| {
                create_transport_exception(
                    "Could not receive messages from AMPHP SQL.".to_owned(),
                    e,
                )
            })
    }

    fn claim(&self, transaction: &dyn SqlTransaction, fetch_size: i64) -> Result<Vec<PhpArray>> {
        let now = self.backend.get_now_expression();
        let (criteria, mut params) = self.get_availability_criteria(now);
        params.push(Value::Int(fetch_size.max(1)));
        let rows = rows_of(transaction.execute(
            &format!(
                "SELECT id, body, headers FROM {} WHERE {criteria} ORDER BY available_at ASC, delivered_at ASC, id ASC LIMIT ?{}",
                self.table_name,
                self.backend.get_claim_lock_sql()
            ),
            &params,
        )?)?;

        if !rows.is_empty() {
            let placeholders = vec!["?"; rows.len()].join(", ");
            let ids: Vec<Value> = rows.iter().map(|row| column(row, "id")).collect();
            transaction.execute(
                &format!(
                    "UPDATE {} SET delivered_at = {now} WHERE id IN ({placeholders})",
                    self.table_name
                ),
                &ids,
            )?;
        }
        Ok(rows)
    }

    /// `ack($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn ack(&self, id: &Value) -> Result<()> {
        self.delete(id, "acknowledge")
    }

    /// `reject($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn reject(&self, id: &Value) -> Result<()> {
        self.delete(id, "reject")
    }

    /// `keepalive($id, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`, also for an interval that is longer than the
    /// `redeliver_timeout`.
    pub fn keepalive(&self, id: &Value, seconds: Option<i64>) -> Result<()> {
        if let Some(seconds) = seconds.filter(|seconds| self.redeliver_timeout < *seconds) {
            return Err(MessengerException::new(
                ExceptionClass::Transport,
                format!(
                    "AMPHP SQL redeliver_timeout ({}s) cannot be smaller than the keepalive interval ({seconds}s).",
                    self.redeliver_timeout
                ),
            )
            .into_throwable());
        }

        self.ensure_setup()?;
        self.get_connection()
            .and_then(|connection| {
                connection.execute(
                    &format!(
                        "UPDATE {} SET delivered_at = {} WHERE id = ? AND queue_name = ?",
                        self.table_name,
                        self.backend.get_now_expression()
                    ),
                    &[id.clone(), Value::String(self.queue_name.clone())],
                )
            })
            .map(drop)
            .map_err(|e| {
                create_transport_exception(
                    "Could not keep the AMPHP SQL message alive.".to_owned(),
                    e,
                )
            })
    }

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn setup(&self) -> Result<()> {
        self.ensure_supported_version()
            .and_then(|()| self.get_connection())
            .and_then(|connection| self.backend.setup(&*connection, &self.table_name))
            .map_err(|e| {
                create_transport_exception(
                    "Could not set up the AMPHP SQL transport.".to_owned(),
                    e,
                )
            })?;
        self.state().auto_setup = false;
        Ok(())
    }

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn get_message_count(&self) -> Result<i64> {
        self.ensure_setup()?;

        self.count().map_err(|e| {
            create_transport_exception("Could not count messages in AMPHP SQL.".to_owned(), e)
        })
    }

    fn count(&self) -> Result<i64> {
        let (criteria, params) = self.get_availability_criteria(self.backend.get_now_expression());
        let row = self
            .get_connection()?
            .execute(
                &format!(
                    "SELECT COUNT(id) AS message_count FROM {} WHERE {criteria}",
                    self.table_name
                ),
                &params,
            )?
            .fetch_row()?;

        match row.map_or(Value::Null, |row| column(&row, "message_count")) {
            Value::Null => Ok(0),
            Value::Int(count) => Ok(count),
            Value::String(count) => {
                let normalized = ops::to_int(&Value::String(count.clone()));
                if count.as_bytes() == normalized.to_string().as_bytes() && 0 <= normalized {
                    Ok(normalized)
                } else {
                    Err(unexpected_value("The AMPHP SQL message count is invalid."))
                }
            }
            _ => Err(unexpected_value("The AMPHP SQL message count is invalid.")),
        }
    }

    /// `findAll($limit)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn find_all(&self, limit: Option<i64>) -> Result<Vec<ReadMessage>> {
        self.ensure_setup()?;

        let (criteria, mut params) =
            self.get_availability_criteria(self.backend.get_now_expression());
        let mut sql = format!(
            "SELECT id, body, headers FROM {} WHERE {criteria} ORDER BY available_at ASC, delivered_at ASC, id ASC",
            self.table_name
        );
        if let Some(limit) = limit {
            sql.push_str(" LIMIT ?");
            params.push(Value::Int(limit.max(0)));
        }

        self.rows(&sql, &params)
            .and_then(|rows| normalize_rows(&rows))
            .map_err(listing_failed)
    }

    /// `findAllInBatches()`: reads the available messages in batches, so
    /// that they are not all loaded in memory at once.
    ///
    /// The messages that were never delivered come first, then the ones
    /// whose delivery timed out. The messages that become available after
    /// the listing started are not listed. Nothing is read before the first
    /// item; nothing follows an error.
    pub const fn find_all_in_batches(&self) -> Batches<'_> {
        Batches {
            connection: self,
            state: BatchState::NotStarted,
            messages: Vec::new(),
        }
    }

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    pub fn find(&self, id: &Value) -> Result<Option<ReadMessage>> {
        if !is_id(id) {
            return Ok(None);
        }

        self.ensure_setup()?;
        self.get_connection()
            .and_then(|connection| {
                connection
                    .execute(
                        &format!(
                            "SELECT id, body, headers FROM {} WHERE id = ? AND queue_name = ?",
                            self.table_name
                        ),
                        &[id.clone(), Value::String(self.queue_name.clone())],
                    )?
                    .fetch_row()
            })
            .and_then(|row| row.as_ref().map(normalize_row).transpose())
            .map_err(|e| {
                create_transport_exception("Could not find the AMPHP SQL message.".to_owned(), e)
            })
    }

    /// `close()`.
    pub fn close(&self) {
        let closing = Arc::new(Closing::default());
        let connection = {
            let mut state = self.state();
            let Some(connection) = state.connection.take() else {
                return;
            };
            state.closing = Some(Arc::clone(&closing));
            connection
        };

        connection.on_close(Box::new(move || closing.complete()));
        connection.close();
    }

    fn get_connection(&self) -> Result<Arc<dyn SqlConnection>> {
        let mut state = self.state();
        while state.connection.is_none()
            && let Some(closing) = state.closing.clone()
        {
            // a closed pool may still be closing its connections, e.g. an SQLite connection that holds the database file
            drop(state);
            closing.wait();
            state = self.state();
            if state
                .closing
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, &closing))
            {
                state.closing = None;
            }
        }

        if let Some(connection) = &state.connection {
            return Ok(Arc::clone(connection));
        }
        let connection = (self.connection_factory)()?;
        state.connection = Some(Arc::clone(&connection));
        Ok(connection)
    }

    /// Runs `callback` in a transaction, which is committed if it succeeds.
    fn in_transaction<T>(
        &self,
        callback: impl FnOnce(&dyn SqlTransaction) -> Result<T>,
    ) -> Result<T> {
        let transaction = self.get_connection()?.begin_transaction()?;

        let result = callback(&*transaction).and_then(|value| transaction.commit().map(|()| value));
        if result.is_err() {
            rollback(&*transaction);
        }
        result
    }

    fn rows(&self, sql: &str, params: &[Value]) -> Result<Vec<PhpArray>> {
        rows_of(self.get_connection()?.execute(sql, params)?)
    }

    fn delete(&self, id: &Value, operation: &str) -> Result<()> {
        self.ensure_setup()?;
        self.get_connection()
            .and_then(|connection| {
                connection.execute(
                    &format!(
                        "DELETE FROM {} WHERE id = ? AND queue_name = ?",
                        self.table_name
                    ),
                    &[id.clone(), Value::String(self.queue_name.clone())],
                )
            })
            .map(drop)
            .map_err(|e| {
                create_transport_exception(
                    format!("Could not {operation} the AMPHP SQL message."),
                    e,
                )
            })
    }

    fn ensure_setup(&self) -> Result<()> {
        let auto_setup = self.state().auto_setup;
        if auto_setup {
            return self.setup();
        }

        self.ensure_supported_version().map_err(|e| {
            create_transport_exception(
                "Could not initialize the AMPHP SQL transport.".to_owned(),
                e,
            )
        })
    }

    fn get_availability_criteria(&self, now: &str) -> (String, Vec<Value>) {
        (
            format!(
                "queue_name = ? AND available_at <= {now} AND (delivered_at IS NULL OR delivered_at < {now} - ?)"
            ),
            vec![
                Value::String(self.queue_name.clone()),
                Value::Int(self.redeliver_timeout.saturating_mul(1000)),
            ],
        )
    }

    /// `findAvailableRows($now, $maxId, $deliveryTimedOut, $after)`, where
    /// `after` is the last row of the previous batch.
    fn find_available_rows(
        &self,
        listing: &Listing,
        after: Option<&PhpArray>,
    ) -> Result<Vec<PhpArray>> {
        let never_delivered_order_by = self.backend.get_never_delivered_order_by();
        let limit = |rows: &Vec<PhpArray>| {
            Value::Int(i64::try_from(LISTING_BATCH_SIZE - rows.len()).unwrap_or(0))
        };

        let mut sql = format!(
            "SELECT id, body, headers, available_at, delivered_at FROM {} WHERE queue_name = ? AND available_at <= ? AND id <= ?",
            self.table_name
        );
        let mut params = vec![
            Value::String(self.queue_name.clone()),
            listing.now.clone(),
            listing.max_id.clone(),
        ];

        if listing.delivery_timed_out {
            sql.push_str(" AND delivered_at < ?");
            params.push(Value::Int(
                ops::to_int(&listing.now) - self.redeliver_timeout.saturating_mul(1000),
            ));
        }

        let mut rows = Vec::new();

        if let Some(after) = after {
            let available_at = column(after, "available_at");
            // the next rows are read in the order of the index, so the database does not sort the rows that have the same "available_at"
            let next_queries = if listing.delivery_timed_out {
                let delivered_at = column(after, "delivered_at");
                vec![
                    (
                        " AND available_at = ? AND delivered_at = ? AND id > ? ORDER BY id ASC"
                            .to_owned(),
                        vec![
                            available_at.clone(),
                            delivered_at.clone(),
                            column(after, "id"),
                        ],
                    ),
                    (
                        " AND available_at = ? AND delivered_at > ? ORDER BY delivered_at ASC, id ASC"
                            .to_owned(),
                        vec![available_at.clone(), delivered_at],
                    ),
                ]
            } else {
                vec![(
                    format!(
                        " AND delivered_at IS NULL AND available_at = ? AND id > ? ORDER BY {never_delivered_order_by}"
                    ),
                    vec![available_at.clone(), column(after, "id")],
                )]
            };

            for (condition, values) in next_queries {
                let mut params = params.clone();
                params.extend(values);
                params.push(limit(&rows));
                rows.extend(self.rows(&format!("{sql}{condition} LIMIT ?"), &params)?);

                if LISTING_BATCH_SIZE <= rows.len() {
                    return Ok(rows);
                }
            }

            sql.push_str(" AND available_at > ?");
            params.push(available_at);
        }

        // SQLite sorts the rows that have the same "available_at" unless "delivered_at" is in the ORDER BY and its condition is not written "IS NULL"
        if listing.delivery_timed_out {
            sql.push_str(" ORDER BY available_at ASC, delivered_at ASC, id ASC");
        } else {
            sql.push_str(" AND NOT (delivered_at IS NOT NULL) ORDER BY available_at ASC, ");
            sql.push_str(never_delivered_order_by);
        }
        sql.push_str(" LIMIT ?");
        params.push(limit(&rows));
        rows.extend(self.rows(&sql, &params)?);
        Ok(rows)
    }

    fn ensure_supported_version(&self) -> Result<()> {
        if !self.version_validated.load(Ordering::Relaxed) {
            self.backend.validate_version(&*self.get_connection()?)?;
            self.version_validated.store(true, Ordering::Relaxed);
        }
        Ok(())
    }
}

fn listing_failed(e: Throwable) -> Throwable {
    create_transport_exception("Could not list messages in AMPHP SQL.".to_owned(), e)
}

/// What a listing reads.
struct Listing {
    now: Value,
    max_id: Value,
    delivery_timed_out: bool,
}

enum BatchState {
    NotStarted,
    /// The listing, and the last row of the previous batch.
    Reading(Listing, Option<PhpArray>),
    Done,
}

/// The messages of [`Connection::find_all_in_batches()`]: a batch is read
/// when the messages of the previous one are consumed.
pub struct Batches<'a> {
    connection: &'a Connection,
    state: BatchState,
    /// The messages of the batch that are not consumed, last first.
    messages: Vec<ReadMessage>,
}

impl Batches<'_> {
    /// Reads the next batch. `false` when the listing is over.
    fn read(&mut self) -> Result<bool> {
        // a failed read ends the listing
        let (mut listing, after) = match std::mem::replace(&mut self.state, BatchState::Done) {
            BatchState::NotStarted => match self.start()? {
                Some(listing) => (listing, None),
                None => return Ok(false),
            },
            BatchState::Reading(listing, after) => (listing, after),
            BatchState::Done => return Ok(false),
        };

        let rows = self
            .connection
            .find_available_rows(&listing, after.as_ref())
            .map_err(listing_failed)?;
        self.messages = normalize_rows(&rows).map_err(listing_failed)?;
        self.messages.reverse();

        if rows.len() == LISTING_BATCH_SIZE {
            self.state = BatchState::Reading(listing, rows.into_iter().next_back());
        } else if !listing.delivery_timed_out {
            listing.delivery_timed_out = true;
            self.state = BatchState::Reading(listing, None);
        }
        Ok(true)
    }

    fn start(&self) -> Result<Option<Listing>> {
        let connection = self.connection;
        connection.ensure_setup()?;

        let start = connection
            .get_connection()
            .and_then(|sql_connection| {
                sql_connection
                    .execute(
                        &format!(
                            "SELECT {} AS now, (SELECT MAX(id) FROM {}) AS max_id",
                            connection.backend.get_now_expression(),
                            connection.table_name
                        ),
                        &[],
                    )?
                    .fetch_row()
            })
            .map_err(listing_failed)?;

        Ok(start
            .map(|start| Listing {
                now: column(&start, "now"),
                max_id: column(&start, "max_id"),
                delivery_timed_out: false,
            })
            .filter(|listing| !listing.max_id.is_null()))
    }
}

impl Iterator for Batches<'_> {
    type Item = Result<ReadMessage>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(message) = self.messages.pop() {
                return Some(Ok(message));
            }

            match self.read() {
                Ok(true) => {}
                Ok(false) => return None,
                Err(e) => return Some(Err(e)),
            }
        }
    }
}
