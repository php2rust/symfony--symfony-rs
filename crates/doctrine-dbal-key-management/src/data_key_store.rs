//! Port of DataKeyStore.php: the data keys in a table of the database.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-dbal-key-management DataKeyStore.php

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use php2rust_doctrine_dbal::driver::poll_now;
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{
    Column, ColumnEditor, Index, PrimaryKeyConstraint, Schema, Table,
};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{
    Connection, Exception, ParameterType, ParameterTypes, WrapperParameterType,
};
use symfony_clock::PsrClockInterface;
use symfony_key_management::container::KmsContainerInterface;
use symfony_key_management::exception::{
    Result, data_key_not_found, decryption_failed, invalid_argument, logic, text,
};
use symfony_key_management::{
    Ciphertext, DataKey, DataKeyHandle, DataKeyKms, DataKeyStoreInterface,
    RewrappableDataKeyStoreInterface, StoredDataKey,
};
use symfony_uid::AbstractUid as _;
use symfony_uid::uuid::{Static, Uuid, UuidClass};

use crate::binary_column::bytes;

const MAX_SCOPE_LENGTH: usize = 191;

const COLUMNS: &str = "id, scope, key_material, master_key_id, client, binding";

const BINARY: ParameterType = ParameterType::Binary;
const STRING: ParameterType = ParameterType::String;

/// `$this->connection->executeStatement(...)`, which the caller of
/// [`DataKeyStore::configure_schema`] gets.
pub type ExecuteStatement<'a> = dyn Fn(&str) -> Result<i64> + 'a;

/// The optional arguments of `new DataKeyStore()`.
#[derive(Debug, Clone)]
pub struct DataKeyStoreOptions {
    pub table: String,
    /// The length of the data keys to generate.
    pub key_bytes: i64,
    /// The age from which [`DataKeyStoreInterface::current`] rotates;
    /// `None` for never.
    pub max_age_seconds: Option<i64>,
    pub clock: Option<Arc<dyn PsrClockInterface>>,
    /// Whether the backend authenticates the wrapping of a data key, see
    /// [`StoredDataKey::wrapping_context_for`]. Not all backends can: they
    /// refuse to wrap when they get a context.
    pub bind_wrapping_context: bool,
}

impl Default for DataKeyStoreOptions {
    fn default() -> Self {
        Self {
            table: DataKeyStore::DEFAULT_TABLE.to_owned(),
            key_bytes: 32,
            max_age_seconds: Some(DataKeyStore::DEFAULT_MAX_AGE_SECONDS),
            clock: None,
            bind_wrapping_context: false,
        }
    }
}

/// `final class DataKeyStore`: a store of data keys in a table.
///
/// The reference of a key is a `UUIDv7`, so the newest row of a scope is
/// the one with the highest id, and the id says when the key was made.
///
/// A scope and a reference are looked up once and then remembered. What
/// another process does to a row (a rotation, a deletion) is seen when the
/// key is retired, after [`Self::forget`], or in the next process.
pub struct DataKeyStore {
    connection: Arc<Connection>,
    clients: Arc<dyn KmsContainerInterface>,
    client: PhpString,
    master_key_id: PhpString,
    /// The first one signs, all of them verify.
    secrets: Vec<PhpString>,
    signing_secret: PhpString,
    options: DataKeyStoreOptions,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    /// By reference.
    handles: HashMap<PhpString, Arc<DataKeyHandle>>,
    /// The reference of the data key to encrypt with, by scope.
    current: HashMap<PhpString, PhpString>,
    /// The references of the keys whose row was inserted in a transaction
    /// that was not seen committed.
    uncommitted: HashSet<PhpString>,
    /// The instant from which a key is retired, by reference.
    retires_at: HashMap<PhpString, i64>,
}

impl fmt::Debug for DataKeyStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataKeyStore")
            .field("client", &self.client)
            .field("master_key_id", &self.master_key_id)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// A DBAL exception as a thrown PHP exception.
fn thrown(e: &Exception) -> Thrown {
    let mut thrown = Thrown::new(e.class(), e.message().clone(), e.code());
    thrown.previous = e.previous().map(|e| Box::new(self::thrown(e)));
    thrown
}

/// Runs a DBAL call now.
fn run<T>(future: impl Future<Output = Result<T, Exception>>) -> Result<T> {
    match poll_now(future) {
        Some(output) => output.map_err(|e| thrown(&e)),
        None => Err(Thrown::new(
            "Doctrine\\DBAL\\Exception",
            "a synchronous call cannot wait for the database: open the connection without the parameter \"async\"",
            0,
        )),
    }
}

