//! Port of Symfony\Component\Cache\Adapter\DoctrineDbalAdapter.php
//! (feature `doctrine-dbal`): an [`AbstractAdapter`] over a table of a
//! Doctrine DBAL connection, one row per item (id, marshalled data,
//! lifetime, time of the save).
//!
//! The connection is the one of the Doctrine DBAL port
//! (`php2rust-doctrine-dbal`), whose calls finish when they are first
//! polled, so the pool stays synchronous. A DSN goes through DBAL's
//! `DsnParser` and `DriverManager`, as upstream's does. Errors of the
//! database are DBAL's exceptions, with their class and message.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/DoctrineDbalAdapter.php

use std::future::Future;
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::platforms::AbstractPlatform;
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    Column, DefaultSchemaManagerFactory, PrimaryKeyConstraint, Schema, Table,
};
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{
    ArrayParameterType, Configuration, Connection, DriverManager, ParameterType, ParameterTypes,
    WrapperParameterType,
};
use psr_cache::Throwable;

use crate::PruneableInterface;
use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::exception::Exception;
use crate::marshaller::{self, DefaultMarshaller, MarshallerInterface, PhpException};
use crate::value_wrapper::Packed;

/// `DoctrineDbalAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\DoctrineDbalAdapter";

/// `TableNotFoundException::class`, which some calls catch.
const TABLE_NOT_FOUND: &str = "Doctrine\\DBAL\\Exception\\TableNotFoundException";

/// `Doctrine\DBAL\Exception`, which a concurrent insert may throw.
const DBAL_EXCEPTION: &str = "Doctrine\\DBAL\\Exception";

/// `self::MAX_KEY_LENGTH`.
const MAX_KEY_LENGTH: usize = 255;

/// `DoctrineDbalAdapter`: an [`AbstractAdapter`] over a DBAL table.
pub type DoctrineDbalAdapter = AbstractAdapter<Dbal>;

/// Runs a call of the DBAL port, which finishes when it is first polled.
fn poll<F: Future>(future: F) -> Result<F::Output, Throwable> {
    match poll_now(future) {
        Some(output) => Ok(output),
        None => Err(PhpException::thrown(
            DBAL_EXCEPTION,
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
        )),
    }
}

/// The thrown form of a DBAL exception.
fn thrown(e: &php2rust_doctrine_dbal::Exception) -> Throwable {
    PhpException::thrown(e.class(), e.message().to_string_lossy().into_owned())
}

/// Runs a DBAL call and converts its exception.
fn run<T, F>(future: F) -> Result<T, Throwable>
where
    F: Future<Output = Result<T, php2rust_doctrine_dbal::Exception>>,
{
    poll(future)?.map_err(|e| thrown(&e))
}

/// `$e instanceof TableNotFoundException`.
fn is_table_not_found(e: &Throwable) -> bool {
    e.downcast_ref::<PhpException>()
        .is_some_and(|e| e.class == TABLE_NOT_FOUND)
}

/// The result of a call whose `TableNotFoundException` is caught.
fn without_table<T>(result: Result<T, Throwable>) -> Result<(), Throwable> {
    match result {
        Err(e) if !is_table_not_found(&e) => Err(e),
        _ => Ok(()),
    }
}

/// The names of the table and its columns (`db_table`, `db_*_col`).
#[derive(Debug, Clone)]
pub struct Options {
    pub table: String,
    pub id_col: String,
    pub data_col: String,
    pub lifetime_col: String,
    pub time_col: String,
}

impl Options {
    /// The options of a PHP array: its known keys, `??` the defaults.
    #[must_use]
    pub fn from_array(options: &PhpArray) -> Self {
        let mut out = Self::default();
        for (name, field) in [
            ("db_table", &mut out.table),
            ("db_id_col", &mut out.id_col),
            ("db_data_col", &mut out.data_col),
            ("db_lifetime_col", &mut out.lifetime_col),
            ("db_time_col", &mut out.time_col),
        ] {
            if let Some(value) = options
                .get(&Key::from(name))
                .filter(|value| !value.is_null())
                .and_then(Value::to_php_string)
            {
                *field = value.to_string_lossy().into_owned();
            }
        }
        out
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            table: "cache_items".to_owned(),
            id_col: "item_id".to_owned(),
            data_col: "item_data".to_owned(),
            lifetime_col: "item_lifetime".to_owned(),
            time_col: "item_time".to_owned(),
        }
    }
}

