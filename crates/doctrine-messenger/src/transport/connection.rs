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

use php_value::datetime::{DateTimeImmutable, Fields, TimeZone};
use php_value::filter::{
    FILTER_NULL_ON_FAILURE, FILTER_VALIDATE_BOOL, FILTER_VALIDATE_INT, filter_var,
};
use php_value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::query::ConflictResolutionMode;
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    Column, Index, PrimaryKeyConstraint, Schema, Sequence, Table,
};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{ArrayParameterType, ParameterTypes, WrapperParameterType};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};

use super::dbal::{
    DbalConnection, DbalResult, DbalThrowable, PlatformKind, QueryBuilderInterface,
    TABLE_NOT_FOUND_EXCEPTION, same_connection, types,
};

/// `Connection::ORACLE_SEQUENCES_SUFFIX`.
const ORACLE_SEQUENCES_SUFFIX: &str = "_seq";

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
    if e.is_a(super::dbal::DBAL_EXCEPTION) {
        wrap(e)
    } else {
        e
    }
}

/// `$value` of `$array[$key]`.
pub(crate) fn get<'a>(array: &'a PhpArray, key: &str) -> Option<&'a Value> {
    array.get(&Key::from(key))
}

/// `(string) $value`.
pub(crate) fn string_of(value: &Value) -> String {
    php_value::ops::to_string(value).map_or_else(
        |_| String::new(),
        |s| String::from_utf8_lossy(s.as_bytes()).into_owned(),
    )
}

/// A PHP list of `values`.
fn list(values: Vec<Value>) -> PhpArray {
    let mut list = PhpArray::new();
    for value in values {
        let _ = list.push(value);
    }
    list
}

/// `new \DateTimeImmutable('UTC')`.
pub(crate) fn now_utc() -> DateTimeImmutable {
    DateTimeImmutable::now(utc())
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC").unwrap_or_else(php_value::datetime::date_default_timezone_get)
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
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    now.as_secs_f64() * 1000.0
}