fn uid_error(error: &symfony_uid::Error) -> Thrown {
    Thrown::new(error.class().name(), error.message(), 0)
}

/// The types of a list of parameters.
fn types(types: &[ParameterType]) -> ParameterTypes {
    (0_i64..)
        .zip(types)
        .map(|(i, &ty)| (Key::Int(i), WrapperParameterType::Parameter(ty)))
        .collect()
}

fn string(row: &PhpArray, column: &str) -> PhpString {
    row.get(&Key::from(column))
        .and_then(Value::to_php_string)
        .unwrap_or_default()
}

fn hydrate(row: &PhpArray) -> Result<StoredDataKey> {
    let binary = |column: &str| {
        let value = row.get(&Key::from(column)).unwrap_or(&Value::Null);
        bytes(DataKeyStore::CLASS, value)
    };
    Ok(StoredDataKey::new(
        binary("id")?,
        string(row, "scope"),
        Ciphertext::new(binary("key_material")?, string(row, "master_key_id")),
        string(row, "client"),
        binary("binding")?,
    ))
}

/// A scope has to fit in its column: a server that truncates would make two
/// long scopes share a key.
fn check_scope(scope: &[u8]) -> Result<()> {
    if scope.len() > MAX_SCOPE_LENGTH {
        return Err(invalid_argument(format!(
            "A scope is at most {MAX_SCOPE_LENGTH} bytes long, {} given.",
            scope.len()
        )));
    }
    Ok(())
}

fn column(name: &str, ty: &str, length: Option<i64>) -> ColumnEditor {
    Column::editor()
        .set_unquoted_name(name)
        .set_type_name(ty)
        .set_length(length)
        .set_not_null(true)
}

impl DataKeyStore {
    /// `DataKeyStore::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineDbal\\DataKeyStore";

    /// `DataKeyStore::DEFAULT_TABLE`.
    pub const DEFAULT_TABLE: &'static str = "key_management_data_keys";

    /// `DataKeyStore::DEFAULT_MAX_AGE_SECONDS`: thirty days.
    pub const DEFAULT_MAX_AGE_SECONDS: i64 = 2_592_000;

    /// `new DataKeyStore($connection, $clients, $client, $masterKeyId,
    /// $secret, …)`.
    ///
    /// * `clients`: the trusted KMS clients by name; each one must
    ///   generate data keys.
    /// * `client`, `master_key_id`: what wraps the keys that this store
    ///   makes.
    /// * `secrets`: authenticate the stored keys. The first one signs, all
    ///   of them verify, so a secret can be rotated.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for no secret or an empty one.
    pub fn new<S: Into<PhpString>>(
        connection: Arc<Connection>,
        clients: Arc<dyn KmsContainerInterface>,
        client: impl Into<PhpString>,
        master_key_id: impl Into<PhpString>,
        secrets: impl IntoIterator<Item = S>,
        options: DataKeyStoreOptions,
    ) -> Result<Self> {
        let secrets: Vec<PhpString> = secrets.into_iter().map(Into::into).collect();
        match secrets.first() {
            Some(first) if secrets.iter().all(|secret| !secret.is_empty()) => Ok(Self {
                connection,
                clients,
                client: client.into(),
                master_key_id: master_key_id.into(),
                signing_secret: first.clone(),
                secrets,
                options,
                held: Mutex::default(),
            }),
            _ => Err(invalid_argument(
                "A data key store needs a secret, and none of its secrets can be empty.",
            )),
        }
    }

    /// `forget()`: drops the plaintexts and all that is remembered about
    /// them. The next call asks the database and the KMS. Call it between
    /// two units of work of a process that runs for a long time.
    pub fn forget(&self) {
        let held = std::mem::take(&mut *self.held());
        for handle in held.handles.values() {
            handle.release();
        }
    }

    /// `createTable()`.
    ///
    /// # Errors
    ///
    /// The exception of DBAL.
    pub fn create_table(&self) -> Result<()> {
        let schema = Schema::editor().create().map_err(|e| thrown(&e))?;
        let schema = self.configure_schema(schema, &mut |_| Ok(true))?;
        let platform = run(self.connection.get_database_platform())?;
        for sql in schema.to_sql(platform).map_err(|e| thrown(&e))? {
            self.execute(&sql)?;
        }
        Ok(())
    }