/// `Connection|string $connOrDsn`.
#[derive(Debug, Clone)]
pub enum ConnOrDsn {
    Connection(Arc<Connection>),
    Dsn(String),
}

/// The storage of a [`DoctrineDbalAdapter`].
pub struct Dbal {
    /// `$this->conn`.
    conn: Arc<Connection>,
    /// `$this->closeOnShutdown`: the connection was made here, from a DSN.
    close_on_shutdown: bool,
    /// `$this->platformName`, once known.
    platform_name: OnceLock<String>,
    options: Options,
    /// `$this->namespace`.
    namespace: Vec<u8>,
    marshaller: Arc<dyn MarshallerInterface>,
}

impl std::fmt::Debug for Dbal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DoctrineDbalAdapter")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// The parameter types of a query, by position.
fn types(types: &[WrapperParameterType]) -> ParameterTypes {
    types
        .iter()
        .zip(0_i64..)
        .map(|(t, i)| (Key::Int(i), t.clone()))
        .collect()
}

/// A list of values, by position.
fn list(values: impl IntoIterator<Item = Value>) -> PhpArray {
    let mut array = PhpArray::new();
    for (value, i) in values.into_iter().zip(0_i64..) {
        array.insert(Key::Int(i), value);
    }
    array
}

fn id_value(id: &[u8]) -> Value {
    Value::String(PhpString::from(id.to_vec()))
}

fn ids_value(ids: &[Vec<u8>]) -> Value {
    Value::Array(list(ids.iter().map(|id| id_value(id))))
}

impl AbstractAdapter<Dbal> {
    /// `new DoctrineDbalAdapter($connOrDsn, $namespace, $defaultLifetime,
    /// $options, $marshaller)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a namespace with a
    /// character other than `[-+.A-Za-z0-9]`, and DBAL's exception for a
    /// DSN it cannot parse or connect to.
    pub fn create(
        conn_or_dsn: ConnOrDsn,
        namespace: &[u8],
        default_lifetime: i64,
        options: Options,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        if let Some(&c) = namespace
            .iter()
            .find(|&&c| !(c.is_ascii_alphanumeric() || b"-+.".contains(&c)))
        {
            return Err(Exception::invalid_argument(format!(
                "Namespace contains \"{}\" but only characters in [-+.A-Za-z0-9] are allowed.",
                String::from_utf8_lossy(&[c])
            )));
        }
        let close_on_shutdown = matches!(conn_or_dsn, ConnOrDsn::Dsn(_));
        let conn = match conn_or_dsn {
            ConnOrDsn::Connection(conn) => conn,
            ConnOrDsn::Dsn(dsn) => {
                let params = DsnParser::new([
                    ("db2", "ibm_db2"),
                    ("mssql", "pdo_sqlsrv"),
                    ("mysql", "pdo_mysql"),
                    ("mysql2", "pdo_mysql"),
                    ("postgres", "pdo_pgsql"),
                    ("postgresql", "pdo_pgsql"),
                    ("pgsql", "pdo_pgsql"),
                    ("sqlite", "pdo_sqlite"),
                    ("sqlite3", "pdo_sqlite"),
                ])
                .parse(dsn.as_bytes())
                .map_err(|e| thrown(&e))?;
                let mut config = Configuration::new();
                config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));
                Arc::new(
                    DriverManager::get_connection(params, Some(config)).map_err(|e| thrown(&e))?,
                )
            }
        };
        let backend = Dbal {
            conn,
            close_on_shutdown,
            platform_name: OnceLock::new(),
            options,
            namespace: namespace.to_vec(),
            marshaller: marshaller.unwrap_or_else(|| Arc::new(DefaultMarshaller::default())),
        };
        Self::new(backend, namespace, default_lifetime)
    }

    /// `createTable()`.
    ///
    /// # Errors
    ///
    /// DBAL's exception when the table exists.
    pub fn create_table(&self) -> Result<(), Throwable> {
        self.backend().create_table()
    }

    /// `configureSchema($schema, $forConnection, $isSameDatabase)`: adds
    /// the table to the schema of the connection, unless the schema has
    /// it or `for_connection` is another database. `is_same_database`
    /// gets `$this->conn->executeStatement(...)`.
    ///
    /// # Errors
    ///
    /// DBAL's exception of building the table.
    pub fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &Connection,
        is_same_database: impl FnOnce(&dyn Fn(&str) -> Result<i64, Throwable>) -> bool,
    ) -> Result<Schema, Throwable> {
        let backend = self.backend();
        if schema.has_table(&backend.options.table) {
            return Ok(schema);
        }
        if !std::ptr::eq(for_connection, Arc::as_ptr(&backend.conn))
            && !is_same_database(&|sql| {
                run(backend
                    .conn
                    .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new()))
            })
        {
            return Ok(schema);
        }
        backend.add_table_to_schema(&schema)
    }
}

