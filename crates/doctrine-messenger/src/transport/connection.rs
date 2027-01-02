//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Transport\Connection.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! The DBAL connection is a [`DbalConnection`]. `getSchema()` and
//! `addTableToSchema()` build the table with DBAL 4.4's editors (upstream's
//! `method_exists($schema, 'edit')` branch). The methods the receiver and
//! sender call are [`ConnectionInterface`], which `PostgreSqlConnection`
//! also implements.
//!
//! Upstream: symfony/doctrine-messenger Transport/Connection.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, Fields, TimeZone};
use php2rs_compatibility_tools::value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php2rs_compatibility_tools::value::json::{self, EncodeFailure};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use php2rust_doctrine_dbal::query::ConflictResolutionMode;
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    Column, Index, PrimaryKeyConstraint, Schema, Sequence, Table,
};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{ArrayParameterType, ParameterTypes, WrapperParameterType};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};

use super::dbal::{
    DBAL_EXCEPTION, DbalConnection, DbalResult, DbalThrowable, PlatformKind, QueryBuilderInterface,
    TABLE_NOT_FOUND_EXCEPTION, same_connection, types,
};

/// `Connection::ORACLE_SEQUENCES_SUFFIX`.
const ORACLE_SEQUENCES_SUFFIX: &str = "_seq";

/// `Connection::INSERT_TYPES`.
const INSERT_TYPES: [&str; 5] = [
    Types::STRING,
    Types::STRING,
    Types::STRING,
    Types::DATETIME_IMMUTABLE,
    Types::DATETIME_IMMUTABLE,
];

/// `Connection::MAX_BATCH_ROWS`: 500 parameters per statement, below the
/// limit of every platform (2100 on SQL Server, 999 on SQLite before 3.32).
const MAX_BATCH_ROWS: usize = 100;

/// `Connection::MAX_BATCH_SIZE`: keeps the statements of a batch below the
/// packet size limit of the server.
const MAX_BATCH_SIZE: usize = 1_048_576;

/// `Connection::LISTING_BATCH_SIZE`.
const LISTING_BATCH_SIZE: usize = 100;

/// `Connection::TABLE_OPTION_NAME`.
pub const TABLE_OPTION_NAME: &str = "_symfony_messenger_table_name";

/// `Connection::DEFAULT_OPTIONS`.
pub fn default_options() -> Vec<(&'static str, Value)> {
    vec![
        ("table_name", Value::from("messenger_messages")),
        ("queue_name", Value::from("default")),
        ("redeliver_timeout", Value::Int(3600)),
        ("auto_setup", Value::Bool(true)),
    ]
}

/// `executeStatement(...)` as `configureSchema()`'s `$isSameDatabase`
/// gets it.
pub type ExecuteStatement<'a> = dyn Fn(&str) -> Result<i64> + 'a;

/// The arguments of `send()` for one message of a batch.
#[derive(Debug, Clone)]
pub struct NewMessage {
    /// `$body`.
    pub body: PhpString,
    /// `$headers`.
    pub headers: Value,
    /// `$delay`, in milliseconds.
    pub delay: i64,
}

/// The methods of a connection that the receiver, the sender and the
/// transport call (upstream's tests mock them).
pub trait ConnectionInterface: std::any::Any + Send + Sync {
    /// `reset()`.
    fn reset(&self);

    /// `getConfiguration()`.
    fn get_configuration(&self) -> PhpArray;

    /// `send($body, $headers, $delay)`: the inserted id.
    ///
    /// # Errors
    ///
    /// DBAL's exception, or a `TransportException` when no id came back.
    fn send(&self, body: &PhpString, headers: &Value, delay: i64) -> Result<String>;

    /// `sendBatch($messages)`: inserts messages in one transaction, with
    /// as few statements as the platform allows. The inserted ids by the
    /// key of the messages, when the platform tells them.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn send_batch(&self, messages: &[(Key, NewMessage)]) -> Result<Vec<(Key, String)>>;

    /// `closeIfDisconnected()`: checks that the database still answers,
    /// and closes the DBAL connection when it does not.
    ///
    /// DBAL only closes the connection by itself on errors it reports as
    /// `ConnectionLost`. After any other loss, every query fails on the
    /// dead connection until it is closed. The next query then opens a
    /// fresh one.
    ///
    /// Whether the connection was lost and has been closed.
    ///
    /// # Errors
    ///
    /// An exception that is not DBAL's.
    fn close_if_disconnected(&self) -> Result<bool>;

    /// `get($fetchSize)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn get(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>>;

    /// `ack($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` around DBAL's.
    fn ack(&self, id: &str) -> Result<bool>;

    /// `reject($id)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` around DBAL's.
    fn reject(&self, id: &str) -> Result<bool>;

    /// `keepalive($id, $seconds)`.
    ///
    /// # Errors
    ///
    /// A `TransportException`.
    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()>;

    /// `setup()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn setup(&self) -> Result<()>;

    /// `getMessageCount()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn get_message_count(&self) -> Result<i64>;

    /// `findAll($limit)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn find_all(&self, limit: Option<i64>) -> Result<Vec<PhpArray>>;

    /// `findAllInBatches()`: reads the available messages in batches, so
    /// that they are not all loaded in memory at once.
    ///
    /// The messages that were never delivered come first, then the ones
    /// whose delivery timed out. An item is the exception of a read that
    /// failed; nothing follows it.
    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<PhpArray>> + '_>;

    /// `find($id)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn find(&self, id: &Value) -> Result<Option<PhpArray>>;

    /// `configureSchema($schema, $forConnection, $isSameDatabase)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &dyn DbalConnection,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema>;
}

/// The mutable properties of a connection.
#[derive(Debug, Clone, Copy)]
struct State {
    queue_emptied_at: Option<f64>,
    auto_setup: bool,
}

/// The Doctrine transport's connection: messages are rows of a table.
#[expect(
    clippy::struct_field_names,
    reason = "upstream's $driverConnection property"
)]
pub struct Connection {
    configuration: PhpArray,
    driver_connection: Arc<dyn DbalConnection>,
    state: Mutex<State>,
}

/// `new \InvalidArgumentException` of messenger.
fn invalid_argument(message: String) -> Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into_throwable()
}

/// `new TransportException($message, 0, $previous)`.
pub(crate) fn transport(message: impl Into<PhpString>, previous: Option<Throwable>) -> Throwable {
    let exception = MessengerException::new(ExceptionClass::Transport, message);
    match previous {
        Some(previous) => exception.with_previous(previous),
        None => exception,
    }
    .into_throwable()
}