    /// `configureSchema($schema, $isSameDatabase)`: adds the table to the
    /// schema if it is not there.
    ///
    /// # Errors
    ///
    /// What `is_same_database` throws, and the exception of DBAL.
    pub fn configure_schema(
        &self,
        schema: Schema,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> Result<bool>,
    ) -> Result<Schema> {
        if schema.has_table(&self.options.table) || !is_same_database(&|sql| self.execute(sql))? {
            return Ok(schema);
        }
        self.build_schema_table()
            .and_then(|table| schema.edit().add_table(table).create())
            .map_err(|e| thrown(&e))
    }

    fn build_schema_table(&self) -> Result<Table, Exception> {
        let table = &self.options.table;
        #[expect(clippy::cast_possible_wrap, reason = "a small constant")]
        let scope_length = MAX_SCOPE_LENGTH as i64;
        Table::editor()
            .set_unquoted_name(table, None)
            .add_column(
                column("id", Types::BINARY, Some(16))
                    .set_fixed(true)
                    .create()?,
            )
            .add_column(column("scope", Types::STRING, Some(scope_length)).create()?)
            .add_column(column("key_material", Types::BLOB, None).create()?)
            .add_column(column("master_key_id", Types::STRING, Some(255)).create()?)
            .add_column(column("client", Types::STRING, Some(64)).create()?)
            .add_column(
                column("binding", Types::BINARY, Some(32))
                    .set_fixed(true)
                    .create()?,
            )
            .add_primary_key_constraint(PrimaryKeyConstraint::new(
                None,
                vec![UnqualifiedName::unquoted("id")?],
                true,
            )?)
            .add_index(
                Index::editor()
                    .set_unquoted_name(&format!("{table}_scope_idx"))
                    .add_unquoted_column_name("scope", None)
                    .add_unquoted_column_name("id", None),
            )
            .create()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn execute(&self, sql: &str) -> Result<i64> {
        run(self
            .connection
            .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new()))
    }

    /// `remembered($scope)`: the key of a scope while it can be used.
    fn remembered(&self, scope: &[u8]) -> Result<Option<Arc<DataKeyHandle>>> {
        let scope = PhpString::from(scope);
        let Some(reference) = self.held().current.get(&scope).cloned() else {
            return Ok(None);
        };
        let Some(handle) = self.retained(&reference)? else {
            self.held().current.remove(&scope);
            return Ok(None);
        };
        Ok((!self.is_retired(&reference)?).then_some(handle))
    }

    /// `retained($reference)`: the plaintext of a reference, while its
    /// handle holds it and its row was not rolled back. The age of the key
    /// has no effect here: it says only what a scope encrypts with next.
    fn retained(&self, reference: &PhpString) -> Result<Option<Arc<DataKeyHandle>>> {
        let (handle, uncommitted) = {
            let held = self.held();
            let handle = held.handles.get(reference).cloned();
            (handle, held.uncommitted.contains(reference))
        };
        let Some(handle) = handle.filter(|handle| !handle.is_released()) else {
            return Ok(None);
        };
        if uncommitted && !self.row_still_exists(reference)? {
            handle.release();
            let mut held = self.held();
            held.handles.remove(reference);
            held.uncommitted.remove(reference);
            held.retires_at.remove(reference);
            return Ok(None);
        }
        Ok(Some(handle))
    }

    /// `rowStillExists($reference)`: a row that was inserted in a
    /// transaction is looked up again until it is seen outside of any
    /// transaction, because a rollback removes it.
    fn row_still_exists(&self, reference: &PhpString) -> Result<bool> {
        let exists = run(self.connection.fetch_one(
            &format!("SELECT 1 FROM {} WHERE id = ?", self.options.table),
            &php_array![Value::String(reference.clone())],
            &types(&[BINARY]),
        ))?
        .is_some();
        if exists && !self.connection.is_transaction_active() {
            self.held().uncommitted.remove(reference);
        }
        Ok(exists)
    }

    fn handle_for(&self, row: &StoredDataKey) -> Result<Arc<DataKeyHandle>> {
        let client = self.client_for(row.client.as_bytes())?;
        let kept = self.held().handles.get(&row.reference).cloned();
        let handle = if let Some(handle) = kept.filter(|handle| !handle.is_released()) {
            handle
        } else {
            let context = self.wrapping_context_of(row);
            let data_key = client.unwrap_data_key(&row.wrapped, context.as_bytes())?;
            Arc::new(DataKeyHandle::new(row.reference.clone(), &data_key)?)
        };

        if !handle.use_key(|plaintext| Ok(row.is_bound(plaintext, &self.secrets, false)))? {
            handle.release();
            return Err(decryption_failed(None));
        }

        self.held()
            .handles
            .insert(row.reference.clone(), Arc::clone(&handle));
        Ok(handle)
    }

