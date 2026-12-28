//! Port of `Middleware\Debug\Query`: a query, its parameters and types,
//! its duration, and whether it ran on the primary database.
//!
//! The duration is shared with the [`super::DebugDataHolder`] entry of
//! the query (PHP stores `$query->getDuration(...)`), so a query stopped
//! after it was added has its duration. A clone has its own duration, as
//! PHP's `clone` gives a new object.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/Debug/Query.php

use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::connections::PrimaryReadReplicaConnection;
use php2rust_doctrine_dbal::logging::parameter_type_value;
use php2rust_doctrine_dbal::{Connection, ParameterType};

/// `hrtime(true)`: nanoseconds of a monotonic clock. Under a mocked clock
/// (`php2rs_compatibility_tools::value::clock`), symfony/phpunit-bridge's `ClockMock::hrtime(true)`:
/// the mocked seconds, then the nanoseconds of their fraction on nine
/// digits.
#[must_use]
pub fn hrtime() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    if php2rs_compatibility_tools::value::clock::is_mocked() {
        let now = php2rs_compatibility_tools::value::clock::microtime();
        #[expect(
            clippy::cast_possible_truncation,
            reason = "ClockMock formats (int) $now and the nanoseconds with %d"
        )]
        let (seconds, nanoseconds) = (now as i64, ((now - now.trunc()) * 1e9) as i64);
        return format!("{seconds}{nanoseconds:09}").parse().unwrap_or(0);
    }
    i64::try_from(START.get_or_init(Instant::now).elapsed().as_nanos()).unwrap_or(i64::MAX)
}

/// A parameter type as PHP holds it: a `ParameterType` case or an int.
pub fn parameter_type(r#type: ParameterType) -> Value {
    parameter_type_value(r#type)
}

/// What `stop()` sets: `$duration` and `$ranOnPrimary`.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Outcome {
    pub(crate) duration: Option<f64>,
    pub(crate) ran_on_primary: Option<bool>,
}

/// `Query`.
pub struct Query {
    sql: String,
    params: PhpArray,
    types: PhpArray,
    start: Option<i64>,
    outcome: Arc<Mutex<Outcome>>,
    connection: Option<Arc<Connection>>,
}

impl std::fmt::Debug for Query {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Query")
            .field("sql", &self.sql)
            .field("params", &self.params)
            .field("types", &self.types)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

impl Clone for Query {
    /// `clone $query`: a new object, with its own duration.
    fn clone(&self) -> Self {
        Self {
            sql: self.sql.clone(),
            params: self.params.clone(),
            types: self.types.clone(),
            start: self.start,
            outcome: Arc::new(Mutex::new(*self.lock_outcome())),
            connection: self.connection.clone(),
        }
    }
}

impl Query {
    /// `new Query($sql)`.
    #[must_use]
    pub fn new(sql: &str) -> Self {
        Self {
            sql: sql.to_owned(),
            params: PhpArray::new(),
            types: PhpArray::new(),
            start: None,
            outcome: Arc::default(),
            connection: None,
        }
    }

    /// `new Query($sql, $connection)`: the connection tells whether the
    /// query ran on the primary database.
    #[must_use]
    pub fn with_connection(sql: &str, connection: Option<Arc<Connection>>) -> Self {
        Self {
            connection,
            ..Self::new(sql)
        }
    }

    fn lock_outcome(&self) -> std::sync::MutexGuard<'_, Outcome> {
        self.outcome.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `start()`.
    pub fn start(&mut self) {
        self.start = Some(hrtime());
    }

    /// `stop()`: the duration in seconds since `start()`, and whether a
    /// primary/read-replica connection is on its primary database.
    pub fn stop(&self) {
        if let Some(start) = self.start {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP divides the int nanoseconds by 1e9 as a float"
            )]
            let duration = (hrtime() - start) as f64 / 1e9;
            let ran_on_primary = self
                .connection
                .as_ref()
                .filter(|connection| connection.instance_of(PrimaryReadReplicaConnection::CLASS))
                .map(|connection| connection.is_connected_to_primary());
            let mut outcome = self.lock_outcome();
            outcome.duration = Some(duration);
            if ran_on_primary.is_some() {
                outcome.ran_on_primary = ran_on_primary;
            }
        }
    }

    /// `setValue($param, $value, $type)`: numeric indexes start at 0 in
    /// the profiler.
    pub fn set_value(&mut self, param: &Key, value: Value, r#type: Value) {
        let index = match param {
            Key::Int(position) => Key::Int(position - 1),
            Key::Str(_) => param.clone(),
        };
        self.params.insert(index.clone(), value);
        self.types.insert(index, r#type);
    }

    /// `setValues($values)`: each as a `ParameterType::STRING`.
    pub fn set_values(&mut self, values: &PhpArray) {
        for (param, value) in values.iter() {
            self.set_value(param, value.clone(), parameter_type(ParameterType::String));
        }
    }

    /// `getSql()`.
    #[must_use]
    pub fn get_sql(&self) -> &str {
        &self.sql
    }

    /// `getParams()`.
    #[must_use]
    pub fn get_params(&self) -> &PhpArray {
        &self.params
    }

    /// `getTypes()`.
    #[must_use]
    pub fn get_types(&self) -> &PhpArray {
        &self.types
    }

    /// `getDuration()`: the duration in seconds.
    #[must_use]
    pub fn get_duration(&self) -> Option<f64> {
        self.lock_outcome().duration
    }

    /// `ranOnPrimary()`: `None` for a connection without replicas.
    #[must_use]
    pub fn ran_on_primary(&self) -> Option<bool> {
        self.lock_outcome().ran_on_primary
    }

    /// What `getDuration(...)` and `ranOnPrimary(...)` read, also once
    /// `stop()` set it.
    pub(crate) fn outcome_cell(&self) -> Arc<Mutex<Outcome>> {
        Arc::clone(&self.outcome)
    }
}
