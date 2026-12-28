//! Port of `Middleware\Debug\DebugDataHolder`: the queries of each
//! connection.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Middleware/Debug/DebugDataHolder.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::Query;
use super::query::Outcome;

/// A recorded query: its data, and its duration once it is stopped.
#[derive(Debug)]
struct Entry {
    sql: String,
    params: PhpArray,
    types: PhpArray,
    outcome: Arc<Mutex<Outcome>>,
}

/// `DebugDataHolder`.
#[derive(Debug, Default)]
pub struct DebugDataHolder {
    data: Mutex<Vec<(String, Vec<Entry>)>>,
}

impl DebugDataHolder {
    /// `new DebugDataHolder()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `addQuery($connectionName, $query)`: `stop()` may not be called at
    /// this point, the duration is read by `getData()`.
    pub fn add_query(&self, connection_name: &str, query: &Query) {
        let entry = Entry {
            sql: query.get_sql().to_owned(),
            params: query.get_params().clone(),
            types: query.get_types().clone(),
            outcome: query.outcome_cell(),
        };
        let mut data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, entries)) = data.iter_mut().find(|(name, _)| name == connection_name) {
            entries.push(entry);
        } else {
            data.push((connection_name.to_owned(), vec![entry]));
        }
    }

    /// `getData()`: for each connection, its queries as arrays with the
    /// keys `sql`, `params`, `types`, `executionMS` (the duration in
    /// seconds, `null` for a query not stopped) and `ranOnPrimary` (`null`
    /// for a connection without replicas).
    #[must_use]
    pub fn get_data(&self) -> PhpArray {
        let data = self.data.lock().unwrap_or_else(PoisonError::into_inner);
        let mut result = PhpArray::new();
        for (name, entries) in data.iter() {
            let queries = entries.iter().map(|entry| {
                let mut query = PhpArray::new();
                query.insert("sql", Value::string(entry.sql.as_str()));
                query.insert("params", Value::Array(entry.params.clone()));
                query.insert("types", Value::Array(entry.types.clone()));
                let outcome = *entry.outcome.lock().unwrap_or_else(PoisonError::into_inner);
                query.insert(
                    "executionMS",
                    outcome.duration.map_or(Value::Null, Value::Float),
                );
                query.insert(
                    "ranOnPrimary",
                    outcome.ran_on_primary.map_or(Value::Null, Value::Bool),
                );
                Value::Array(query)
            });
            result.insert(
                Key::from(name.as_str()),
                Value::Array(PhpArray::list(queries)),
            );
        }
        result
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }
}
