//! Port of `Middleware\Debug\Query`: a query, its parameters and types,
//! and its duration.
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

use php_value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::ParameterType;
use php2rust_doctrine_dbal::logging::parameter_type_value;

/// `hrtime(true)`: nanoseconds of a monotonic clock. Under a mocked clock
/// (`php_value::clock`), symfony/phpunit-bridge's `ClockMock::hrtime(true)`:
/// the mocked seconds, then the nanoseconds of their fraction on nine
/// digits.
#[must_use]
pub fn hrtime() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    if php_value::clock::is_mocked() {
        let now = php_value::clock::microtime();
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

/// `Query`.
#[derive(Debug)]
pub struct Query {
    sql: String,
    params: PhpArray,
    types: PhpArray,
    start: Option<i64>,
    duration: Arc<Mutex<Option<f64>>>,
}

impl Clone for Query {
    /// `clone $query`: a new object, with its own duration.
    fn clone(&self) -> Self {
        Self {
            sql: self.sql.clone(),
            params: self.params.clone(),
            types: self.types.clone(),
            start: self.start,
            duration: Arc::new(Mutex::new(*self.lock_duration())),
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
            duration: Arc::new(Mutex::new(None)),
        }
    }

    fn lock_duration(&self) -> std::sync::MutexGuard<'_, Option<f64>> {
        self.duration.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `start()`.
    pub fn start(&mut self) {
        self.start = Some(hrtime());
    }

    /// `stop()`: the duration in seconds since `start()`.
    pub fn stop(&self) {
        if let Some(start) = self.start {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP divides the int nanoseconds by 1e9 as a float"
            )]
            let duration = (hrtime() - start) as f64 / 1e9;
            *self.lock_duration() = Some(duration);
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
        *self.lock_duration()
    }

    /// What `getDuration(...)` reads: the duration, also once it is set.
    pub(crate) fn duration_cell(&self) -> Arc<Mutex<Option<f64>>> {
        Arc::clone(&self.duration)
    }
}
