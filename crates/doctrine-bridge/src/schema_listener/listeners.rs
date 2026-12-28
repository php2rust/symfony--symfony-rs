//! Port of the six concrete schema listeners. Each one calls
//! `configureSchema()` of its objects through
//! [`filter_schema_changes`] and sets the event's schema.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge SchemaListener/DoctrineDbalCacheAdapterSchemaListener.php SchemaListener/LockStoreSchemaListener.php SchemaListener/MessengerInboxDoctrineSchemaListener.php SchemaListener/MessengerTransportDoctrineSchemaListener.php SchemaListener/PdoSessionHandlerSchemaListener.php SchemaListener/RememberMeTokenProviderDoctrineSchemaListener.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_orm::tools::event::GenerateSchemaEventArgs;

use super::{IsSameDatabaseChecker, SchemaConfigurable, SchemaConfigurator, filter_schema_changes};

/// The body every listener shares: `configureSchema()` of each
/// configurator in turn, then `$event->setSchema($schema)`.
fn post_generate_schema<'a>(
    event: &GenerateSchemaEventArgs,
    configurators: impl IntoIterator<Item = &'a dyn SchemaConfigurator>,
) -> Result<(), Thrown> {
    let connection = Arc::clone(event.get_entity_manager().get_connection());
    let mut schema = event.with_schema(|schema| schema.clone());

    for configurator in configurators {
        let is_same_database_checker = IsSameDatabaseChecker::new(Arc::clone(&connection));
        schema = filter_schema_changes(schema, &connection, |schema| {
            configurator.configure_schema(schema, &connection, &is_same_database_checker)
        })?;
    }

    event.set_schema(schema);
    Ok(())
}

/// A listener that takes every object.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the selector shape every listener shares"
)]
fn every(item: &dyn SchemaConfigurator) -> Option<&dyn SchemaConfigurator> {
    Some(item)
}

/// A listener that takes the objects of one class.
fn configurable(item: &dyn SchemaConfigurable) -> Option<&dyn SchemaConfigurator> {
    item.schema_configurator()
}

macro_rules! listener {
    ($(#[$doc:meta])* $name:ident, $class:literal, $item:ty, $select:path) => {
        $(#[$doc])*
        #[derive(Clone)]
        pub struct $name {
            items: Vec<Arc<$item>>,
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($name)).finish_non_exhaustive()
            }
        }

        impl $name {
            #[doc = concat!("`", $class, "`.")]
            pub const CLASS: &'static str = $class;

            /// `new Listener($items)`.
            #[must_use]
            pub fn new(items: Vec<Arc<$item>>) -> Self {
                Self { items }
            }

            /// `postGenerateSchema($event)`.
            ///
            /// # Errors
            ///
            /// What a `configureSchema()` or the schema filter throws.
            pub fn post_generate_schema(&self, event: &GenerateSchemaEventArgs) -> Result<(), Thrown> {
                post_generate_schema(event, self.items.iter().filter_map(|item| $select(&**item)))
            }
        }
    };
}

listener!(
    /// `DoctrineDbalCacheAdapterSchemaListener`: every object is a
    /// `DoctrineDbalAdapter`.
    DoctrineDbalCacheAdapterSchemaListener,
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\DoctrineDbalCacheAdapterSchemaListener",
    dyn SchemaConfigurator,
    every
);

listener!(
    /// `LockStoreSchemaListener`: the stores that are a
    /// `DoctrineDbalStore`.
    LockStoreSchemaListener,
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\LockStoreSchemaListener",
    dyn SchemaConfigurable,
    configurable
);

listener!(
    /// `MessengerInboxDoctrineSchemaListener`: the inboxes that are a
    /// `DoctrineInbox`.
    MessengerInboxDoctrineSchemaListener,
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\MessengerInboxDoctrineSchemaListener",
    dyn SchemaConfigurable,
    configurable
);

listener!(
    /// `MessengerTransportDoctrineSchemaListener`: the transports that are
    /// a `DoctrineTransport`.
    MessengerTransportDoctrineSchemaListener,
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\MessengerTransportDoctrineSchemaListener",
    dyn SchemaConfigurable,
    configurable
);

listener!(
    /// `RememberMeTokenProviderDoctrineSchemaListener`: the remember-me
    /// handlers that are a `PersistentRememberMeHandler` whose token
    /// provider is a `DoctrineTokenProvider` (the handler gives the
    /// provider's `configureSchema()`).
    RememberMeTokenProviderDoctrineSchemaListener,
    "Symfony\\Bridge\\Doctrine\\SchemaListener\\RememberMeTokenProviderDoctrineSchemaListener",
    dyn SchemaConfigurable,
    configurable
);

/// `final class PdoSessionHandlerSchemaListener`: the session handler
/// when it is a `PdoSessionHandler`.
#[derive(Clone)]
pub struct PdoSessionHandlerSchemaListener {
    session_handler: Option<Arc<dyn SchemaConfigurable>>,
}

impl std::fmt::Debug for PdoSessionHandlerSchemaListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PdoSessionHandlerSchemaListener")
            .finish_non_exhaustive()
    }
}

impl PdoSessionHandlerSchemaListener {
    /// `PdoSessionHandlerSchemaListener::class`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\SchemaListener\\PdoSessionHandlerSchemaListener";

    /// `new PdoSessionHandlerSchemaListener($sessionHandler)`.
    #[must_use]
    pub fn new(session_handler: Arc<dyn SchemaConfigurable>) -> Self {
        let session_handler = session_handler
            .schema_configurator()
            .is_some()
            .then_some(session_handler);
        Self { session_handler }
    }

    /// `postGenerateSchema($event)`.
    ///
    /// # Errors
    ///
    /// What `configureSchema()` or the schema filter throws.
    pub fn post_generate_schema(&self, event: &GenerateSchemaEventArgs) -> Result<(), Thrown> {
        let Some(session_handler) = &self.session_handler else {
            return Ok(());
        };
        post_generate_schema(event, session_handler.schema_configurator())
    }
}
