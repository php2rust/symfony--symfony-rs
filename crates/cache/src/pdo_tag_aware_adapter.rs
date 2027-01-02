//! Port of Symfony\Component\Cache\Adapter\PdoTagAwareAdapter.php (feature
//! `pdo`): a pool over a table of a PDO database, as
//! [`PdoAdapter`](crate::pdo_adapter::PdoAdapter), that keeps the ids of the
//! items of each tag in a second table.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache Adapter/PdoTagAwareAdapter.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rust_doctrine_dbal::ParameterType;
use psr_cache::Throwable;

use crate::abstract_adapter::{AbstractAdapter, Backend};
use crate::abstract_tag_aware_adapter::{DeletedTags, TagData, TagStorage, delete_yield_tags};
use crate::marshaller::{self, MarshallerInterface, PhpException};
use crate::pdo_adapter::{ConnOrDsn, Options, Params, Pdo, PdoConnection, is_pdo_exception};
use crate::value_wrapper::Packed;
use crate::{PruneableInterface, TagAwareAdapterInterface};

/// `PdoTagAwareAdapter::class`.
pub const CLASS: &str = "Symfony\\Component\\Cache\\Adapter\\PdoTagAwareAdapter";

/// `PdoTagAwareAdapter`: an `AbstractTagAwareAdapter` over PDO tables.
pub type PdoTagAwareAdapter = AbstractAdapter<PdoTagAware>;

/// The names of the table of the tags, of its column and of its index
/// (`db_tags_table`, `db_tags_col`, `db_tags_tag_index_name`).
#[derive(Debug, Clone)]
pub struct TagOptions {
    pub table: String,
    pub col: String,
    pub index_name: String,
}

impl Default for TagOptions {
    fn default() -> Self {
        Self {
            table: "cache_tags".to_owned(),
            col: "item_tag".to_owned(),
            index_name: "idx_cache_tags_item_tag".to_owned(),
        }
    }
}

