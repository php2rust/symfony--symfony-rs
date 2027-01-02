//! The `static $storeRegistry = new \WeakMap()` of the advisory
//! lock stores (PostgreSQL and MySQL):
//! one `InMemoryStore` per connection object, forgotten when the
//! connection is dropped (so a new connection never gets the store of a
//! freed one, even at the same address).
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError, Weak};

use crate::exception::Result;
use crate::store::in_memory_store::InMemoryStore;

/// A `WeakMap` from connections to their `InMemoryStore`.
pub(crate) struct ConnectionRegistry<T: ?Sized> {
    entries: Mutex<Vec<(Weak<T>, Arc<InMemoryStore>)>>,
}

impl<T: ?Sized> ConnectionRegistry<T> {
    /// `new \WeakMap()`.
    pub(crate) const fn new() -> Self {
        Self {
            entries: Mutex::new(Vec::new()),
        }
    }

    /// `$storeRegistry[$conn] ??= new InMemoryStore()`.
    pub(crate) fn get(&self, conn: &Arc<T>) -> Arc<InMemoryStore> {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|(weak, _)| weak.strong_count() > 0);
        let address = Arc::as_ptr(conn).cast::<()>();
        if let Some((_, store)) = entries
            .iter()
            .find(|(weak, _)| std::ptr::eq(weak.as_ptr().cast::<()>(), address))
        {
            return Arc::clone(store);
        }
        let store = Arc::new(InMemoryStore::new());
        entries.push((Arc::downgrade(conn), Arc::clone(&store)));
        store
    }

    /// Called by a store that is dropped: when it holds the last handle of
    /// the connection, the connection is freed with it, and so is its
    /// entry (a `WeakMap` entry goes with its key).
    pub(crate) fn release(&self, conn: &Arc<T>) {
        if Arc::strong_count(conn) > 1 {
            return;
        }
        let address = Arc::as_ptr(conn).cast::<()>();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|(weak, _)| {
            weak.strong_count() > 0 && !std::ptr::eq(weak.as_ptr().cast::<()>(), address)
        });
    }
}

/// `crc32((string) $key)`: the id of the key's advisory lock.
pub(crate) fn hashed_key(key: &crate::key::Key) -> i64 {
    i64::from(crc32fast::hash(key.to_string().as_bytes()))
}

/// `@$pdo->query($sql)`: whether the server still answers.
#[cfg(feature = "pdo")]
pub(crate) fn probe(
    conn: &dyn crate::pdo::PdoInterface,
    sql: &str,
) -> std::result::Result<(), crate::pdo::PdoException> {
    let mut statement = conn.prepare(sql)?;
    statement.execute()
}

/// `$value > 0` for the `count(*)` the database gives.
pub(crate) fn greater_than_zero(value: &php2rs_compatibility_tools::value::Value) -> bool {
    use php2rs_compatibility_tools::value::Value;
    match value {
        Value::Int(i) => *i > 0,
        Value::Float(f) => *f > 0.0,
        Value::Bool(b) => *b,
        Value::String(s) => s
            .to_string_lossy()
            .trim()
            .parse::<f64>()
            .is_ok_and(|f| f > 0.0),
        _ => false,
    }
}

/// The `finally` block of the lock methods: when the lock was not taken,
/// `cleanup` restores the internal store. An error of `cleanup` replaces
/// the error of the attempt, as an exception thrown in PHP's `finally`
/// does.
pub(crate) fn finish(acquired: Result<bool>, cleanup: impl FnOnce() -> Result<()>) -> Result<bool> {
    match acquired {
        Ok(true) => Ok(true),
        other => {
            cleanup()?;
            other
        }
    }
}

/// What the MySQL stores' `GET_LOCK()` statement gives: 1 (the lock was
/// taken) and -1 (this connection has it already) are fine.
///
/// # Errors
///
/// `LockConflictedException` for 0, `LockAcquiringException` for `null`
/// and any other result.
pub(crate) fn mysql_lock_result(result: &php2rs_compatibility_tools::value::Value) -> Result<()> {
    use crate::exception::{Exception, ExceptionClass};
    let result = if matches!(result, php2rs_compatibility_tools::value::Value::Null) {
        None
    } else {
        Some(php2rs_compatibility_tools::value::ops::to_int(result))
    };
    match result {
        Some(1 | -1) => Ok(()),
        Some(0) => Err(Exception::new(
            ExceptionClass::LockConflicted,
            "Lock already acquired by other connection.",
        )),
        _ => Err(Exception::new(
            ExceptionClass::LockAcquiring,
            "Failed to acquire lock due to mysql error.",
        )),
    }
}