impl Dbal {
    /// `$this->conn`.
    pub fn connection(&self) -> &Arc<Connection> {
        &self.conn
    }

    fn platform(&self) -> Result<&(dyn AbstractPlatform + Send + Sync + 'static), Throwable> {
        run(self.conn.get_database_platform())
    }

    /// `getPlatformName()`.
    fn get_platform_name(&self) -> Result<&str, Throwable> {
        if let Some(name) = self.platform_name.get() {
            return Ok(name);
        }
        let class = self.platform()?.class().to_owned();
        let short = class.rsplit('\\').next().unwrap_or_default();
        let name = if short.starts_with("MySQL") || short.starts_with("MariaDB") {
            "mysql".to_owned()
        } else if short.starts_with("SQLite") {
            "sqlite".to_owned()
        } else if short.starts_with("PostgreSQL") {
            "pgsql".to_owned()
        } else if short.starts_with("Oracle") {
            "oci".to_owned()
        } else if short.starts_with("SQLServer") {
            "sqlsrv".to_owned()
        } else {
            class
        };
        Ok(self.platform_name.get_or_init(|| name))
    }

    /// `compareLifetime($operator)`: subtracting avoids overflowing 32-bit
    /// integer columns, but MySQL fails when an unsigned subtraction is
    /// negative.
    fn compare_lifetime(&self, operator: &str) -> Result<String, Throwable> {
        let Options {
            lifetime_col,
            time_col,
            ..
        } = &self.options;
        Ok(if self.get_platform_name()? == "mysql" {
            format!("{lifetime_col} + {time_col} {operator} ?")
        } else {
            format!("{lifetime_col} {operator} ? - {time_col}")
        })
    }

    /// `createTable()`.
    fn create_table(&self) -> Result<(), Throwable> {
        let schema = self.add_table_to_schema(
            &Schema::new(Vec::new(), Vec::new(), None, &[]).map_err(|e| thrown(&e))?,
        )?;
        let sqls = schema.to_sql(self.platform()?).map_err(|e| thrown(&e))?;
        for sql in sqls {
            run(self
                .conn
                .execute_statement(&sql, &PhpArray::new(), &ParameterTypes::new()))?;
        }
        Ok(())
    }

    /// `addTableToSchema($schema)`.
    fn add_table_to_schema(&self, schema: &Schema) -> Result<Schema, Throwable> {
        schema
            .edit()
            .add_table(self.build_schema_table()?)
            .create()
            .map_err(|e| thrown(&e))
    }

