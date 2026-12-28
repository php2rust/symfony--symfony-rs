//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Inbox\DoctrineInbox.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! `configureSchema()` builds the table with DBAL's editors (upstream's
//! `method_exists($schema, 'edit')` branch).
//!
//! Upstream: symfony/doctrine-messenger Inbox/DoctrineInbox.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rust_doctrine_dbal::schema::name::UnqualifiedName;
use php2rust_doctrine_dbal::schema::{Column, Index, PrimaryKeyConstraint, Schema, Table};
use php2rust_doctrine_dbal::types::Types;
use php2rust_doctrine_dbal::{ParameterTypes, WrapperParameterType};
use symfony_messenger::exception::{ExceptionClass, MessengerException, Result, Throwable};
use symfony_messenger::inbox::InboxInterface;
use symfony_messenger::transport::SetupableTransportInterface;

use crate::transport::connection::{ExecuteStatement, add_microseconds, list, now_utc};
use crate::transport::dbal::{
    DbalConnection, DbalThrowable, TABLE_EXISTS_EXCEPTION, UNIQUE_CONSTRAINT_VIOLATION_EXCEPTION,
    same_connection, types,
};

/// Records the messages that consumers handle in a database table.
///
/// A message can be recorded only in the database transaction of its
/// handlers, on the connection of the inbox. The record is committed with
/// the changes of the handlers, or rolled back with them so that a retry
/// handles the message again. When two workers get the same message, the
/// second worker waits until the transaction of the first one ends.
pub struct DoctrineInbox {
    connection: Arc<dyn DbalConnection>,
    table_name: String,
    retention: i64,
    gc_probability: f64,
}

/// `random_int(0, \PHP_INT_MAX) / \PHP_INT_MAX`.
fn random_fraction() -> Result<f64> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|_| -> Throwable {
        Arc::new(Thrown::new(
            "Random\\RandomException",
            "Could not gather sufficient random data",
            0,
        ))
    })?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP divides the integers as floats"
    )]
    let fraction = (u64::from_ne_bytes(bytes) >> 1) as f64 / i64::MAX as f64;
    Ok(fraction)
}

/// `['consumer' => $consumer, 'message_id' => $messageId]`.
fn key(consumer: &str, message_id: &str) -> PhpArray {
    let mut key = PhpArray::new();
    key.insert("consumer", Value::from(consumer));
    key.insert("message_id", Value::from(message_id));
    key
}

impl DoctrineInbox {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Inbox\\DoctrineInbox";

    /// The default `$tableName`.
    pub const TABLE_NAME: &'static str = "messenger_inbox";

    /// The default `$retention`: a week.
    pub const RETENTION: i64 = 604_800;

    /// The default `$gcProbability`.
    pub const GC_PROBABILITY: f64 = 0.001;

    /// `new DoctrineInbox($connection, $tableName, $retention,
    /// $gcProbability)`.
    ///
    /// * `retention`: the number of seconds a record is kept, which must
    ///   exceed the time a transport can take to redeliver a message.
    /// * `gc_probability`: the probability, from 0 to 1, that recording a
    ///   message removes the expired records of its consumer.
    pub fn new(
        connection: Arc<dyn DbalConnection>,
        table_name: impl Into<String>,
        retention: i64,
        gc_probability: f64,
    ) -> Self {
        Self {
            connection,
            table_name: table_name.into(),
            retention,
            gc_probability,
        }
    }

    /// `new DoctrineInbox($connection)`.
    pub fn on(connection: Arc<dyn DbalConnection>) -> Self {
        Self::new(
            connection,
            Self::TABLE_NAME,
            Self::RETENTION,
            Self::GC_PROBABILITY,
        )
    }

    /// Whether this record removes the expired ones.
    #[expect(clippy::float_cmp, reason = "PHP's 1.0 === $this->gcProbability")]
    fn collects_garbage(&self) -> Result<bool> {
        Ok(self.gc_probability > 0.0
            && (self.gc_probability == 1.0 || random_fraction()? <= self.gc_probability))
    }

