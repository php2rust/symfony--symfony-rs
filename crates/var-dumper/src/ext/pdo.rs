//! ext/pdo's `PDO` with the `pdo_sqlite` driver, on rusqlite (bundled
//! SQLite): `getAttribute()`, `setAttribute()`, `inTransaction()`,
//! `errorInfo()` and `exec()`, with PHP 8.4's attribute defaults and
//! `pdo_sqlite`'s answers (recorded from PHP 8.4.27: the attributes the
//! driver does not support throw `PDOException` IM001). Another DSN
//! throws "could not find driver".
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// `PDO::ATTR_*` values.
pub mod attr {
    pub const AUTOCOMMIT: i64 = 0;
    pub const PREFETCH: i64 = 1;
    pub const TIMEOUT: i64 = 2;
    pub const ERRMODE: i64 = 3;
    pub const SERVER_VERSION: i64 = 4;
    pub const CLIENT_VERSION: i64 = 5;
    pub const SERVER_INFO: i64 = 6;
    pub const CONNECTION_STATUS: i64 = 7;
    pub const CASE: i64 = 8;
    pub const ORACLE_NULLS: i64 = 11;
    pub const PERSISTENT: i64 = 12;
    pub const STATEMENT_CLASS: i64 = 13;
    pub const DRIVER_NAME: i64 = 16;
    pub const STRINGIFY_FETCHES: i64 = 17;
    pub const DEFAULT_FETCH_MODE: i64 = 19;
    pub const EMULATE_PREPARES: i64 = 20;
}

/// `PDO::ERRMODE_EXCEPTION`.
pub const ERRMODE_EXCEPTION: i64 = 2;
/// `PDO::FETCH_BOTH`.
pub const FETCH_BOTH: i64 = 4;

static PDO: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut info = ClassInfo::new("PDO");
    info.internal = true;
    info
});

fn pdo_exception(message: &str, sql_state: &str) -> Thrown {
    Thrown::new(
        "PDOException",
        format!("SQLSTATE[{sql_state}]: {message}"),
        0,
    )
}

fn unsupported() -> Thrown {
    pdo_exception(
        "Driver does not support this function: driver does not support that attribute",
        "IM001",
    )
}

/// `PDO` on SQLite.
#[derive(Debug)]
pub struct PdoObject {
    connection: Mutex<rusqlite::Connection>,
    attributes: Mutex<BTreeMap<i64, Value>>,
    /// The last call's SQLSTATE, SQLite code and message.
    last_error: Mutex<Option<(String, i64, String)>>,
}

impl PdoObject {
    /// `new PDO($dsn)`: `sqlite::memory:` or `sqlite:<file>`.
    ///
    /// # Errors
    ///
    /// `PDOException` "could not find driver" for another driver, or
    /// SQLite's error opening the file.
    pub fn new(dsn: &str) -> Result<Self, Thrown> {
        let Some(path) = dsn.strip_prefix("sqlite:") else {
            return Err(Thrown::new("PDOException", "could not find driver", 0));
        };
        let connection = if path == ":memory:" || path.is_empty() {
            rusqlite::Connection::open_in_memory()
        } else {
            rusqlite::Connection::open(path)
        }
        .map_err(|e| pdo_exception(&format!("General error: {e}"), "HY000"))?;
        let mut statement_class = PhpArray::new();
        statement_class.insert(0, Value::from("PDOStatement"));
        let attributes = BTreeMap::from([
            (attr::ERRMODE, Value::Int(ERRMODE_EXCEPTION)),
            (attr::CASE, Value::Int(0)),
            (attr::ORACLE_NULLS, Value::Int(0)),
            (attr::PERSISTENT, Value::Bool(false)),
            (attr::STATEMENT_CLASS, Value::Array(statement_class)),
            (attr::STRINGIFY_FETCHES, Value::Bool(false)),
            (attr::DEFAULT_FETCH_MODE, Value::Int(FETCH_BOTH)),
        ]);
        Ok(Self {
            connection: Mutex::new(connection),
            attributes: Mutex::new(attributes),
            last_error: Mutex::new(None),
        })
    }