/// `$exception->getMessage()` wrapped in a `TransportException`.
pub(crate) fn wrap(e: Throwable) -> Throwable {
    transport(e.message(), Some(e))
}

/// A DBAL exception wrapped in a `TransportException`; other exceptions
/// as they are (`catch (DBALException $exception)`).
pub(crate) fn wrap_dbal(e: Throwable) -> Throwable {
    if e.is_a(DBAL_EXCEPTION) { wrap(e) } else { e }
}

/// `$value` of `$array[$key]`.
pub(crate) fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `(string) $value`.
pub(crate) fn string_of(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// A PHP list of `values`.
pub(crate) fn list(values: Vec<Value>) -> PhpArray {
    let mut list = PhpArray::new();
    for value in values {
        let _ = list.push(value);
    }
    list
}

/// `\DateTimeImmutable::createFromTimestamp(microtime(true))`.
pub(crate) fn now_utc() -> DateTimeImmutable {
    let now = php2rs_compatibility_tools::value::clock::microtime();
    let seconds = now.floor();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the seconds and the microseconds of the current time fit"
    )]
    let (seconds, microseconds) = (seconds as i64, ((now - seconds) * 1e6).round() as i64);
    add_microseconds(
        &DateTimeImmutable::from_timestamp(seconds, 0, utc()),
        microseconds,
    )
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC")
        .unwrap_or_else(php2rs_compatibility_tools::value::datetime::date_default_timezone_get)
}

/// `$date->modify(sprintf('%+d milliseconds', $ms))` in UTC.
pub(crate) fn add_microseconds(date: &DateTimeImmutable, microseconds: i64) -> DateTimeImmutable {
    let total = i128::from(date.timestamp()) * 1_000_000
        + i128::from(date.microsecond())
        + i128::from(microseconds);
    let seconds = i64::try_from(total.div_euclid(1_000_000)).unwrap_or(i64::MAX);
    let micro = u32::try_from(total.rem_euclid(1_000_000)).unwrap_or(0);
    DateTimeImmutable::from_fields(
        Fields {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: seconds,
            microsecond: micro,
        },
        utc(),
    )
}

/// `microtime(true) * 1000`.
pub(crate) fn now_ms() -> f64 {
    php2rs_compatibility_tools::value::clock::microtime() * 1000.0
}

/// `json_decode($doctrineEnvelope['headers'], true)`.
/// `json_encode($headers, \JSON_THROW_ON_ERROR)`, its `\JsonException`
/// wrapped in a `TransportException`.
fn encode_headers(headers: &Value) -> Result<String> {
    match json::encode(headers, json::JSON_THROW_ON_ERROR, 512) {
        Ok(encoded) => Ok(encoded.json.unwrap_or_default()),
        Err(EncodeFailure::Json { error, .. }) => Err(wrap(Arc::new(Thrown::new(
            "JsonException",
            error.message(),
            error.code(),
        )))),
        Err(EncodeFailure::Thrown(thrown)) => Err(Arc::new(thrown)),
    }
}

fn decode_envelope_headers(mut doctrine_envelope: PhpArray) -> PhpArray {
    let headers = get(&doctrine_envelope, "headers").map_or_else(String::new, string_of);
    let decoded =
        php2rs_compatibility_tools::value::json::decode_assoc(headers.as_bytes(), 512, false)
            .unwrap_or(Value::Null);
    doctrine_envelope.insert("headers", decoded);
    doctrine_envelope
}

/// `$id` of `find()` matching `/^(-?)0*([0-9]{1,19})$/D` and fitting a
/// BIGINT.
fn is_bigint_string(id: &str) -> bool {
    let (negative, digits) = id
        .strip_prefix('-')
        .map_or((false, id), |rest| (true, rest));
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let significant = digits.trim_start_matches('0');
    let significant = if significant.is_empty() {
        // `0*` leaves at least one digit to `([0-9]{1,19})`.
        "0"
    } else {
        significant
    };
    if significant.len() > 19 {
        return false;
    }
    let limit = if negative {
        "9223372036854775808"
    } else {
        "9223372036854775807"
    };
    !(significant.len() == 19 && significant > limit)
}

impl Connection {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Transport\\Connection";

