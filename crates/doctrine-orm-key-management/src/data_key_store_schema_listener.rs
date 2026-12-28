//! Port of SchemaListener/DataKeyStoreSchemaListener.php: adds the table of
//! the data key store to the schema that the ORM makes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-orm-key-management SchemaListener/DataKeyStoreSchemaListener.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs;
use symfony_doctrine_bridge::schema_listener::{IsSameDatabaseChecker, filter_schema_changes};
use symfony_doctrine_dbal_key_management::DataKeyStore;

/// `class DataKeyStoreSchemaListener`: declares the table of each
/// [`DataKeyStore`] in the schema, without the tables that the schema
/// assets filter excludes.
#[derive(Clone, Default)]
pub struct DataKeyStoreSchemaListener {
    stores: Vec<Arc<dyn Any + Send + Sync>>,
}

impl fmt::Debug for DataKeyStoreSchemaListener {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DataKeyStoreSchemaListener")
            .field("stores", &self.stores.len())
            .finish()
    }
}

impl DataKeyStoreSchemaListener {
    /// `DataKeyStoreSchemaListener::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\KeyManagement\\Bridge\\DoctrineOrm\\SchemaListener\\DataKeyStoreSchemaListener";

    /// `new DataKeyStoreSchemaListener($stores)`. A store that is not a
    /// [`DataKeyStore`] is ignored.
    #[must_use]
    pub fn new(stores: Vec<Arc<dyn Any + Send + Sync>>) -> Self {
        Self { stores }
    }

    /// `postGenerateSchema($event)`.
    ///
    /// # Errors
    ///
    /// What the store or the schema filter throws.
    pub fn post_generate_schema(&self, event: &GenerateSchemaEventArgs) -> Result<(), Thrown> {
        let connection = Arc::clone(event.get_entity_manager().get_connection());
        let mut schema = event.with_schema(|schema| schema.clone());

        for store in &self.stores {
            let Some(store) = store.downcast_ref::<DataKeyStore>() else {
                continue;
            };
            let is_same_database = IsSameDatabaseChecker::new(Arc::clone(&connection));
            schema = filter_schema_changes(schema, &connection, |schema| {
                store.configure_schema(schema, &mut |execute| is_same_database.check(execute))
            })?;
        }

        event.set_schema(schema);
        Ok(())
    }
}