    /// `buildSchemaTable()`.
    fn build_schema_table(&self) -> Result<Table, Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
        } = &self.options;
        let id_type = match self.get_platform_name()? {
            "mysql" => "binary",
            "sqlite" => "text",
            _ => "string",
        };
        let build = || {
            Table::editor()
                .set_unquoted_name(table, None)
                .add_column(
                    Column::editor()
                        .set_unquoted_name(id_col)
                        .set_type_name(id_type)
                        .set_length(Some(255))
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name(data_col)
                        .set_type_name("blob")
                        .set_length(Some(16_777_215))
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name(lifetime_col)
                        .set_type_name("integer")
                        .set_unsigned(true)
                        .set_not_null(false)
                        .create()?,
                )
                .add_column(
                    Column::editor()
                        .set_unquoted_name(time_col)
                        .set_type_name("integer")
                        .set_unsigned(true)
                        .create()?,
                )
                .add_primary_key_constraint(PrimaryKeyConstraint::new(
                    None,
                    vec![UnqualifiedName::unquoted(id_col)?],
                    true,
                )?)
                .create()
        };
        build().map_err(|e| thrown(&e))
    }

    /// `executeInSavepoint($execute)`: runs the callback in a savepoint when
    /// a transaction is active, since a failed statement aborts the whole
    /// transaction on PostgreSQL.
    fn execute_in_savepoint<T>(
        &self,
        execute: impl FnOnce() -> Result<T, Throwable>,
    ) -> Result<T, Throwable> {
        if self.get_platform_name()? != "pgsql" || !self.conn.is_transaction_active() {
            return execute();
        }

        run(self.conn.create_savepoint("cache_save"))?;

        let result = match execute() {
            Ok(result) => result,
            Err(e) => {
                run(self.conn.rollback_savepoint("cache_save"))?;

                return Err(e);
            }
        };

        run(self.conn.release_savepoint("cache_save"))?;

        Ok(result)
    }

    /// `$this->conn->executeStatement($sql, $params, $types)` in a savepoint.
    fn execute_statement(
        &self,
        sql: &str,
        params: &PhpArray,
        types: &ParameterTypes,
    ) -> Result<i64, Throwable> {
        self.execute_in_savepoint(|| run(self.conn.execute_statement(sql, params, types)))
    }

    /// `createTable()` after a missing table, unless a transaction of a
    /// platform without transactional DDL is active.
    fn create_table_if_allowed(&self) -> Result<(), Throwable> {
        if !self.conn.is_transaction_active()
            || matches!(self.get_platform_name()?, "pgsql" | "sqlite" | "sqlsrv")
        {
            self.create_table()?;
        }
        Ok(())
    }

    /// The upsert of the platform, and the platform's name when it has
    /// one (`None`: `UPDATE`, then `INSERT` when no row changed).
    fn upsert_sql(&self, insert_sql: &str, platform_name: &str) -> (String, Option<&'static str>) {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
        } = &self.options;
        match platform_name {
            "mysql" => (
                format!(
                    "{insert_sql} ON DUPLICATE KEY UPDATE {data_col} = VALUES({data_col}), {lifetime_col} = VALUES({lifetime_col}), {time_col} = VALUES({time_col})"
                ),
                Some("mysql"),
            ),
            // DUAL is Oracle specific dummy table
            "oci" => (
                format!(
                    "MERGE INTO {table} USING DUAL ON ({id_col} = ?) WHEN NOT MATCHED THEN INSERT ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (?, ?, ?, ?) WHEN MATCHED THEN UPDATE SET {data_col} = ?, {lifetime_col} = ?, {time_col} = ?"
                ),
                Some("oci"),
            ),
            // MERGE is only available since SQL Server 2008 and must be
            // terminated by semicolon; it also requires HOLDLOCK
            "sqlsrv" => (
                format!(
                    "MERGE INTO {table} WITH (HOLDLOCK) USING (SELECT 1 AS dummy) AS src ON ({id_col} = ?) WHEN NOT MATCHED THEN INSERT ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (?, ?, ?, ?) WHEN MATCHED THEN UPDATE SET {data_col} = ?, {lifetime_col} = ?, {time_col} = ?;"
                ),
                Some("sqlsrv"),
            ),
            "sqlite" => (
                format!("INSERT OR REPLACE{}", &insert_sql[6..]),
                Some("sqlite"),
            ),
            "pgsql" => (
                format!(
                    "{insert_sql} ON CONFLICT ({id_col}) DO UPDATE SET ({data_col}, {lifetime_col}, {time_col}) = (EXCLUDED.{data_col}, EXCLUDED.{lifetime_col}, EXCLUDED.{time_col})"
                ),
                Some("pgsql"),
            ),
            _ => (
                format!(
                    "UPDATE {table} SET {data_col} = ?, {lifetime_col} = ?, {time_col} = ? WHERE {id_col} = ?"
                ),
                None,
            ),
        }
    }

    /// `doSaveInner($values, $lifetime, $failed)`.
    fn do_save_inner(
        &self,
        values: &[(Vec<u8>, PhpString)],
        lifetime: i64,
    ) -> Result<(), Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            time_col,
        } = &self.options;
        let platform_name = self.get_platform_name()?.to_owned();
        let insert_sql = format!(
            "INSERT INTO {table} ({id_col}, {data_col}, {lifetime_col}, {time_col}) VALUES (?, ?, ?, ?)"
        );
        let (sql, platform_name) = self.upsert_sql(&insert_sql, &platform_name);

        let now = php2rs_compatibility_tools::value::clock::time();
        let lifetime = if lifetime == 0 {
            Value::Null
        } else {
            Value::Int(lifetime)
        };
        let mut stmt = run(self.conn.prepare(&sql))?;
        let mut insert_stmt = None;

        let bind = |stmt: &mut php2rust_doctrine_dbal::Statement<'_>,
                    insert: Option<&mut php2rust_doctrine_dbal::Statement<'_>>,
                    id: &[u8],
                    data: &PhpString|
         -> Result<(), php2rust_doctrine_dbal::Exception> {
            let data = Value::String(PhpString::from(marshaller::php_bytes(data.as_bytes())));
            match platform_name {
                Some("sqlsrv" | "oci") => {
                    stmt.bind_string(1, id_value(id))?;
                    stmt.bind_string(2, id_value(id))?;
                    stmt.bind_value(3, data.clone(), ParameterType::LargeObject)?;
                    stmt.bind_value(6, data, ParameterType::LargeObject)
                }
                Some(_) => {
                    stmt.bind_string(1, id_value(id))?;
                    stmt.bind_value(2, data, ParameterType::LargeObject)
                }
                None => {
                    stmt.bind_value(1, data.clone(), ParameterType::LargeObject)?;
                    stmt.bind_string(4, id_value(id))?;
                    if let Some(insert) = insert {
                        insert.bind_string(1, id_value(id))?;
                        insert.bind_value(2, data, ParameterType::LargeObject)?;
                    }
                    Ok(())
                }
            }
        };

        let bind_times = |stmt: &mut php2rust_doctrine_dbal::Statement<'_>,
                          positions: &[(i64, i64)]|
         -> Result<(), php2rust_doctrine_dbal::Exception> {
            for &(lifetime_at, time_at) in positions {
                stmt.bind_value(lifetime_at, lifetime.clone(), ParameterType::Integer)?;
                stmt.bind_value(time_at, Value::Int(now), ParameterType::Integer)?;
            }
            Ok(())
        };
        match platform_name {
            Some("sqlsrv" | "oci") => bind_times(&mut stmt, &[(4, 5), (7, 8)]),
            Some(_) => bind_times(&mut stmt, &[(3, 4)]),
            None => {
                let mut insert = run(self.conn.prepare(&insert_sql))?;
                bind_times(&mut insert, &[(3, 4)]).map_err(|e| thrown(&e))?;
                insert_stmt = Some(insert);
                bind_times(&mut stmt, &[(2, 3)])
            }
        }
        .map_err(|e| thrown(&e))?;

        for (id, data) in values {
            bind(&mut stmt, insert_stmt.as_mut(), id, data).map_err(|e| thrown(&e))?;
            let row_count = run(stmt.execute_statement())?;
            if platform_name.is_none()
                && row_count == 0
                && let Some(insert) = insert_stmt.as_mut()
            {
                match poll(insert.execute_statement())? {
                    // A concurrent write won, let it be
                    Err(e) if !e.is_instance_of(DBAL_EXCEPTION) => return Err(thrown(&e)),
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

impl Backend for Dbal {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        Some(MAX_KEY_LENGTH)
    }

    fn encode_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        if self.get_platform_name()? != "pgsql" {
            return Ok(None);
        }
        if key.contains(&0) || key.contains(&b'%') || std::str::from_utf8(key).is_err() {
            return Ok(Some(php2rs_compatibility_tools::value::url::rawurlencode(
                key,
            )));
        }
        Ok(None)
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        let Options {
            table,
            id_col,
            data_col,
            lifetime_col,
            ..
        } = &self.options;
        let now = php2rs_compatibility_tools::value::clock::time();
        let mut expired = Vec::new();

        let sql = format!(
            "SELECT {id_col}, CASE WHEN {lifetime_col} IS NULL OR {} THEN {data_col} ELSE NULL END FROM {table} WHERE {id_col} IN (?)",
            self.compare_lifetime(">")?
        );
        let param_types = types(&[
            ParameterType::Integer.into(),
            ArrayParameterType::String.into(),
        ]);
        let rows = self.execute_in_savepoint(|| {
            let mut result = run(self.conn.execute_query(
                &sql,
                &list([Value::Int(now), ids_value(ids)]),
                &param_types,
            ))?;
            result.fetch_all_numeric().map_err(|e| thrown(&e))
        })?;

        let mut values = Vec::new();
        for row in rows {
            let mut columns = row.iter().map(|(_, v)| v);
            let id = columns
                .next()
                .and_then(Value::to_php_string)
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec());
            match columns.next() {
                None | Some(Value::Null) => expired.push(id),
                Some(data) => {
                    let data = data.to_php_string().unwrap_or_default();
                    let value = self
                        .marshaller
                        .unmarshall(&marshaller::from_php_bytes(data.as_bytes()))?;
                    let packed = marshaller::unpack(value).ok_or_else(|| {
                        PhpException::thrown("DomainException", "Failed to unserialize values.")
                    })?;
                    values.push((id, packed));
                }
            }
        }

        if !expired.is_empty() {
            let sql = format!(
                "DELETE FROM {table} WHERE {} AND {id_col} IN (?)",
                self.compare_lifetime("<=")?
            );
            self.execute_statement(
                &sql,
                &list([Value::Int(now), ids_value(&expired)]),
                &param_types,
            )?;
        }
        Ok(values)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        let Options {
            table,
            id_col,
            lifetime_col,
            ..
        } = &self.options;
        let sql = format!(
            "SELECT 1 FROM {table} WHERE {id_col} = ? AND ({lifetime_col} IS NULL OR {})",
            self.compare_lifetime(">")?
        );
        let result = self.execute_in_savepoint(|| {
            let mut result = run(self.conn.execute_query(
                &sql,
                &list([
                    id_value(id),
                    Value::Int(php2rs_compatibility_tools::value::clock::time()),
                ]),
                &types(&[ParameterType::String.into(), ParameterType::Integer.into()]),
            ))?;
            result.fetch_one().map_err(|e| thrown(&e))
        })?;
        Ok(result.is_some_and(|v| v.is_truthy()))
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        let Options { table, id_col, .. } = &self.options;
        let (sql, params) = if namespace.is_empty() {
            // In a transaction, TRUNCATE would commit it on MySQL, or lock the table until its end on PostgreSQL
            let sql = if self.conn.is_transaction_active() {
                format!("DELETE FROM {table}")
            } else {
                self.platform()?.get_truncate_table_sql(table, false)
            };
            (sql, PhpArray::new())
        } else if self.get_platform_name()? == "sqlite" {
            (
                format!("DELETE FROM {table} WHERE instr({id_col}, ?) = 1"),
                list([id_value(namespace)]),
            )
        } else {
            // SQL Server also treats [ as a wildcard, while Oracle rejects
            // an escape character followed by it
            let special: &[u8] = if self.get_platform_name()? == "sqlsrv" {
                b"!%_["
            } else {
                b"!%_"
            };
            let mut escaped = Vec::with_capacity(namespace.len() + 1);
            for &c in namespace {
                if special.contains(&c) {
                    escaped.push(b'!');
                }
                escaped.push(c);
            }
            escaped.push(b'%');
            (
                format!("DELETE FROM {table} WHERE {id_col} LIKE ? ESCAPE '!'"),
                list([id_value(&escaped)]),
            )
        };
        without_table(self.execute_statement(&sql, &params, &ParameterTypes::new()))?;
        Ok(true)
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let Options { table, id_col, .. } = &self.options;
        let sql = format!("DELETE FROM {table} WHERE {id_col} IN (?)");
        without_table(self.execute_statement(
            &sql,
            &list([ids_value(ids)]),
            &types(&[ArrayParameterType::String.into()]),
        ))?;
        Ok(true)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        let (values, failed) = self.marshaller.marshall(&values)?;
        if values.is_empty() {
            return Ok(failed.is_empty());
        }

        let save = || self.do_save_inner(&values, lifetime);
        match self.execute_in_savepoint(save) {
            Err(e) if is_table_not_found(&e) => {
                self.create_table_if_allowed()?;
                self.execute_in_savepoint(save)?;
            }
            result => result?,
        }
        Ok(failed.is_empty())
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    /// `reset(true)`: closes the connection that was made from a DSN; it
    /// connects again when it is used.
    fn close_on_shutdown(&self) {
        if self.close_on_shutdown {
            self.conn.close();
        }
    }

    fn duplicate(&self) -> Self {
        Self {
            conn: Arc::clone(&self.conn),
            close_on_shutdown: self.close_on_shutdown,
            platform_name: self.platform_name.clone(),
            options: self.options.clone(),
            namespace: self.namespace.clone(),
            marshaller: Arc::clone(&self.marshaller),
        }
    }
}

impl PruneableInterface for Dbal {
    /// `prune()`: deletes the expired rows of the namespace.
    fn prune(&self) -> bool {
        let Options { table, id_col, .. } = &self.options;
        // upstream lets the platform's error through, which prune() cannot give
        let Ok(expired) = self.compare_lifetime("<=") else {
            return true;
        };
        let mut delete_sql = format!("DELETE FROM {table} WHERE {expired}");
        let mut params = vec![Value::Int(php2rs_compatibility_tools::value::clock::time())];
        let mut param_types: Vec<WrapperParameterType> = vec![ParameterType::Integer.into()];
        if !self.namespace.is_empty() {
            delete_sql.push_str(" AND ");
            delete_sql.push_str(id_col);
            delete_sql.push_str(" LIKE ?");
            let mut namespace = self.namespace.clone();
            namespace.push(b'%');
            params.push(id_value(&namespace));
            param_types.push(ParameterType::String.into());
        }
        // a TableNotFoundException is caught; upstream lets the others
        // through, which prune() cannot give
        let _ = self.execute_statement(&delete_sql, &list(params), &types(&param_types));
        true
    }
}

/// What a `DoctrineDbalAdapter` is an instance of.
const DOCTRINE_DBAL_ADAPTER_TYPES: &[&str] = &[
    CLASS,
    crate::abstract_adapter::CLASS,
    "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
    "Psr\\Cache\\CacheItemPoolInterface",
    "Symfony\\Contracts\\Cache\\CacheInterface",
    "Symfony\\Contracts\\Cache\\NamespacedPoolInterface",
    "Psr\\Log\\LoggerAwareInterface",
    "Symfony\\Component\\Cache\\PruneableInterface",
    "Symfony\\Component\\Cache\\ResettableInterface",
    "Symfony\\Contracts\\Service\\ResetInterface",
];

/// A `DoctrineDbalAdapter` as a PHP object (a container service).
#[derive(Debug, Clone)]
pub struct DoctrineDbalAdapterObject(pub Arc<DoctrineDbalAdapter>);

impl php2rs_compatibility_tools::value::PhpObject for DoctrineDbalAdapterObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        DOCTRINE_DBAL_ADAPTER_TYPES
            .iter()
            .any(|c| c.eq_ignore_ascii_case(class))
    }

    fn methods(&self) -> Vec<String> {
        crate::abstract_adapter::object_methods()
    }

    fn call_method(
        &self,
        name: &str,
        arguments: &[Value],
    ) -> Option<Result<Value, php2rs_compatibility_tools::value::value::Thrown>> {
        crate::abstract_adapter::call_object_method(&self.0, name, arguments)
    }
}
