//! The `configureSchema()` of the ported classes that the listeners take:
//! symfony-cache's `DoctrineDbalAdapter` (feature `cache`),
//! symfony-lock's `DoctrineDbalStore` (feature `lock`),
//! symfony-doctrine-messenger's `DoctrineTransport` and `DoctrineInbox`
//! (feature `doctrine-messenger`),
//! symfony-http-foundation's `PdoSessionHandler` (feature `session`), and
//! the bridge's
//! `DoctrineTokenProvider` with security-http's
//! `PersistentRememberMeHandler` (feature `security`).
//!
//! Upstream: none

use std::cell::RefCell;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_dbal::Connection;
use php2rust_doctrine_dbal::schema::Schema;

use super::{IsSameDatabaseChecker, SchemaConfigurable, SchemaConfigurator};

/// Runs `configure` with an `$isSameDatabase` closure over `checker`; an
/// exception the checker throws is thrown after `configure` returns, as
/// PHP's would leave `configureSchema()`.
fn with_checker<E, R>(
    checker: &IsSameDatabaseChecker,
    configure: impl FnOnce(&dyn Fn(&dyn Fn(&str) -> Result<i64, E>) -> bool) -> R,
) -> Result<R, Thrown> {
    let failure = RefCell::new(None);
    let result = configure(&|exec| {
        checker.check(exec).unwrap_or_else(|thrown| {
            failure.borrow_mut().get_or_insert(thrown);
            false
        })
    });
    match failure.into_inner() {
        Some(thrown) => Err(thrown),
        None => Ok(result),
    }
}

#[cfg(feature = "cache")]
impl SchemaConfigurator for symfony_cache::doctrine_dbal_adapter::DoctrineDbalAdapter {
    fn configure_schema(
        &self,
        schema: Schema,
        connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        with_checker(is_same_database, |check| {
            Self::configure_schema(self, schema, connection, |exec| check(exec))
        })?
        .map_err(|e| {
            e.downcast_ref::<Thrown>()
                .cloned()
                .unwrap_or_else(|| Thrown::new("RuntimeException", e.to_string(), 0))
        })
    }
}

#[cfg(feature = "cache")]
impl SchemaConfigurable for symfony_cache::doctrine_dbal_adapter::DoctrineDbalAdapter {
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        Some(self)
    }
}

#[cfg(feature = "lock")]
impl SchemaConfigurator for symfony_lock::store::DoctrineDbalStore {
    fn configure_schema(
        &self,
        schema: Schema,
        _connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        with_checker(is_same_database, |check| {
            Self::configure_schema(self, schema, |exec| check(exec))
        })?
        .map_err(|e| e.to_thrown())
    }
}

#[cfg(feature = "lock")]
impl SchemaConfigurable for symfony_lock::store::DoctrineDbalStore {
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        Some(self)
    }
}

#[cfg(feature = "doctrine-messenger")]
macro_rules! messenger_configurator {
    ($class:ty) => {
        impl SchemaConfigurator for $class {
            fn configure_schema(
                &self,
                schema: Schema,
                connection: &Arc<Connection>,
                is_same_database: &IsSameDatabaseChecker,
            ) -> Result<Schema, Thrown> {
                with_checker(is_same_database, |check| {
                    Self::configure_schema(self, schema, connection.as_ref(), &mut |exec| {
                        check(exec)
                    })
                })?
                .map_err(|e| symfony_messenger::exception::to_thrown(&e))
            }
        }

        impl SchemaConfigurable for $class {
            fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
                Some(self)
            }
        }
    };
}

#[cfg(feature = "doctrine-messenger")]
messenger_configurator!(symfony_doctrine_messenger::transport::DoctrineTransport);

#[cfg(feature = "doctrine-messenger")]
messenger_configurator!(symfony_doctrine_messenger::inbox::DoctrineInbox);

#[cfg(feature = "security")]
impl SchemaConfigurator for crate::security::remember_me::DoctrineTokenProvider {
    fn configure_schema(
        &self,
        schema: Schema,
        connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        with_checker(is_same_database, |check| {
            Self::configure_schema(self, schema, connection, |exec| check(exec))
        })?
        .map_err(|e| Thrown::new(e.class(), e.message().clone(), 0))
    }
}

/// `PdoSessionHandler::configureSchema()`: `$isSameDatabase` gets
/// `$this->getConnection()->exec(...)`.
#[cfg(feature = "session")]
impl SchemaConfigurator
    for symfony_http_foundation::session::storage::handler::pdo_session_handler::PdoSessionHandler
{
    fn configure_schema(
        &self,
        schema: Schema,
        _connection: &Arc<Connection>,
        is_same_database: &IsSameDatabaseChecker,
    ) -> Result<Schema, Thrown> {
        with_checker(is_same_database, |check| {
            Self::configure_schema(self, schema, Some(&|exec| check(exec)))
        })?
        .map_err(|e| symfony_http_foundation::session::storage::handler::thrown(&e))
    }
}

#[cfg(feature = "session")]
impl SchemaConfigurable
    for symfony_http_foundation::session::storage::handler::pdo_session_handler::PdoSessionHandler
{
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        Some(self)
    }
}

/// `$handler instanceof PersistentRememberMeHandler &&
/// $handler->getTokenProvider() instanceof DoctrineTokenProvider`.
#[cfg(feature = "security")]
impl SchemaConfigurable
    for symfony_security_http::remember_me::persistent_remember_me_handler::PersistentRememberMeHandler
{
    fn schema_configurator(&self) -> Option<&dyn SchemaConfigurator> {
        self.get_token_provider()
            .as_any()?
            .downcast_ref::<crate::security::remember_me::DoctrineTokenProvider>()
            .map(|provider| provider as &dyn SchemaConfigurator)
    }
}