    fn client_for(&self, name: &[u8]) -> Result<Arc<dyn DataKeyKms>> {
        if !self.clients.has(name) {
            return Err(logic(text(&[
                b"No KMS client named \"",
                name,
                b"\" is registered on the data key store.",
            ])));
        }
        self.clients.get(name)?.data_key_kms().ok_or_else(|| {
            logic(text(&[
                b"The KMS client \"",
                name,
                b"\" cannot generate data keys, so it cannot back a data key store.",
            ]))
        })
    }

    /// `wrappingContext($reference, $scope)`: empty for a store that was
    /// not told to bind a context.
    fn wrapping_context(&self, reference: &[u8], scope: &[u8]) -> PhpString {
        if self.options.bind_wrapping_context {
            StoredDataKey::wrapping_context_for(reference, scope)
        } else {
            PhpString::default()
        }
    }

    fn is_retired(&self, reference: &PhpString) -> Result<bool> {
        let Some(max_age) = self.options.max_age_seconds else {
            return Ok(false);
        };
        let now = self
            .options
            .clock
            .as_ref()
            .map_or_else(php2rs_compatibility_tools::value::clock::time, |clock| {
                clock.now().get_timestamp()
            });
        let known = self.held().retires_at.get(reference).copied();
        let retires_at = if let Some(retires_at) = known {
            retires_at
        } else {
            let retires_at = retirement_of(reference.as_bytes(), max_age)?;
            self.held().retires_at.insert(reference.clone(), retires_at);
            retires_at
        };
        Ok(now >= retires_at)
    }
}

/// `retirementOf($reference)`: the `UUIDv7` says when the key was made.
///
/// One that is made while others share its millisecond is moved forward to
/// keep the order, so it can be ahead of the clock: with a maximum age of
/// zero the key is retired at once.
fn retirement_of(reference: &[u8], max_age: i64) -> Result<i64> {
    let uuid =
        Uuid::from_binary(Static::Class(UuidClass::Uuid), reference).map_err(|e| uid_error(&e))?;
    let Some(created) = uuid.get_date_time() else {
        return Ok(i64::MAX);
    };
    if max_age == 0 {
        return Ok(0);
    }
    let created = created.map_err(|e| uid_error(&e))?.get_timestamp();
    Ok(created.saturating_add(max_age))
}

impl DataKeyStoreInterface for DataKeyStore {
    fn class(&self) -> &str {
        Self::CLASS
    }

    /// The current key of a scope is its newest row.
    fn current(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        check_scope(scope)?;
        if let Some(handle) = self.remembered(scope)? {
            return Ok(handle);
        }

        let sql = run(self.connection.get_database_platform())?
            .modify_limit_query(
                &format!(
                    "SELECT {COLUMNS} FROM {} WHERE scope = :scope ORDER BY id DESC",
                    self.options.table
                ),
                Some(1),
                0,
            )
            .map_err(|e| thrown(&e.into()))?;
        let row = run(self.connection.fetch_associative(
            &sql,
            &php_array!["scope" => Value::string(scope)],
            &ParameterTypes::new(),
        ))?;
        let Some(row) = row else {
            return self.rotate(scope);
        };

        let stored = hydrate(&row)?;
        if self.is_retired(&stored.reference)? {
            return self.rotate(scope);
        }

        let handle = self.handle_for(&stored)?;
        self.held()
            .current
            .insert(PhpString::from(scope), stored.reference);
        Ok(handle)
    }

    fn get(&self, reference: &[u8]) -> Result<Arc<DataKeyHandle>> {
        let key = PhpString::from(reference);
        if let Some(handle) = self.retained(&key)? {
            return Ok(handle);
        }

        let row = run(self.connection.fetch_associative(
            &format!("SELECT {COLUMNS} FROM {} WHERE id = ?", self.options.table),
            &php_array![Value::String(key)],
            &types(&[BINARY]),
        ))?
        .ok_or_else(|| data_key_not_found(reference, None))?;
        self.handle_for(&hydrate(&row)?)
    }
}