    /// `new Connection($configuration, $driverConnection)`.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "upstream's constructor takes the configuration array by value"
    )]
    pub fn new(configuration: PhpArray, driver_connection: Arc<dyn DbalConnection>) -> Self {
        Self::with_defaults(&configuration, driver_connection, &default_options())
    }

    /// The constructor with the class's `DEFAULT_OPTIONS`.
    pub(crate) fn with_defaults(
        configuration: &PhpArray,
        driver_connection: Arc<dyn DbalConnection>,
        defaults: &[(&'static str, Value)],
    ) -> Self {
        let mut merged = PhpArray::new();
        for (k, v) in defaults {
            merged.insert(*k, v.clone());
        }
        for (k, v) in configuration.iter() {
            merged.insert(k.clone(), v.clone());
        }
        let auto_setup = get(&merged, "auto_setup").is_some_and(Value::is_truthy);
        Self {
            configuration: merged,
            driver_connection,
            state: Mutex::new(State {
                queue_emptied_at: None,
                auto_setup,
            }),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The DBAL connection (`$this->driverConnection`).
    pub fn driver_connection(&self) -> &Arc<dyn DbalConnection> {
        &self.driver_connection
    }

    /// `$this->queueEmptiedAt`.
    pub(crate) fn queue_emptied_at(&self) -> Option<f64> {
        self.state().queue_emptied_at
    }

    /// `$this->configuration[$key]` as a string.
    pub(crate) fn option(&self, key: &str) -> String {
        get(&self.configuration, key).map_or_else(String::new, string_of)
    }

    fn table_name(&self) -> String {
        self.option("table_name")
    }

    /// `Connection::buildConfiguration($dsn, $options)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for an invalid DSN, option value or
    /// unknown option.
    pub fn build_configuration(dsn: &str, options: &PhpArray) -> Result<PhpArray> {
        Self::build_configuration_with(dsn, options, &default_options())
    }

    /// `buildConfiguration()` with the class's `DEFAULT_OPTIONS`.
    pub(crate) fn build_configuration_with(
        dsn: &str,
        options: &PhpArray,
        defaults: &[(&'static str, Value)],
    ) -> Result<PhpArray> {
        let Some(params) = php2rs_compatibility_tools::value::url::parse_url(dsn.as_bytes())
            .map(|url| url.to_array())
        else {
            return Err(invalid_argument(
                "The given Doctrine Messenger DSN is invalid.".to_owned(),
            ));
        };

        let query = get(&params, "query").map_or_else(PhpArray::new, |q| {
            php2rs_compatibility_tools::value::vars::parse_str(string_of(q).as_bytes())
        });

        let mut configuration = PhpArray::new();
        configuration.insert(
            "connection",
            get(&params, "host").cloned().unwrap_or(Value::Null),
        );
        for source in [&query, options] {
            for (k, v) in source.iter() {
                if configuration.get(k).is_none() {
                    configuration.insert(k.clone(), v.clone());
                }
            }
        }
        for (k, v) in defaults {
            if get(&configuration, k).is_none() {
                configuration.insert(*k, v.clone());
            }
        }

        for (k, v) in defaults {
            let given = get(&configuration, k).cloned().unwrap_or(Value::Null);
            let value = match v {
                Value::Int(_) => filter(&given, FILTER_VALIDATE_INT).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the Doctrine Messenger transport must be an integer."
                    ))
                })?,
                Value::Bool(_) => filter(&given, FILTER_VALIDATE_BOOL).ok_or_else(|| {
                    invalid_argument(format!(
                        "Option \"{k}\" of the Doctrine Messenger transport must be a boolean."
                    ))
                })?,
                _ => given,
            };
            configuration.insert(*k, value);
        }

        let allowed = defaults
            .iter()
            .map(|(k, _)| *k)
            .collect::<Vec<_>>()
            .join(", ");
        // check for extra keys in options
        let options_extra_keys = extra_keys(options, defaults);
        if !options_extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "Unknown option found: [{}]. Allowed options are [{allowed}].",
                options_extra_keys.join(", ")
            )));
        }

        // check for extra keys in options
        let query_extra_keys = extra_keys(&query, defaults);
        if !query_extra_keys.is_empty() {
            return Err(invalid_argument(format!(
                "Unknown option found in DSN: [{}]. Allowed options are [{allowed}].",
                query_extra_keys.join(", ")
            )));
        }

        Ok(configuration)
    }

    /// `getInsertSql($rows)`.
    fn get_insert_sql(&self, rows: usize) -> Result<String> {
        let mut query_builder = self.driver_connection.create_query_builder();
        query_builder.insert(&self.table_name());
        query_builder.values(&[
            ("body", "?"),
            ("headers", "?"),
            ("queue_name", "?"),
            ("created_at", "?"),
            ("available_at", "?"),
        ]);
        let mut sql = query_builder.get_sql()?;

        sql.push_str(&", (?, ?, ?, ?, ?)".repeat(rows.saturating_sub(1)));
        Ok(sql)
    }

    /// `getInsertParameters($now, $body, $headers, $delay)`.
    fn get_insert_parameters(
        &self,
        now: &DateTimeImmutable,
        message: &NewMessage,
    ) -> Result<Vec<Value>> {
        let mut available_at = add_microseconds(now, message.delay.saturating_mul(1000));

        if 0 < message.delay && 0 != available_at.microsecond() {
            // "available_at" is stored with second precision, so a truncated instant would make
            // the message available before the delay elapsed
            available_at = add_microseconds(&available_at, 1_000_000);
        }

        let headers = encode_headers(&message.headers)?;

        Ok(vec![
            Value::String(message.body.clone()),
            Value::from(headers),
            Value::from(self.option("queue_name").as_str()),
            now.clone().object(),
            available_at.object(),
        ])
    }

    /// `send()`.
    fn do_send(&self, message: &NewMessage) -> Result<String> {
        let parameters = list(self.get_insert_parameters(&now_utc(), message)?);

        self.execute_insert(&|| self.insert(&self.get_insert_sql(1)?, &parameters))
    }

    /// `sendBatch()`.
    fn do_send_batch(&self, messages: &[(Key, NewMessage)]) -> Result<Vec<(Key, String)>> {
        let now = now_utc();
        let platform = self.platform_kind();

        if !matches!(
            platform,
            PlatformKind::MySql
                | PlatformKind::PostgreSql
                | PlatformKind::Sqlite
                | PlatformKind::SqlServer
        ) {
            let sql = self.get_insert_sql(1)?;

            return self.execute_insert(&|| {
                messages
                    .iter()
                    .map(|(key, message)| {
                        let parameters = list(self.get_insert_parameters(&now, message)?);
                        Ok((key.clone(), self.insert(&sql, &parameters)?))
                    })
                    .collect()
            });
        }

        let mut batches: Vec<InsertBatch> = Vec::new();
        let mut batch = InsertBatch::default();

        for (key, message) in messages {
            let parameters = self.get_insert_parameters(&now, message)?;
            let size: usize = parameters.iter().take(2).map(string_length).sum();

            if !batch.keys.is_empty()
                && (MAX_BATCH_ROWS == batch.keys.len() || MAX_BATCH_SIZE < batch.size + size)
            {
                batches.push(std::mem::take(&mut batch));
            }

            batch.keys.push(key.clone());
            batch.parameters.extend(parameters);
            batch.size += size;
        }

        batches.push(batch);

        self.execute_insert(&|| {
            let mut ids = Vec::new();

            for batch in &batches {
                let sql = self.get_insert_sql(batch.keys.len())?;
                let parameters = list(batch.parameters.clone());
                let types = types(&INSERT_TYPES.repeat(batch.keys.len()));

                if platform == PlatformKind::PostgreSql {
                    let inserted = self.driver_connection.fetch_first_column(
                        &format!("{sql} RETURNING id"),
                        &parameters,
                        &types,
                    )?;
                    ids.extend(
                        batch
                            .keys
                            .iter()
                            .cloned()
                            .zip(inserted.iter().map(string_of)),
                    );
                } else {
                    self.driver_connection
                        .execute_statement(&sql, &parameters, &types)?;
                }
            }

            Ok(ids)
        })
    }

    /// `closeIfDisconnected()`.
    fn do_close_if_disconnected(&self) -> Result<bool> {
        let answer = self
            .driver_connection
            .get_database_platform()
            .and_then(|platform| {
                self.driver_connection.execute_query(
                    &platform.get_dummy_select_sql("1"),
                    &PhpArray::new(),
                    &ParameterTypes::new(),
                )
            });
        match answer {
            Ok(_) => Ok(false),
            Err(e) if e.is_a(DBAL_EXCEPTION) => {
                self.driver_connection.close();

                Ok(true)
            }
            Err(e) => Err(e),
        }
    }

    /// `findAllInBatches()`: see
    /// [`ConnectionInterface::find_all_in_batches`].
    pub fn find_all_in_batches(&self) -> Batches<'_> {
        Batches {
            connection: self,
            state: BatchState::NotStarted,
            rows: Vec::new().into_iter(),
        }
    }

    fn platform_kind(&self) -> PlatformKind {
        self.driver_connection
            .get_database_platform()
            .map_or(PlatformKind::Other, |p| PlatformKind::of(p.as_ref()))
    }

    /// `get()`.
    fn do_get(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>> {
        loop {
            self.driver_connection.begin_transaction()?;
            match self.get_in_transaction(fetch_size) {
                Ok(envelopes) => return Ok(envelopes),
                Err(e) => {
                    if self.driver_connection.is_transaction_active() {
                        self.driver_connection.roll_back()?;
                    }

                    if self.state().auto_setup && e.is_a(TABLE_NOT_FOUND_EXCEPTION) {
                        self.setup_missing_table()?;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    fn get_in_transaction(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>> {
        let mut query = self.create_available_messages_query_builder();
        query.order_by("available_at", Some("ASC"));
        query.set_max_results(Some(fetch_size));

        let oracle = self.platform_kind() == PlatformKind::Oracle;
        if oracle {
            query.select(&["m.id"]);
        }

        // Append pessimistic write lock to FROM clause if db platform supports it
        let mut sql = query.get_sql()?;

        // Wrap the rownum query in a sub-query to allow writelocks without ORA-02014 error
        if oracle {
            let mut wrapped = self.create_query_builder("w");
            wrapped.r#where(&format!(
                "w.id IN ({})",
                sql.replace("SELECT a.* FROM", "SELECT a.id FROM")
            ));
            wrapped.set_parameters(query.get_parameters(), query.get_parameter_types());
            sql = wrapped.get_sql()?;
            query = wrapped;
        }

        let sql = add_lock_mode(query.as_mut(), sql);

        let doctrine_envelopes = self
            .execute_query(&sql, &query.get_parameters(), &query.get_parameter_types())?
            .fetch_all_associative()?;

        if doctrine_envelopes.is_empty() {
            self.driver_connection.commit()?;
            self.state().queue_emptied_at = Some(now_ms());

            return Ok(None);
        }
        // Postgres can "group" notifications having the same channel and payload
        // We need to be sure to empty the queue before blocking again
        self.state().queue_emptied_at = None;

        let doctrine_envelopes: Vec<PhpArray> = doctrine_envelopes
            .into_iter()
            .map(decode_envelope_headers)
            .collect();

        let now = now_utc();

        let mut query_builder = self.driver_connection.create_query_builder();
        query_builder.update(&self.table_name());
        query_builder.set("delivered_at", "?");
        if 1 == doctrine_envelopes.len() {
            query_builder.r#where("id = ?");

            self.execute_statement(
                &query_builder.get_sql()?,
                &list(vec![
                    now.object(),
                    get(&doctrine_envelopes[0], "id")
                        .cloned()
                        .unwrap_or(Value::Null),
                ]),
                &types(&[Types::DATETIME_IMMUTABLE]),
            )?;
        } else {
            let ids = list(
                doctrine_envelopes
                    .iter()
                    .map(|e| get(e, "id").cloned().unwrap_or(Value::Null))
                    .collect(),
            );
            query_builder.r#where("id IN (?)");

            let mut parameter_types = types(&[Types::DATETIME_IMMUTABLE]);
            parameter_types.insert(
                Key::Int(1),
                WrapperParameterType::from(ArrayParameterType::String),
            );
            self.execute_statement(
                &query_builder.get_sql()?,
                &list(vec![now.object(), Value::Array(ids)]),
                &parameter_types,
            )?;
        }

        self.driver_connection.commit()?;

        Ok(Some(doctrine_envelopes))
    }

    fn delete(&self, id: &str) -> Result<bool> {
        let mut criteria = PhpArray::new();
        criteria.insert("id", Value::from(id));
        self.driver_connection
            .delete(&self.table_name(), &criteria)
            .map(|deleted| deleted > 0)
            .map_err(|e| if e.is_a(DBAL_EXCEPTION) { wrap(e) } else { e })
    }

    /// `keepalive()`.
    fn do_keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        // Check if the redeliver timeout is smaller than the keepalive interval
        let redeliver_timeout = get(&self.configuration, "redeliver_timeout")
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
        if let Some(seconds) = seconds
            && redeliver_timeout < seconds
        {
            return Err(transport(
                format!(
                    "Doctrine redeliver_timeout ({redeliver_timeout}s) cannot be smaller than the keepalive interval ({seconds}s)."
                ),
                None,
            ));
        }

        // No transaction here: the keepalive runs from a SIGALRM handler that can interrupt the
        // connection between the driver call and the nesting-level update, where beginTransaction()
        // would issue a SAVEPOINT against an idle session and corrupt the nesting state.
        let run = || -> Result<i64> {
            let mut query_builder = self.driver_connection.create_query_builder();
            query_builder.update(&self.table_name());
            query_builder.set("delivered_at", "?");
            query_builder.r#where("id = ?");
            self.execute_statement(
                &query_builder.get_sql()?,
                &list(vec![now_utc().object(), Value::from(id)]),
                &types(&[Types::DATETIME_IMMUTABLE]),
            )
        };
        run().map(drop).map_err(wrap)
    }

    /// `setup()`.
    pub(crate) fn do_setup(&self) -> Result<()> {
        let configuration = self.driver_connection.get_configuration();
        let asset_filter = configuration.get_schema_assets_filter();
        let table_name = self.table_name();
        configuration.set_schema_assets_filter(Arc::new(move |name: &str| {
            // SchemaAssetsFilter needs to match the messenger table name and also the messenger sequence name to make $schemaDiff work correctly in updateSchema()
            // This may also work for other databases if their sequence name is suffixed with '_seq', '_id_seq' or similar.
            name.starts_with(table_name.as_str()) // MESSENGER_MESSAGES*
        }));

        let updated = self.update_schema();
        configuration.set_schema_assets_filter(asset_filter);
        updated?;

        self.state().auto_setup = false;
        Ok(())
    }

    /// The date before which a delivery has timed out at `now`.
    fn redeliver_limit(&self, now: &DateTimeImmutable) -> DateTimeImmutable {
        let redeliver_timeout = get(&self.configuration, "redeliver_timeout")
            .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
        add_microseconds(now, -redeliver_timeout.saturating_mul(1_000_000))
    }

    fn create_available_messages_query_builder(&self) -> Box<dyn QueryBuilderInterface> {
        let now = now_utc();
        let redeliver_limit = self.redeliver_limit(&now);

        let mut query_builder = self.create_query_builder("m");
        query_builder.r#where("m.queue_name = ?");
        query_builder.and_where("m.delivered_at is null OR m.delivered_at < ?");
        query_builder.and_where("m.available_at <= ?");
        query_builder.set_parameters(
            list(vec![
                Value::from(self.option("queue_name").as_str()),
                redeliver_limit.object(),
                now.object(),
            ]),
            types(&[
                Types::STRING,
                Types::DATETIME_IMMUTABLE,
                Types::DATETIME_IMMUTABLE,
            ]),
        );
        query_builder
    }

    fn create_query_builder(&self, alias: &str) -> Box<dyn QueryBuilderInterface> {
        let mut query_builder = self.driver_connection.create_query_builder();
        query_builder.from(&self.table_name(), Some(alias));

        let alias = format!("{alias}.");

        if !matches!(
            self.platform_kind(),
            PlatformKind::Firebird | PlatformKind::Oracle
        ) {
            query_builder.select(&[&format!("{alias}*")]);
            return query_builder;
        }

        // Oracle databases use UPPER CASE on tables and column identifiers.
        // Column alias is added to force the result to be lowercase even when the actual field is all caps.

        query_builder.select(&[&format!(
            "{alias}id AS \"id\", body AS \"body\", headers AS \"headers\", queue_name AS \"queue_name\", created_at AS \"created_at\", available_at AS \"available_at\", delivered_at AS \"delivered_at\""
        )
        .replace(", ", &format!(", {alias}"))]);
        query_builder
    }

    /// `setupMissingTable()`: another process can create the table at the
    /// same time.
    fn setup_missing_table(&self) -> Result<()> {
        let Err(e) = self.do_setup() else {
            return Ok(());
        };
        if !e.is_a(DBAL_EXCEPTION) {
            return Err(e);
        }

        match self.driver_connection.execute_query(
            &format!("SELECT 1 FROM {} WHERE 1 = 0", self.table_name()),
            &PhpArray::new(),
            &ParameterTypes::new(),
        ) {
            Ok(_) => {
                self.state().auto_setup = false;
                Ok(())
            }
            Err(missing) if missing.is_a(DBAL_EXCEPTION) => Err(e),
            Err(other) => Err(other),
        }
    }

    fn execute_query(
        &self,
        sql: &str,
        parameters: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<Box<dyn DbalResult>> {
        match self.driver_connection.execute_query(sql, parameters, types) {
            Err(e) if e.is_a(TABLE_NOT_FOUND_EXCEPTION) => {
                if !self.state().auto_setup || self.driver_connection.is_transaction_active() {
                    return Err(e);
                }
            }
            other => return other,
        }

        self.setup_missing_table()?;

        self.driver_connection.execute_query(sql, parameters, types)
    }

    /// `executeStatement()`.
    pub(crate) fn execute_statement(
        &self,
        sql: &str,
        parameters: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64> {
        match self
            .driver_connection
            .execute_statement(sql, parameters, types)
        {
            Err(e) if e.is_a(TABLE_NOT_FOUND_EXCEPTION) => {
                if !self.state().auto_setup || self.driver_connection.is_transaction_active() {
                    return Err(e);
                }
            }
            other => return other,
        }

        self.setup_missing_table()?;

        self.driver_connection
            .execute_statement(sql, parameters, types)
    }

    /// `executeInsert($insert)`: runs `insert` in a transaction, and sets
    /// the table up when it does not exist.
    fn execute_insert<T>(&self, insert: &dyn Fn() -> Result<T>) -> Result<T> {
        loop {
            self.driver_connection.begin_transaction()?;

            match self.insert_in_transaction(insert) {
                Ok(result) => return Ok(result),
                Err(e) => {
                    if self.driver_connection.is_transaction_active() {
                        self.driver_connection.roll_back()?;
                    }

                    // handle setup after transaction is no longer open
                    if self.state().auto_setup && e.is_a(TABLE_NOT_FOUND_EXCEPTION) {
                        self.setup_missing_table()?;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    fn insert_in_transaction<T>(&self, insert: &dyn Fn() -> Result<T>) -> Result<T> {
        let result = insert()?;

        if self.platform_kind() == PlatformKind::PostgreSql {
            self.driver_connection.execute_statement(
                "SELECT pg_notify(?, ?)",
                &list(vec![
                    Value::from(self.table_name().as_str()),
                    Value::from(self.option("queue_name").as_str()),
                ]),
                &ParameterTypes::new(),
            )?;
        }

        self.driver_connection.commit()?;

        Ok(result)
    }

    /// `insert($sql, $parameters, $types)`: inserts one message and gives
    /// its id.
    fn insert(&self, sql: &str, parameters: &PhpArray) -> Result<String> {
        let types = types(&INSERT_TYPES);
        let id = match self.platform_kind() {
            // Use PostgreSQL RETURNING clause instead of lastInsertId() to get the
            // inserted id in one operation instead of two.
            PlatformKind::PostgreSql => self
                .driver_connection
                .fetch_first_column(&format!("{sql} RETURNING id"), parameters, &types)?
                .into_iter()
                .next()
                .filter(Value::is_truthy)
                .ok_or_else(|| {
                    transport(
                        "no id was returned by PostgreSQL from RETURNING clause.",
                        None,
                    )
                })?,
            PlatformKind::Oracle => {
                let sequence_name = format!("{}{ORACLE_SEQUENCES_SUFFIX}", self.table_name());

                self.driver_connection
                    .execute_statement(sql, parameters, &types)?;

                let id = self
                    .driver_connection
                    .fetch_one(&format!("SELECT {sequence_name}.CURRVAL FROM DUAL"))?
                    .map_or(0, |v| php2rs_compatibility_tools::value::ops::to_int(&v));
                if 0 == id {
                    return Err(transport(
                        format!("no id was returned by Oracle from sequence: {sequence_name}"),
                        None,
                    ));
                }
                Value::Int(id)
            }
            _ => {
                self.driver_connection
                    .execute_statement(sql, parameters, &types)?;

                let id = self.driver_connection.last_insert_id()?;
                if !id.is_truthy() {
                    return Err(transport(
                        "lastInsertId() returned false, no id was returned.",
                        None,
                    ));
                }
                id
            }
        };

        Ok(string_of(&id))
    }

    fn get_schema(&self) -> Result<Schema> {
        let config = self
            .driver_connection
            .create_schema_manager()?
            .create_schema_config()?;
        let schema = Schema::new(Vec::new(), Vec::new(), Some(config), &[])
            .map_err(DbalThrowable::throwable)?;
        self.add_table_to_schema(&schema)
    }

    fn add_table_to_schema(&self, schema: &Schema) -> Result<Schema> {
        let mut oracle_sequence_name = None;

        // We need to create a sequence for Oracle and set the id column to get the correct nextval
        if self.platform_kind() == PlatformKind::Oracle {
            let server_version = self
                .driver_connection
                .execute_query(
                    "SELECT version FROM product_component_version WHERE product LIKE 'Oracle Database%'",
                    &PhpArray::new(),
                    &ParameterTypes::new(),
                )?
                .fetch_one()?
                .map_or_else(String::new, |v| string_of(&v));
            if php2rs_compatibility_tools::value::version::version_compare(
                server_version.as_bytes(),
                b"12.1.0",
            ) >= 0
            {
                oracle_sequence_name =
                    Some(format!("{}{ORACLE_SEQUENCES_SUFFIX}", self.table_name()));
            }
        }

        let mut editor = schema
            .edit()
            .add_table(self.build_schema_table(oracle_sequence_name.as_deref())?);
        if let Some(name) = &oracle_sequence_name {
            editor = editor.add_sequence(Sequence::new(name));
        }

        editor.create().map_err(DbalThrowable::throwable)
    }

    fn build_schema_table(&self, oracle_sequence_name: Option<&str>) -> Result<Table> {
        let table_name = self.table_name();
        let build = || {
            let mut id_editor = Column::editor()
                .set_unquoted_name("id")
                .set_type_name(Types::BIGINT)
                .set_not_null(true);

            if let Some(name) = oracle_sequence_name {
                // disable the creation of SEQUENCE and TRIGGER, use the sequence's nextval as default instead
                id_editor = id_editor
                    .set_autoincrement(false)
                    .set_default_value(Value::from(format!("{name}.nextval").as_str()));
            } else {
                id_editor = id_editor.set_autoincrement(true);
            }

            let mut options = PhpArray::new();
            options.insert(TABLE_OPTION_NAME, Value::from(table_name.as_str()));

            let datetime = |name: &str, not_null: bool| {
                Column::editor()
                    .set_unquoted_name(name)
                    .set_type_name(Types::DATETIME_IMMUTABLE)
                    .set_not_null(not_null)
                    .create()
            };

            Table::editor()
                .set_unquoted_name(&table_name, None)
                // add an internal option to mark that we created this & the non-namespaced table name
                .set_options(options)
                .add_column(id_editor.create()?)
                .add_column(
                    Column::editor()
                        .set_unquoted_name("body")
                        .set_type_name(Types::TEXT)
                        .set_not_null(true)
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name("headers")
                        .set_type_name(Types::TEXT)
                        .set_not_null(true)
                        .create()?,
                )
                // MySQL 5.6 only supports 191 characters on an indexed column in utf8mb4 mode
                .add_column(
                    Column::editor()
                        .set_unquoted_name("queue_name")
                        .set_type_name(Types::STRING)
                        .set_length(Some(190))
                        .set_not_null(true)
                        .create()?,
                )
                .add_column(datetime("created_at", true)?)
                .add_column(datetime("available_at", true)?)
                .add_column(datetime("delivered_at", false)?)
                .add_primary_key_constraint(PrimaryKeyConstraint::new(
                    None,
                    vec![UnqualifiedName::unquoted("id")?],
                    true,
                )?)
                .add_index(
                    Index::editor()
                        .add_unquoted_column_name("queue_name", None)
                        .add_unquoted_column_name("available_at", None)
                        .add_unquoted_column_name("delivered_at", None)
                        .add_unquoted_column_name("id", None),
                )
                .create()
        };
        build().map_err(DbalThrowable::throwable)
    }

    fn update_schema(&self) -> Result<()> {
        let schema_manager = self.driver_connection.create_schema_manager()?;

        let schema_diff = schema_manager
            .compare_schemas(&schema_manager.introspect_schema()?, &self.get_schema()?)?;
        let platform = self.driver_connection.get_database_platform()?;
        let dbal = DbalThrowable::throwable;
        let execute = |sql: &str| {
            self.driver_connection
                .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
        };

        if platform.supports_schemas() {
            for schema in schema_diff.get_created_schemas() {
                execute(&platform.get_create_schema_sql(schema).map_err(dbal)?)?;
            }
        }

        if platform.supports_sequences() {
            for sequence in schema_diff.get_altered_sequences() {
                execute(&platform.get_alter_sequence_sql(sequence).map_err(dbal)?)?;
            }

            for sequence in schema_diff.get_created_sequences() {
                execute(&platform.get_create_sequence_sql(sequence).map_err(dbal)?)?;
            }
        }

        for sql in platform
            .get_create_tables_sql(schema_diff.get_created_tables())
            .map_err(dbal)?
        {
            execute(&sql)?;
        }

        for table_diff in schema_diff.get_altered_tables() {
            for sql in platform.get_alter_table_sql(table_diff).map_err(dbal)? {
                execute(&sql)?;
            }
        }

        Ok(())
    }
}

/// `strlen($value)`.
fn string_length(value: &Value) -> usize {
    match value {
        Value::String(s) => s.as_bytes().len(),
        _ => 0,
    }
}

/// The rows of one `INSERT` of a batch.
#[derive(Default)]
struct InsertBatch {
    keys: Vec<Key>,
    parameters: Vec<Value>,
    size: usize,
}

/// The position of a listing in batches after the last message read.
struct Position {
    available_at: Value,
    delivered_at: Value,
    id: Value,
}

/// How far a listing in batches is.
enum BatchState {
    NotStarted,
    Reading {
        now: DateTimeImmutable,
        max_id: Value,
        /// Whether it lists the messages whose delivery timed out.
        delivery_timed_out: bool,
        /// The last message of a full batch; `None` when the listing has
        /// no more batches.
        last: Option<Position>,
    },
    Done,
}

/// The messages of [`Connection::find_all_in_batches`]: a batch is read
/// when the messages of the previous one are consumed.
pub struct Batches<'a> {
    connection: &'a Connection,
    state: BatchState,
    rows: std::vec::IntoIter<PhpArray>,
}

impl Batches<'_> {
    /// Reads the next batch. `false` when the listing is over.
    fn read(&mut self) -> Result<bool> {
        // a failed read ends the listing
        match std::mem::replace(&mut self.state, BatchState::Done) {
            BatchState::NotStarted => {
                let now = now_utc();
                let mut query_builder = self.connection.create_query_builder("m");
                query_builder.select(&["MAX(m.id)"]);
                let max_id = self
                    .connection
                    .execute_query(
                        &query_builder.get_sql()?,
                        &PhpArray::new(),
                        &ParameterTypes::new(),
                    )?
                    .fetch_one()?
                    .unwrap_or(Value::Bool(false));
                if max_id.is_null() {
                    return Ok(false);
                }

                self.read_first(now, max_id, false)?;
            }
            BatchState::Reading {
                now,
                max_id,
                delivery_timed_out,
                last: Some(last),
            } => self.read_next(now, max_id, delivery_timed_out, &last)?,
            BatchState::Reading {
                now,
                max_id,
                delivery_timed_out: false,
                last: None,
            } => self.read_first(now, max_id, true)?,
            BatchState::Reading { .. } | BatchState::Done => return Ok(false),
        }

        Ok(true)
    }

    /// The first query of the messages that were never delivered, or of
    /// the ones whose delivery timed out.
    fn read_first(
        &mut self,
        now: DateTimeImmutable,
        max_id: Value,
        delivery_timed_out: bool,
    ) -> Result<()> {
        let rows = self.query(
            &now,
            &max_id,
            delivery_timed_out,
            &[],
            self.order_by(delivery_timed_out, true),
            Vec::new(),
            LISTING_BATCH_SIZE,
        )?;
        self.keep(now, max_id, delivery_timed_out, rows);
        Ok(())
    }

    /// The batch after `last`: the messages with the same dates first.
    fn read_next(
        &mut self,
        now: DateTimeImmutable,
        max_id: Value,
        delivery_timed_out: bool,
        last: &Position,
    ) -> Result<()> {
        let Position {
            available_at,
            delivered_at,
            id,
        } = last;
        let order_by = self.order_by(delivery_timed_out, false);
        // the next batches are read in the order of the index, so the database does not sort the messages that have the same "available_at"
        let same_available_at: Vec<(&[&str], &str, Vec<Value>)> = if delivery_timed_out {
            vec![
                (
                    &["m.available_at = ?", "m.delivered_at = ?", "m.id > ?"],
                    "m.id",
                    vec![available_at.clone(), delivered_at.clone(), id.clone()],
                ),
                (
                    &["m.available_at = ?", "m.delivered_at > ?"],
                    order_by,
                    vec![available_at.clone(), delivered_at.clone()],
                ),
            ]
        } else {
            vec![(
                &["m.delivered_at IS NULL", "m.available_at = ?", "m.id > ?"],
                order_by,
                vec![available_at.clone(), id.clone()],
            )]
        };

        let mut rows = Vec::new();
        for (conditions, order_by, values) in same_available_at {
            let limit = LISTING_BATCH_SIZE - rows.len();
            rows.extend(self.query(
                &now,
                &max_id,
                delivery_timed_out,
                conditions,
                order_by,
                values,
                limit,
            )?);
            if LISTING_BATCH_SIZE == rows.len() {
                break;
            }
        }
        if rows.len() < LISTING_BATCH_SIZE {
            let limit = LISTING_BATCH_SIZE - rows.len();
            rows.extend(self.query(
                &now,
                &max_id,
                delivery_timed_out,
                &["m.available_at > ?"],
                self.order_by(delivery_timed_out, true),
                vec![available_at.clone()],
                limit,
            )?);
        }

        self.keep(now, max_id, delivery_timed_out, rows);
        Ok(())
    }

    /// The `ORDER BY` of a query, `by_date` when its messages have
    /// different `available_at`.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "two independent facts of the query"
    )]
    fn order_by(&self, delivery_timed_out: bool, by_date: bool) -> &'static str {
        // MySQL sorts the messages when "delivered_at" is in the ORDER BY, PostgreSQL and Oracle when it is not
        let by_id_only =
            !delivery_timed_out && self.connection.platform_kind() == PlatformKind::MySql;
        match (by_date, by_id_only) {
            (true, true) => "m.available_at, m.id",
            (true, false) => "m.available_at, m.delivered_at, m.id",
            (false, true) => "m.id",
            (false, false) => "m.delivered_at, m.id",
        }
    }

    /// The messages that match `conditions` too, whose parameters are
    /// `values`.
    #[expect(
        clippy::too_many_arguments,
        reason = "the parts of upstream's query builders"
    )]
    fn query(
        &self,
        now: &DateTimeImmutable,
        max_id: &Value,
        delivery_timed_out: bool,
        conditions: &[&str],
        order_by: &str,
        values: Vec<Value>,
        limit: usize,
    ) -> Result<Vec<PhpArray>> {
        let connection = self.connection;
        let mut query_builder = connection.create_query_builder("m");
        query_builder.r#where("m.queue_name = ?");
        query_builder.and_where("m.available_at <= ?");
        query_builder.and_where("m.id <= ?");
        let mut parameters = vec![
            Value::from(connection.option("queue_name").as_str()),
            now.clone().object(),
            max_id.clone(),
        ];
        let mut parameter_types = vec![Types::STRING, Types::DATETIME_IMMUTABLE, Types::BIGINT];

        if delivery_timed_out {
            query_builder.and_where("m.delivered_at < ?");
            parameters.push(connection.redeliver_limit(now).object());
            parameter_types.push(Types::DATETIME_IMMUTABLE);
        } else if !conditions.contains(&"m.delivered_at IS NULL") {
            // SQLite sorts the messages that have the same "available_at" unless "delivered_at" is in the ORDER BY and its condition is not written "IS NULL"
            query_builder.and_where("NOT (m.delivered_at IS NOT NULL)");
        }

        for condition in conditions {
            query_builder.and_where(condition);
        }
        parameters.extend(values);
        query_builder.order_by(order_by, None);
        query_builder.set_max_results(i64::try_from(limit).ok());

        connection
            .execute_query(
                &query_builder.get_sql()?,
                &list(parameters),
                &types(&parameter_types),
            )?
            .fetch_all_associative()
    }

    /// Makes `rows` the current batch.
    fn keep(
        &mut self,
        now: DateTimeImmutable,
        max_id: Value,
        delivery_timed_out: bool,
        rows: Vec<PhpArray>,
    ) {
        let column = |row: &PhpArray, name: &str| get(row, name).cloned().unwrap_or(Value::Null);
        let last = rows
            .last()
            .filter(|_| rows.len() >= LISTING_BATCH_SIZE)
            .map(|row| Position {
                available_at: column(row, "available_at"),
                delivered_at: column(row, "delivered_at"),
                id: column(row, "id"),
            });
        self.rows = rows.into_iter();
        self.state = BatchState::Reading {
            now,
            max_id,
            delivery_timed_out,
            last,
        };
    }
}

impl Iterator for Batches<'_> {
    type Item = Result<PhpArray>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(row) = self.rows.next() {
                return Some(Ok(decode_envelope_headers(row)));
            }

            match self.read() {
                Ok(true) => {}
                Ok(false) => return None,
                Err(e) => return Some(Err(e)),
            }
        }
    }
}