impl TagOptions {
    /// The `db_tag_*` options of the constructor.
    #[must_use]
    pub fn from_array(options: &PhpArray) -> Self {
        let mut out = Self::default();
        for (name, field) in [
            ("db_tags_table", &mut out.table),
            ("db_tags_col", &mut out.col),
            ("db_tags_tag_index_name", &mut out.index_name),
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

/// The storage of a [`PdoTagAwareAdapter`].
#[derive(Debug)]
pub struct PdoTagAware {
    /// The table of the items (`PdoTrait`).
    items: Pdo,
    tags: TagOptions,
}

impl AbstractAdapter<PdoTagAware> {
    /// `new PdoTagAwareAdapter($connOrDsn, $namespace, $defaultLifetime,
    /// $options, $marshaller)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for a DBAL URL or a namespace
    /// with a character other than `[-+.A-Za-z0-9]`.
    pub fn create(
        conn_or_dsn: ConnOrDsn,
        namespace: &[u8],
        default_lifetime: i64,
        options: Options,
        tag_options: TagOptions,
        marshaller: Option<Arc<dyn MarshallerInterface>>,
    ) -> Result<Self, Throwable> {
        let backend = PdoTagAware {
            items: Pdo::init(CLASS, conn_or_dsn, namespace, options, marshaller)?,
            tags: tag_options,
        };
        Self::new(backend, namespace, default_lifetime)
    }
}

impl PdoTagAware {
    /// `getConnection()`: connects on first use.
    ///
    /// # Errors
    ///
    /// The `PDOException` of connecting.
    pub fn get_connection(&self) -> Result<PdoConnection, Throwable> {
        self.items.get_connection()
    }

    /// `createTagsTable()`.
    fn create_tags_table(&self) -> Result<(), Throwable> {
        let id_col = &self.items.options().id_col;
        let TagOptions {
            table,
            col,
            index_name,
        } = &self.tags;
        let index = format!("CREATE INDEX {index_name} ON {table}({col})");
        // the statements run one by one: Oracle rejects batches
        let statements = match self.items.get_driver()? {
            // We use varbinary for the ID column because it prevents
            // unwanted conversions
            "mysql" => vec![format!(
                "CREATE TABLE {table} ({id_col} VARBINARY(255) NOT NULL, {col} VARBINARY(255) NOT NULL, PRIMARY KEY({id_col}, {col}), INDEX {index_name}({col})) ENGINE = InnoDB"
            )],
            "sqlite" => vec![
                format!(
                    "CREATE TABLE {table} ({id_col} TEXT NOT NULL, {col} TEXT NOT NULL, PRIMARY KEY ({id_col}, {col}))"
                ),
                index,
            ],
            "pgsql" | "sqlsrv" => vec![
                format!(
                    "CREATE TABLE {table} ({id_col} VARCHAR(255) NOT NULL, {col} VARCHAR(255) NOT NULL, PRIMARY KEY({id_col}, {col}))"
                ),
                index,
            ],
            "oci" => vec![
                format!(
                    "CREATE TABLE {table} ({id_col} VARCHAR2(255) NOT NULL, {col} VARCHAR2(255) NOT NULL, PRIMARY KEY({id_col}, {col}))"
                ),
                index,
            ],
            driver => {
                return Err(PhpException::thrown(
                    "DomainException",
                    format!(
                        "Creating the cache table is currently not implemented for PDO driver \"{driver}\"."
                    ),
                ));
            }
        };
        let conn = self.get_connection()?;
        for statement in statements {
            conn.exec(&statement)?;
        }
        Ok(())
    }

    /// The statement of `doSave()` that adds an id to a tag.
    fn add_tag_sql(&self, driver: &str) -> Result<String, Throwable> {
        let id_col = &self.items.options().id_col;
        let TagOptions { table, col, .. } = &self.tags;
        let insert = format!("INSERT INTO {table} ({id_col}, {col}) VALUES (:id, :tagId)");
        Ok(match driver {
            "mysql" => format!(
                "{insert} ON DUPLICATE KEY UPDATE {id_col} = VALUES({id_col}), {col} = VALUES({col})"
            ),
            // DUAL is Oracle specific dummy table
            "oci" => format!(
                "MERGE INTO {table} USING DUAL ON ({id_col} = ? AND {col} = ?) WHEN NOT MATCHED THEN INSERT ({id_col}, {col}) VALUES (?, ?)"
            ),
            // MERGE is only available since SQL Server 2008 and must be
            // terminated by semicolon. It also requires HOLDLOCK
            "sqlsrv" if self.items.server_is_at_least("10")? => format!(
                "MERGE INTO {table} WITH (HOLDLOCK) USING (SELECT 1 AS dummy) AS src ON ({id_col} = ? AND {col} = ?) WHEN NOT MATCHED THEN INSERT ({id_col}, {col}) VALUES (?, ?);"
            ),
            "sqlite" => format!("INSERT OR REPLACE{}", &insert[6..]),
            "pgsql" if self.items.server_is_at_least("9.5")? => format!(
                "{insert} ON CONFLICT ({id_col}, {col}) DO UPDATE SET ({id_col}, {col}) = (EXCLUDED.{id_col}, EXCLUDED.{col})"
            ),
            driver => {
                return Err(PhpException::thrown(
                    "DomainException",
                    format!(
                        "Caching support is currently not implemented for PDO driver \"{driver}\"."
                    ),
                ));
            }
        })
    }

    /// Runs a statement; the table of the tags is created when it is
    /// missing.
    fn run(&self, sql: &str, params: &[(Key, Value, ParameterType)]) -> Result<(), Throwable> {
        let create_table = || self.create_tags_table();
        let mut statement = self.items.prepare_with_fallback(sql, &create_table)?;
        statement.bind(params)?;
        self.items
            .execute_with_fallback(&mut statement, &create_table)?;
        Ok(())
    }

    /// Runs a statement for each id of each tag; an id whose statement
    /// throws a `PDOException` goes to `$failed`.
    fn run_for_each(
        &self,
        tag_data: &TagData,
        failed: &mut Vec<Vec<u8>>,
        sql: &str,
        params: impl Fn(&[u8], &[u8]) -> Params,
    ) -> Result<(), Throwable> {
        for (tag_id, ids) in tag_data {
            for id in ids {
                if failed.contains(id) {
                    continue;
                }
                match self.run(sql, &params(id, tag_id)) {
                    Err(e) if is_pdo_exception(&e) => failed.push(id.clone()),
                    result => result?,
                }
            }
        }
        Ok(())
    }

    /// `pruneOrphanedTags()`: removes the ids that no item has any more.
    fn prune_orphaned_tags(&self) -> bool {
        let Options { table, id_col, .. } = self.items.options();
        let tags_table = &self.tags.table;
        // a PDOException is caught; prune() cannot give another error
        let _ = self.run(
            &format!(
                "DELETE FROM {tags_table} WHERE NOT EXISTS (SELECT 1 FROM {table} WHERE {table}.{id_col} = {tags_table}.{id_col})"
            ),
            &[],
        );
        true
    }
}

/// `$id` and `$tagId`, bound by name.
fn named(id: &[u8], tag_id: &[u8]) -> Params {
    [(":id", id), (":tagId", tag_id)]
        .into_iter()
        .map(|(name, value)| (Key::from(name), Pdo::id_value(value), ParameterType::String))
        .collect()
}

impl Backend for PdoTagAware {
    const CLASS: &'static str = CLASS;

    fn max_id_length(&self) -> Option<usize> {
        self.items.max_id_length()
    }

    fn encode_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>, Throwable> {
        self.items.encode_key(key)
    }

    fn do_fetch(&self, ids: &[Vec<u8>]) -> Result<Vec<(Vec<u8>, Packed)>, Throwable> {
        self.items.do_fetch(ids)
    }

    fn do_have(&self, id: &[u8]) -> Result<bool, Throwable> {
        self.items.do_have(id)
    }

    fn do_clear(&self, namespace: &[u8]) -> Result<bool, Throwable> {
        // otherwise the tags would delete the items that are saved again under the same keys
        Ok(self.items.do_clear(namespace)? && self.prune_orphaned_tags())
    }

    fn do_delete(&self, ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        self.items.do_delete(ids)
    }

    fn do_save(&self, values: &[(Vec<u8>, Packed)], lifetime: i64) -> Result<bool, Throwable> {
        let values: Vec<(Vec<u8>, Value)> = values
            .iter()
            .map(|(id, packed)| (id.clone(), marshaller::pack(packed)))
            .collect();
        Ok(self
            .do_save_tagged(&values, lifetime, &TagData::new(), &TagData::new())?
            .is_empty())
    }

    fn tag_storage(&self) -> Option<&dyn TagStorage> {
        Some(self)
    }

    fn prune_storage(&self) -> Option<bool> {
        Some(PruneableInterface::prune(self))
    }

    fn close_on_shutdown(&self) {
        self.items.close_on_shutdown();
    }

    fn duplicate(&self) -> Self {
        Self {
            items: self.items.duplicate(),
            tags: self.tags.clone(),
        }
    }
}

impl TagStorage for PdoTagAware {
    /// No need for a prefix here, should improve lookup time.
    fn tags_prefix(&self) -> &'static [u8] {
        b""
    }

    fn do_save_tagged(
        &self,
        values: &[(Vec<u8>, Value)],
        lifetime: i64,
        add_tag_data: &TagData,
        remove_tag_data: &TagData,
    ) -> Result<Vec<Vec<u8>>, Throwable> {
        let mut failed = self.items.save_items(values, lifetime)?;

        let driver = self.items.get_driver()?;
        let add_sql = self.add_tag_sql(driver)?;
        let positional = matches!(driver, "sqlsrv" | "oci");
        self.run_for_each(add_tag_data, &mut failed, &add_sql, |id, tag_id| {
            if positional {
                Pdo::positional([id, tag_id, id, tag_id].map(Pdo::id_value), 1)
            } else {
                named(id, tag_id)
            }
        })?;

        let remove_sql = format!(
            "DELETE FROM {} WHERE {}=:id AND {}=:tagId",
            self.tags.table,
            self.items.options().id_col,
            self.tags.col
        );
        self.run_for_each(remove_tag_data, &mut failed, &remove_sql, named)?;

        Ok(failed)
    }

    fn do_delete_yield_tags(
        &self,
        ids: &[Vec<u8>],
        tags: &mut DeletedTags,
    ) -> Result<(), Throwable> {
        delete_yield_tags(self, ids, tags)
    }

    fn do_delete_tag_relations(&self, tag_data: &TagData) -> Result<bool, Throwable> {
        let create_table = || self.create_tags_table();
        for (tag_id, ids) in tag_data {
            if ids.is_empty() {
                continue;
            }
            let mut statement = self.items.prepare_with_fallback(
                &format!(
                    "DELETE FROM {} WHERE {} = ? AND {} IN ({})",
                    self.tags.table,
                    self.tags.col,
                    self.items.options().id_col,
                    Pdo::placeholders(ids.len())
                ),
                &create_table,
            )?;
            statement.bind(&Pdo::positional(
                std::iter::once(tag_id)
                    .chain(ids)
                    .map(|value| Pdo::id_value(value)),
                1,
            ))?;
            self.items.execute_in_savepoint(|| statement.run())?;
        }
        Ok(true)
    }

    fn do_invalidate(&self, tag_ids: &[Vec<u8>]) -> Result<bool, Throwable> {
        let Options { table, id_col, .. } = self.items.options();
        let TagOptions {
            table: tags_table,
            col,
            ..
        } = &self.tags;
        let placeholders = Pdo::placeholders(tag_ids.len());
        let statements = [
            format!(
                "DELETE FROM {table} WHERE {id_col} IN (SELECT {id_col} FROM {tags_table} WHERE {col} IN ({placeholders}))"
            ),
            // otherwise the tags would delete the items that are saved again under the same keys,
            // except the ones saved meanwhile, as an item is written before its tags
            format!(
                "DELETE FROM {tags_table} WHERE {col} IN ({placeholders}) AND NOT EXISTS (SELECT 1 FROM {table} WHERE {table}.{id_col} = {tags_table}.{id_col})"
            ),
        ];
        let params = Pdo::positional(tag_ids.iter().map(|id| Pdo::id_value(id)), 1);
        let result = statements
            .iter()
            .try_for_each(|sql| self.items.execute(sql, &params).map(|_| ()));
        self.items.without_table(result)?;
        Ok(true)
    }
}

impl PruneableInterface for PdoTagAware {
    fn prune(&self) -> bool {
        PruneableInterface::prune(&self.items) && self.prune_orphaned_tags()
    }
}

impl TagAwareAdapterInterface for PdoTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}

impl symfony_cache_contracts::TagAwareCacheInterface for PdoTagAwareAdapter {
    fn invalidate_tags(&self, tags: &[&[u8]]) -> Result<bool, Throwable> {
        self.invalidate_tags_of(tags)
    }
}
