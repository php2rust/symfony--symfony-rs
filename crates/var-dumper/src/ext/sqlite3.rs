//! ext/sqlite3's `SQLite3`, `SQLite3Stmt` and `SQLite3Result` on rusqlite
//! (bundled SQLite): `exec()`, `prepare()`, `execute()`, `numColumns()`
//! and `columnName()`.
//!
//! `execute()` reads the result's rows when it runs (PHP steps the
//! statement on each `fetchArray()`); there is no `fetchArray()` yet.
//! Errors are thrown as `Exception`s, as with `enableExceptions(true)`:
//! the default warning and `false` return are not reproduced.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

fn internal(name: &str) -> ClassInfo {
    let mut info = ClassInfo::new(name);
    info.internal = true;
    info
}

static SQLITE3: LazyLock<ClassInfo> = LazyLock::new(|| internal("SQLite3"));
static STMT: LazyLock<ClassInfo> = LazyLock::new(|| internal("SQLite3Stmt"));
static RESULT: LazyLock<ClassInfo> = LazyLock::new(|| internal("SQLite3Result"));

fn exception(error: &rusqlite::Error) -> Thrown {
    Thrown::new("Exception", error.to_string(), 0)
}

fn string_argument(arguments: &[Value], at: usize) -> Result<String, Thrown> {
    let value = arguments.get(at).cloned().unwrap_or_default();
    let s = php2rs_compatibility_tools::value::ops::to_string(&value)?;
    Ok(String::from_utf8_lossy(s.as_bytes()).into_owned())
}

/// A connection shared by the database and its statements.
type Connection = Arc<Mutex<rusqlite::Connection>>;

/// `SQLite3`.
#[derive(Debug)]
pub struct Sqlite3Object {
    connection: Connection,
}

impl Sqlite3Object {
    /// `new SQLite3($filename)`: `:memory:` or a file.
    ///
    /// # Errors
    ///
    /// The `Exception` "Unable to open database: ..." when SQLite cannot
    /// open it.
    pub fn new(filename: &str) -> Result<Self, Thrown> {
        let connection = if filename == ":memory:" {
            rusqlite::Connection::open_in_memory()
        } else {
            rusqlite::Connection::open(filename)
        }
        .map_err(|e| Thrown::new("Exception", format!("Unable to open database: {e}"), 0))?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// `exec($query)`.
    ///
    /// # Errors
    ///
    /// SQLite's error.
    pub fn exec(&self, query: &str) -> Result<(), Thrown> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .execute_batch(query)
            .map_err(|e| exception(&e))
    }

    /// `prepare($query)`.
    ///
    /// # Errors
    ///
    /// SQLite's error for a query it cannot prepare.
    pub fn prepare(&self, query: &str) -> Result<Sqlite3StmtObject, Thrown> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .prepare(query)
            .map_err(|e| exception(&e))?;
        Ok(Sqlite3StmtObject {
            connection: Arc::clone(&self.connection),
            query: query.to_owned(),
        })
    }
}

impl PhpObject for Sqlite3Object {
    fn class(&self) -> &'static str {
        "SQLite3"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&SQLITE3)
    }

    fn methods(&self) -> Vec<String> {
        ["exec", "prepare"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "exec" => Some(
                string_argument(arguments, 0)
                    .and_then(|q| self.exec(&q))
                    .map(|()| Value::Bool(true)),
            ),
            "prepare" => Some(
                string_argument(arguments, 0)
                    .and_then(|q| self.prepare(&q))
                    .map(|s| Value::Object(Arc::new(s))),
            ),
            _ => None,
        }
    }
}

/// `SQLite3Stmt`.
#[derive(Debug)]
pub struct Sqlite3StmtObject {
    connection: Connection,
    query: String,
}

impl Sqlite3StmtObject {
    /// `execute()`: the result, its rows read.
    ///
    /// # Errors
    ///
    /// SQLite's error.
    pub fn execute(&self) -> Result<Sqlite3ResultObject, Thrown> {
        let connection = self
            .connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut statement = connection.prepare(&self.query).map_err(|e| exception(&e))?;
        let column_names: Vec<String> = statement.column_names().map(str::to_owned).collect();
        let count = column_names.len();
        let mut rows = statement.query([]).map_err(|e| exception(&e))?;
        let mut values = Vec::new();
        while let Some(row) = rows.next().map_err(|e| exception(&e))? {
            let mut fields = Vec::with_capacity(count);
            for i in 0..count {
                fields.push(value_of(row.get_ref(i).map_err(|e| exception(&e))?));
            }
            values.push(fields);
        }
        Ok(Sqlite3ResultObject {
            column_names,
            rows: values,
        })
    }
}

/// A column value as ext/sqlite3 gives it.
fn value_of(value: rusqlite::types::ValueRef<'_>) -> Value {
    use rusqlite::types::ValueRef;
    match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(i) => Value::Int(i),
        ValueRef::Real(f) => Value::Float(f),
        ValueRef::Text(t) | ValueRef::Blob(t) => Value::String(t.into()),
    }
}

impl PhpObject for Sqlite3StmtObject {
    fn class(&self) -> &'static str {
        "SQLite3Stmt"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&STMT)
    }

    fn methods(&self) -> Vec<String> {
        vec!["execute".to_owned()]
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name.eq_ignore_ascii_case("execute"))
            .then(|| self.execute().map(|r| Value::Object(Arc::new(r))))
    }
}

/// `SQLite3Result`.
#[derive(Debug)]
pub struct Sqlite3ResultObject {
    column_names: Vec<String>,
    rows: Vec<Vec<Value>>,
}

impl Sqlite3ResultObject {
    /// The rows `execute()` read.
    pub fn rows(&self) -> &[Vec<Value>] {
        &self.rows
    }
}

impl PhpObject for Sqlite3ResultObject {
    fn class(&self) -> &'static str {
        "SQLite3Result"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&RESULT)
    }

    fn methods(&self) -> Vec<String> {
        ["numColumns", "columnName"].map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        match name.to_ascii_lowercase().as_str() {
            "numcolumns" => Some(Ok(Value::Int(
                i64::try_from(self.column_names.len()).unwrap_or(i64::MAX),
            ))),
            "columnname" => {
                let index = arguments
                    .first()
                    .map_or(0, php2rs_compatibility_tools::value::ops::to_int);
                Some(Ok(usize::try_from(index)
                    .ok()
                    .and_then(|i| self.column_names.get(i))
                    .map_or(Value::Bool(false), |n| Value::from(n.as_str()))))
            }
            _ => None,
        }
    }
}