/// `filter_var($value, $filter, FILTER_NULL_ON_FAILURE)`, `None` for
/// `null`.
fn filter(value: &Value, filter: i64) -> Option<Value> {
    filter_var(value, filter, &Value::Int(FILTER_NULL_ON_FAILURE))
        .ok()
        .filter(|v| !matches!(v, Value::Null))
}

/// `array_diff(array_keys($options), array_keys(static::DEFAULT_OPTIONS))`.
fn extra_keys(options: &PhpArray, defaults: &[(&'static str, Value)]) -> Vec<String> {
    options
        .keys()
        .map(|k| match k {
            Key::Int(i) => i.to_string(),
            Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        })
        .filter(|k| !defaults.iter().any(|(d, _)| d == k))
        .collect()
}

/// `addLockMode($query, $sql)`.
fn add_lock_mode(query: &mut dyn QueryBuilderInterface, sql: String) -> String {
    query.for_update(ConflictResolutionMode::SkipLocked);
    match query.get_sql() {
        Ok(sql) => sql,
        Err(e) if e.is_a(DBAL_EXCEPTION) => fall_back_to_for_update(query, sql),
        Err(_) => sql,
    }
}

/// `fallBackToForUpdate($query, $sql)`.
fn fall_back_to_for_update(query: &mut dyn QueryBuilderInterface, sql: String) -> String {
    query.for_update(ConflictResolutionMode::Ordinary);
    query.get_sql().unwrap_or(sql)
}

impl ConnectionInterface for Connection {
    fn reset(&self) {
        self.state().queue_emptied_at = None;
    }

    fn get_configuration(&self) -> PhpArray {
        self.configuration.clone()
    }

    fn send(&self, body: &PhpString, headers: &Value, delay: i64) -> Result<String> {
        self.do_send(&NewMessage {
            body: body.clone(),
            headers: headers.clone(),
            delay,
        })
    }

    fn send_batch(&self, messages: &[(Key, NewMessage)]) -> Result<Vec<(Key, String)>> {
        self.do_send_batch(messages)
    }

    fn close_if_disconnected(&self) -> Result<bool> {
        self.do_close_if_disconnected()
    }

    fn get(&self, fetch_size: i64) -> Result<Option<Vec<PhpArray>>> {
        self.do_get(fetch_size)
    }

    fn ack(&self, id: &str) -> Result<bool> {
        self.delete(id)
    }

    fn reject(&self, id: &str) -> Result<bool> {
        self.delete(id)
    }

    fn keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        self.do_keepalive(id, seconds)
    }

    fn setup(&self) -> Result<()> {
        self.do_setup()
    }

    fn get_message_count(&self) -> Result<i64> {
        let mut query_builder = self.create_available_messages_query_builder();
        query_builder.select(&["COUNT(m.id) AS message_count"]);
        query_builder.set_max_results(Some(1));

        Ok(self
            .execute_query(
                &query_builder.get_sql()?,
                &query_builder.get_parameters(),
                &query_builder.get_parameter_types(),
            )?
            .fetch_one()?
            .map_or(0, |v| php2rs_compatibility_tools::value::ops::to_int(&v)))
    }

    fn find_all(&self, limit: Option<i64>) -> Result<Vec<PhpArray>> {
        let mut query_builder = self.create_available_messages_query_builder();

        if limit.is_some() {
            query_builder.set_max_results(limit);
        }

        Ok(self
            .execute_query(
                &query_builder.get_sql()?,
                &query_builder.get_parameters(),
                &query_builder.get_parameter_types(),
            )?
            .fetch_all_associative()?
            .into_iter()
            .map(decode_envelope_headers)
            .collect())
    }

    fn find_all_in_batches(&self) -> Box<dyn Iterator<Item = Result<PhpArray>> + '_> {
        Box::new(Self::find_all_in_batches(self))
    }

    fn find(&self, id: &Value) -> Result<Option<PhpArray>> {
        // Some platforms cast malformed IDs to existing integer IDs, others fail on IDs that don't fit in a BIGINT.
        match id {
            Value::String(s) => {
                if !is_bigint_string(&String::from_utf8_lossy(s.as_bytes())) {
                    return Ok(None);
                }
            }
            Value::Int(_) => {}
            _ => return Ok(None),
        }

        let mut query_builder = self.create_query_builder("m");
        query_builder.r#where("m.id = ? and m.queue_name = ?");

        let data = self
            .execute_query(
                &query_builder.get_sql()?,
                &list(vec![
                    id.clone(),
                    Value::from(self.option("queue_name").as_str()),
                ]),
                &ParameterTypes::new(),
            )?
            .fetch_associative()?;

        Ok(data.map(decode_envelope_headers))
    }

    fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &dyn DbalConnection,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema> {
        if schema.has_table(&self.table_name()) {
            return Ok(schema);
        }

        let execute =
            |sql: &str| self.execute_statement(sql, &PhpArray::new(), &ParameterTypes::new());
        if !same_connection(for_connection, self.driver_connection.as_ref())
            && !is_same_database(&execute)
        {
            return Ok(schema);
        }

        self.add_table_to_schema(&schema)
    }
}