    /// `getAttribute($attribute)`.
    ///
    /// # Errors
    ///
    /// `PDOException` IM001 for an attribute `pdo_sqlite` does not support.
    pub fn get_attribute(&self, attribute: i64) -> Result<Value, Thrown> {
        match attribute {
            attr::DRIVER_NAME => Ok(Value::from("sqlite")),
            attr::SERVER_VERSION | attr::CLIENT_VERSION => Ok(Value::from(rusqlite::version())),
            _ => self
                .attributes
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .get(&attribute)
                .cloned()
                .ok_or_else(unsupported),
        }
    }

    /// `setAttribute($attribute, $value)`: the generic attributes are
    /// kept; others are refused as `pdo_sqlite` refuses them.
    ///
    /// # Errors
    ///
    /// `PDOException` IM001 for an attribute this port does not keep.
    pub fn set_attribute(&self, attribute: i64, value: Value) -> Result<(), Thrown> {
        let mut attributes = self
            .attributes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !attributes.contains_key(&attribute) {
            return Err(unsupported());
        }
        attributes.insert(attribute, value);
        Ok(())
    }

    /// `inTransaction()`.
    pub fn in_transaction(&self) -> bool {
        !self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_autocommit()
    }

    /// `exec($statement)`: the changed rows.
    ///
    /// # Errors
    ///
    /// `PDOException` with SQLite's message.
    pub fn exec(&self, sql: &str) -> Result<i64, Thrown> {
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let result = connection.execute_batch(sql);
        let mut last_error = self
            .last_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Err(e) = result {
            let code = e.sqlite_error_code().map_or(1, |c| i64::from(c as i32));
            let message = match &e {
                rusqlite::Error::SqliteFailure(_, Some(message)) => message.clone(),
                other => other.to_string(),
            };
            *last_error = Some(("HY000".to_owned(), code, message.clone()));
            return Err(pdo_exception(
                &format!("General error: {code} {message}"),
                "HY000",
            ));
        }
        *last_error = None;
        Ok(i64::try_from(connection.changes()).unwrap_or(i64::MAX))
    }

    /// `errorInfo()`: `["00000", null, null]` after a call that worked.
    pub fn error_info(&self) -> PhpArray {
        let mut info = PhpArray::new();
        if let Some((state, code, message)) = &*self
            .last_error
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
        {
            info.insert(0, Value::from(state.as_str()));
            info.insert(1, Value::Int(*code));
            info.insert(2, Value::from(message.as_str()));
        } else {
            info.insert(0, Value::from("00000"));
            info.insert(1, Value::Null);
            info.insert(2, Value::Null);
        }
        info
    }
}

impl PhpObject for PdoObject {
    fn class(&self) -> &'static str {
        "PDO"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&PDO)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getAttribute",
            "setAttribute",
            "inTransaction",
            "errorInfo",
            "exec",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let int = |at: usize| {
            arguments
                .get(at)
                .map_or(0, php2rs_compatibility_tools::value::ops::to_int)
        };
        Some(match name.to_ascii_lowercase().as_str() {
            "getattribute" => self.get_attribute(int(0)),
            "setattribute" => self
                .set_attribute(int(0), arguments.get(1).cloned().unwrap_or_default())
                .map(|()| Value::Bool(true)),
            "intransaction" => Ok(Value::Bool(self.in_transaction())),
            "errorinfo" => Ok(Value::Array(self.error_info())),
            "exec" => php2rs_compatibility_tools::value::ops::to_string(
                &arguments.first().cloned().unwrap_or_default(),
            )
            .and_then(|s| self.exec(&String::from_utf8_lossy(s.as_bytes())))
            .map(Value::Int),
            _ => return None,
        })
    }
}