/// `json_decode($doctrineEnvelope['headers'], true)`.
fn decode_envelope_headers(mut doctrine_envelope: PhpArray) -> PhpArray {
    let headers = get(&doctrine_envelope, "headers").map_or_else(String::new, string_of);
    let decoded =
        php_value::json::decode_assoc(headers.as_bytes(), 512, false).unwrap_or(Value::Null);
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
        let Some(params) = php_value::url::parse_url(dsn.as_bytes()).map(|url| url.to_array())
        else {
            return Err(invalid_argument(
                "The given Doctrine Messenger DSN is invalid.".to_owned(),
            ));
        };

        let query = get(&params, "query").map_or_else(PhpArray::new, |q| {
            php_value::vars::parse_str(string_of(q).as_bytes())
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

    fn insert_sql(&self) -> Result<String> {
        let mut query_builder = self.driver_connection.create_query_builder();
        query_builder.insert(&self.table_name());
        query_builder.values(&[
            ("body", "?"),
            ("headers", "?"),
            ("queue_name", "?"),
            ("created_at", "?"),
            ("available_at", "?"),
        ]);
        query_builder.get_sql()
    }

    /// `send()`.
    fn do_send(&self, body: &PhpString, headers: &Value, delay: i64) -> Result<String> {
        let now = now_utc();
        let mut available_at = add_microseconds(&now, delay.saturating_mul(1000));

        if 0 < delay && 0 != available_at.microsecond() {
            // "available_at" is stored with second precision, so a truncated instant would make
            // the message available before the delay elapsed
            available_at = add_microseconds(&available_at, 1_000_000);
        }

        let sql = self.insert_sql()?;
        let headers = php_value::json::encode(headers, 0, 512)
            .ok()
            .and_then(|e| e.json)
            .map_or(Value::Bool(false), |json| Value::from(json.as_str()));

        self.execute_insert(
            &sql,
            &list(vec![
                Value::String(body.clone()),
                headers,
                Value::from(self.option("queue_name").as_str()),
                now.object(),
                available_at.object(),
            ]),
            &types(&[
                Types::STRING,
                Types::STRING,
                Types::STRING,
                Types::DATETIME_IMMUTABLE,
                Types::DATETIME_IMMUTABLE,
            ]),
        )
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
                        self.do_setup()?;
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
            .map_err(|e| {
                if e.is_a(super::dbal::DBAL_EXCEPTION) {
                    wrap(e)
                } else {
                    e
                }
            })
    }

    /// `keepalive()`.
    fn do_keepalive(&self, id: &str, seconds: Option<i64>) -> Result<()> {
        // Check if the redeliver timeout is smaller than the keepalive interval
        let redeliver_timeout =
            get(&self.configuration, "redeliver_timeout").map_or(0, php_value::ops::to_int);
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

    fn create_available_messages_query_builder(&self) -> Box<dyn QueryBuilderInterface> {
        let now = now_utc();
        let redeliver_timeout =
            get(&self.configuration, "redeliver_timeout").map_or(0, php_value::ops::to_int);
        let redeliver_limit = add_microseconds(&now, -redeliver_timeout.saturating_mul(1_000_000));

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

        self.do_setup()?;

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

        self.do_setup()?;

        self.driver_connection
            .execute_statement(sql, parameters, types)
    }

    fn execute_insert(
        &self,
        sql: &str,
        parameters: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<String> {
        let kind = self.platform_kind();
        // Use PostgreSQL RETURNING clause instead of lastInsertId() to get the
        // inserted id in one operation instead of two.
        let sql = if kind == PlatformKind::PostgreSql {
            format!("{sql} RETURNING id")
        } else {
            sql.to_owned()
        };

        loop {
            self.driver_connection.begin_transaction()?;

            match self.insert_in_transaction(kind, &sql, parameters, types) {
                Ok(id) => return Ok(id),
                Err(e) => {
                    if self.driver_connection.is_transaction_active() {
                        self.driver_connection.roll_back()?;
                    }

                    // handle setup after transaction is no longer open
                    if self.state().auto_setup && e.is_a(TABLE_NOT_FOUND_EXCEPTION) {
                        self.do_setup()?;
                        continue;
                    }

                    return Err(e);
                }
            }
        }
    }

    fn insert_in_transaction(
        &self,
        kind: PlatformKind,
        sql: &str,
        parameters: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<String> {
        let id = match kind {
            PlatformKind::PostgreSql => {
                let id = self
                    .driver_connection
                    .fetch_first_column(sql, parameters, types)?
                    .into_iter()
                    .next()
                    .filter(Value::is_truthy)
                    .ok_or_else(|| {
                        transport(
                            "no id was returned by PostgreSQL from RETURNING clause.",
                            None,
                        )
                    })?;

                self.driver_connection.execute_statement(
                    "SELECT pg_notify(?, ?)",
                    &list(vec![
                        Value::from(self.table_name().as_str()),
                        Value::from(self.option("queue_name").as_str()),
                    ]),
                    &ParameterTypes::new(),
                )?;
                id
            }
            PlatformKind::Oracle => {
                let sequence_name = format!("{}{ORACLE_SEQUENCES_SUFFIX}", self.table_name());

                self.driver_connection
                    .execute_statement(sql, parameters, types)?;

                let id = self
                    .driver_connection
                    .fetch_one(&format!("SELECT {sequence_name}.CURRVAL FROM DUAL"))?
                    .map_or(0, |v| php_value::ops::to_int(&v));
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
                    .execute_statement(sql, parameters, types)?;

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

        self.driver_connection.commit()?;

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
            if php_value::version::version_compare(server_version.as_bytes(), b"12.1.0") >= 0 {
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
        Err(e) if e.is_a(super::dbal::DBAL_EXCEPTION) => fall_back_to_for_update(query, sql),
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
        self.do_send(body, headers, delay)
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
            .map_or(0, |v| php_value::ops::to_int(&v)))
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