impl RewrappableDataKeyStoreInterface for DataKeyStore {
    fn all(&self, client: Option<&[u8]>) -> Result<Vec<StoredDataKey>> {
        let filter = if client.is_some() {
            " WHERE client = ?"
        } else {
            ""
        };
        let rows = run(self.connection.fetch_all_associative(
            &format!(
                "SELECT {COLUMNS} FROM {}{filter} ORDER BY id ASC",
                self.options.table
            ),
            &PhpArray::list(client.map(Value::string)),
            &ParameterTypes::new(),
        ))?;
        rows.iter().map(hydrate).collect()
    }

    /// A handle that is kept stays valid: the data key is the same. The row
    /// is only updated if it still has the scope and the binding of `row`.
    fn rewrap(
        &self,
        row: &StoredDataKey,
        rewrapped: &DataKey,
        client: &[u8],
        accept_v1_binding: bool,
    ) -> Result<()> {
        self.client_for(client)?;

        let binding = rewrapped.use_key(|plaintext| {
            if !row.is_bound(plaintext, &self.secrets, accept_v1_binding) {
                return Err(decryption_failed(None));
            }
            Ok(StoredDataKey::binding_for(
                row.reference.as_bytes(),
                row.scope.as_bytes(),
                plaintext,
                self.signing_secret.as_bytes(),
            ))
        })?;

        let updated = run(self.connection.execute_statement(
            &format!(
                "UPDATE {} SET key_material = ?, master_key_id = ?, client = ?, binding = ? WHERE id = ? AND scope = ? AND binding = ?",
                self.options.table
            ),
            &PhpArray::list(
                [
                    rewrapped.wrapped.blob.clone(),
                    rewrapped.wrapped.key_id.clone(),
                    PhpString::from(client),
                    binding,
                    row.reference.clone(),
                    row.scope.clone(),
                    row.binding.clone(),
                ]
                .map(Value::String),
            ),
            &types(&[BINARY, STRING, STRING, BINARY, BINARY, STRING, BINARY]),
        ))?;
        if updated == 0 {
            return Err(data_key_not_found(row.reference.as_bytes(), None));
        }
        Ok(())
    }

    fn wrapping_context_of(&self, row: &StoredDataKey) -> PhpString {
        self.wrapping_context(row.reference.as_bytes(), row.scope.as_bytes())
    }

    /// The handle takes the plaintext out of the [`DataKey`]: a store
    /// unwraps once and encrypts many payloads.
    fn rotate(&self, scope: &[u8]) -> Result<Arc<DataKeyHandle>> {
        check_scope(scope)?;

        let now = self.options.clock.as_ref().map(|clock| clock.now());
        let uuid = Uuid::generate_v7(now.as_ref())
            .and_then(|uuid| Uuid::from_rfc4122(Static::Class(UuidClass::V7), uuid.as_bytes()))
            .map_err(|e| uid_error(&e))?;
        let reference = PhpString::from(uuid.to_binary());
        let data_key = self.client_for(self.client.as_bytes())?.generate_data_key(
            self.master_key_id.as_bytes(),
            self.options.key_bytes,
            self.wrapping_context(reference.as_bytes(), scope)
                .as_bytes(),
        )?;
        let handle = Arc::new(DataKeyHandle::new(reference.clone(), &data_key)?);
        let binding = handle.use_key(|plaintext| {
            Ok(StoredDataKey::binding_for(
                reference.as_bytes(),
                scope,
                plaintext,
                self.signing_secret.as_bytes(),
            ))
        })?;

        let types: ParameterTypes = ["id", "key_material", "binding"]
            .map(|name| (Key::from(name), WrapperParameterType::Parameter(BINARY)))
            .into_iter()
            .collect();
        run(self.connection.insert(
            &self.options.table,
            &php_array![
                "id" => Value::String(reference.clone()),
                "scope" => Value::string(scope),
                "key_material" => Value::String(data_key.wrapped.blob),
                "master_key_id" => Value::String(data_key.wrapped.key_id),
                "client" => Value::String(self.client.clone()),
                "binding" => Value::String(binding),
            ],
            &types,
        ))?;

        let mut held = self.held();
        if self.connection.is_transaction_active() {
            held.uncommitted.insert(reference.clone());
        }
        held.current
            .insert(PhpString::from(scope), reference.clone());
        held.handles.insert(reference, Arc::clone(&handle));
        Ok(handle)
    }
}