    /// `configureSchema($schema, $forConnection, $isSameDatabase)`: adds
    /// the table of the inbox to the schema of a connection, when that
    /// connection reaches the database of the inbox.
    ///
    /// # Errors
    ///
    /// DBAL's exception.
    pub fn configure_schema(
        &self,
        schema: Schema,
        for_connection: &dyn DbalConnection,
        is_same_database: &mut dyn FnMut(&ExecuteStatement<'_>) -> bool,
    ) -> Result<Schema> {
        if schema.has_table(&self.table_name) {
            return Ok(schema);
        }

        let execute = |sql: &str| {
            self.connection
                .execute_statement(sql, &PhpArray::new(), &ParameterTypes::new())
        };
        if !same_connection(for_connection, self.connection.as_ref()) && !is_same_database(&execute)
        {
            return Ok(schema);
        }

        schema
            .edit()
            .add_table(self.build_schema_table()?)
            .create()
            .map_err(DbalThrowable::throwable)
    }

    fn build_schema_table(&self) -> Result<Table> {
        // MySQL 5.6 only supports 191 characters on an indexed column in utf8mb4 mode
        let string = |name: &str| {
            Column::editor()
                .set_unquoted_name(name)
                .set_type_name(Types::STRING)
                .set_length(Some(190))
                .set_not_null(true)
                .create()
        };
        let build = || {
            Table::editor()
                .set_unquoted_name(&self.table_name, None)
                .add_column(string("consumer")?)
                .add_column(string("message_id")?)
                .add_column(
                    Column::editor()
                        .set_unquoted_name("handled_at")
                        .set_type_name(Types::DATETIME_IMMUTABLE)
                        .set_not_null(true)
                        .create()?,
                )
                .add_primary_key_constraint(PrimaryKeyConstraint::new(
                    None,
                    vec![
                        UnqualifiedName::unquoted("consumer")?,
                        UnqualifiedName::unquoted("message_id")?,
                    ],
                    true,
                )?)
                .add_index(
                    Index::editor()
                        .add_unquoted_column_name("consumer", None)
                        .add_unquoted_column_name("handled_at", None),
                )
                .create()
        };
        build().map_err(DbalThrowable::throwable)
    }
}

impl InboxInterface for DoctrineInbox {
    fn record(&self, consumer: &str, message_id: &str) -> Result<bool> {
        if !self.connection.is_transaction_active() {
            return Err(MessengerException::new(
                ExceptionClass::Logic,
                format!(
                    "Cannot record message \"{message_id}\" for \"{consumer}\" outside of a database transaction. Run the handlers in a transaction on the connection of the inbox, as the \"doctrine_transaction\" middleware does."
                ),
            )
            .into_throwable());
        }

        let now = now_utc();

        // the nested transaction is a savepoint, so that a failed insert doesn't abort the transaction of the handlers on PostgreSQL
        self.connection.begin_transaction()?;

        let mut data = key(consumer, message_id);
        data.insert("handled_at", now.clone().object());
        let mut data_types = ParameterTypes::new();
        data_types.insert(
            "handled_at".into(),
            WrapperParameterType::from(Types::DATETIME_IMMUTABLE),
        );

        let inserted = self
            .connection
            .insert(&self.table_name, &data, &data_types)
            .and_then(|_| self.connection.commit());
        if let Err(e) = inserted {
            self.connection.roll_back()?;

            return if e.is_a(UNIQUE_CONSTRAINT_VIOLATION_EXCEPTION) {
                Ok(false)
            } else {
                Err(e)
            };
        }

        if self.collects_garbage()? {
            let expired = add_microseconds(&now, -self.retention.saturating_mul(1_000_000));
            self.connection.execute_statement(
                &format!(
                    "DELETE FROM {} WHERE consumer = ? AND handled_at < ?",
                    self.table_name
                ),
                &list(vec![Value::from(consumer), expired.object()]),
                &types(&[Types::STRING, Types::DATETIME_IMMUTABLE]),
            )?;
        }

        Ok(true)
    }

    fn as_setupable(&self) -> Option<&dyn SetupableTransportInterface> {
        Some(self)
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }

    fn forget(&self, consumer: &str, message_id: &str) -> Result<()> {
        self.connection
            .delete(&self.table_name, &key(consumer, message_id))
            .map(drop)
    }
}

impl SetupableTransportInterface for DoctrineInbox {
    fn setup(&self) -> Result<()> {
        let schema_manager = self.connection.create_schema_manager()?;
        let schema = Schema::new(
            Vec::new(),
            Vec::new(),
            Some(schema_manager.create_schema_config()?),
            &[],
        )
        .map_err(DbalThrowable::throwable)?;
        let schema = self.configure_schema(schema, self.connection.as_ref(), &mut |_| true)?;
        let table = schema
            .get_table(&self.table_name)
            .map_err(DbalThrowable::throwable)?;

        match schema_manager.create_table(table) {
            Err(e) if !e.is_a(TABLE_EXISTS_EXCEPTION) => Err(e),
            _ => Ok(()),
        }
    }
}
