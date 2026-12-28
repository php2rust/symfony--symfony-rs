//! The parts of `ManagerRegistry`, `EntityManagerInterface` and the DBAL
//! `Connection` that the messenger middlewares call, and their
//! implementation on the ORM's entity managers.
//!
//! Upstream: none

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpString, Thrown};
use php2rust_doctrine_dbal::{Connection, Exception as DbalException, ParameterTypes};
use php2rust_doctrine_orm::entity_manager_interface::{EntityManagerInterface, entity_manager_of};
use php2rust_doctrine_orm::run_now::run_now;
use php2rust_doctrine_persistence::{ConnectionRegistry, ManagerRegistry};
use symfony_error_handler::Throwable as FlattenThrowable;
use symfony_messenger::exception::{Throwable, ThrowableInterface};

/// `Doctrine\DBAL\Connection`, as the middlewares call it.
pub trait MessengerConnection: Send + Sync {
    /// `isConnected()`.
    fn is_connected(&self) -> bool;

    /// `executeQuery($this->getDatabasePlatform()->getDummySelectSQL())`.
    ///
    /// # Errors
    ///
    /// The DBAL exception of the query.
    fn execute_dummy_sql(&self) -> Result<(), DbalException>;

    /// `close()`.
    fn close(&self);

    /// `beginTransaction()`.
    ///
    /// # Errors
    ///
    /// What the connection throws.
    fn begin_transaction(&self) -> Result<(), Thrown>;

    /// `commit()`.
    ///
    /// # Errors
    ///
    /// What the connection throws.
    fn commit(&self) -> Result<(), Thrown>;

    /// `rollBack()`.
    ///
    /// # Errors
    ///
    /// What the connection throws.
    fn roll_back(&self) -> Result<(), Thrown>;

    /// `isTransactionActive()`.
    fn is_transaction_active(&self) -> bool;

    /// `getTransactionNestingLevel()`.
    fn get_transaction_nesting_level(&self) -> i64;
}

/// `Doctrine\ORM\EntityManagerInterface`, as the middlewares call it.
pub trait MessengerEntityManager: Send + Sync {
    /// `getConnection()`.
    fn get_connection(&self) -> Arc<dyn MessengerConnection>;

    /// `isOpen()`.
    fn is_open(&self) -> bool;

    /// `flush()`.
    ///
    /// # Errors
    ///
    /// What the unit of work throws.
    fn flush(&self) -> Result<(), Thrown>;
}

/// `Doctrine\Persistence\ManagerRegistry`, as the middlewares call it.
pub trait EntityManagers: Send + Sync {
    /// `getManager($name)`: `None` for a manager that is not an
    /// `EntityManagerInterface`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for an unknown manager.
    fn get_manager(
        &self,
        name: Option<&str>,
    ) -> Result<Option<Arc<dyn MessengerEntityManager>>, Thrown>;

    /// `getManagerNames()`: names to service ids.
    fn get_manager_names(&self) -> Vec<(String, String)>;

    /// `resetManager($name)`.
    ///
    /// # Errors
    ///
    /// What the registry throws.
    fn reset_manager(&self, name: Option<&str>) -> Result<(), Thrown>;
}

/// What `ConnectionRegistry::getConnection()` returns.
#[derive(Clone)]
pub enum RegisteredConnection {
    /// A `Doctrine\DBAL\Connection`.
    Dbal(Arc<dyn MessengerConnection>),
    /// Another object, with its class.
    Other(String),
}

impl fmt::Debug for RegisteredConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Dbal(_) => f.debug_tuple("Dbal").finish_non_exhaustive(),
            Self::Other(class) => f.debug_tuple("Other").field(class).finish(),
        }
    }
}

/// `Doctrine\Persistence\ConnectionRegistry`, as the DBAL middlewares call
/// it.
pub trait DbalConnections: Send + Sync {
    /// `getDefaultConnectionName()`.
    fn get_default_connection_name(&self) -> String;

    /// `getConnection($name)`.
    ///
    /// # Errors
    ///
    /// Upstream's `InvalidArgumentException` for an unknown connection.
    fn get_connection(&self, name: Option<&str>) -> Result<RegisteredConnection, Thrown>;

    /// `getConnectionNames()`: names to service ids.
    fn get_connection_names(&self) -> Vec<(String, String)>;
}

/// The connections of a persistence `ConnectionRegistry`.
///
/// The class of a connection that is not a DBAL one is known when the
/// registry gives it as a PHP object; else its messages say `object`.
pub struct RegistryConnections(pub Arc<dyn ConnectionRegistry>);

impl fmt::Debug for RegistryConnections {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("RegistryConnections").finish_non_exhaustive()
    }
}

impl DbalConnections for RegistryConnections {
    fn get_default_connection_name(&self) -> String {
        self.0.get_default_connection_name()
    }

    fn get_connection(&self, name: Option<&str>) -> Result<RegisteredConnection, Thrown> {
        let connection = self.0.get_connection(name)?;
        Ok(match connection.downcast::<Connection>() {
            Ok(connection) => RegisteredConnection::Dbal(connection),
            Err(other) => RegisteredConnection::Other(
                other
                    .downcast_ref::<Object>()
                    .map_or_else(|| "object".to_owned(), |object| object.class().to_owned()),
            ),
        })
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        self.0.get_connection_names()
    }
}

/// A DBAL exception thrown through messenger: `instanceof` sees its DBAL
/// classes and interfaces.
#[derive(Debug, Clone)]
pub struct DbalThrowable(pub DbalException);

impl DbalThrowable {
    /// The exception as a messenger [`Throwable`].
    #[must_use]
    pub fn throwable(e: DbalException) -> Throwable {
        Arc::new(Self(e))
    }
}

impl FlattenThrowable for DbalThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        self.0.message().clone()
    }

    fn previous(&self) -> Option<Box<dyn FlattenThrowable + '_>> {
        self.0
            .previous()
            .map(|previous| Box::new(Self(previous.clone())) as Box<dyn FlattenThrowable>)
    }
}

impl ThrowableInterface for DbalThrowable {
    fn class(&self) -> String {
        self.0.class().to_owned()
    }

    fn message(&self) -> PhpString {
        self.0.message().clone()
    }

    fn previous(&self) -> Option<Throwable> {
        self.0.previous().cloned().map(Self::throwable)
    }

    fn is_a(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        self.0.is_instance_of(class) || thrown(&self.0).is_a(class)
    }

    fn as_flatten_throwable(&self) -> &dyn FlattenThrowable {
        self
    }
}

/// A DBAL error as the exception it is.
fn thrown(e: &DbalException) -> Thrown {
    Thrown::new(e.class(), e.message().clone(), 0)
}

/// Runs a DBAL call now (the ported drivers never suspend).
fn run<T>(future: impl Future<Output = Result<T, DbalException>>) -> Result<T, DbalException> {
    run_now(async { Ok(future.await) })
        .unwrap_or_else(|e| Err(DbalException::invalid_argument(e.message)))
}

impl MessengerConnection for Connection {
    fn is_connected(&self) -> bool {
        Self::is_connected(self)
    }

    fn execute_dummy_sql(&self) -> Result<(), DbalException> {
        run(async {
            let sql = self
                .get_database_platform()
                .await?
                .get_dummy_select_sql("1");
            self.execute_query(&sql, &PhpArray::new(), &ParameterTypes::new())
                .await?;
            Ok(())
        })
    }

    fn close(&self) {
        Self::close(self);
    }

    fn begin_transaction(&self) -> Result<(), Thrown> {
        run(Self::begin_transaction(self)).map_err(|e| thrown(&e))
    }

    fn commit(&self) -> Result<(), Thrown> {
        run(Self::commit(self)).map_err(|e| thrown(&e))
    }

    fn roll_back(&self) -> Result<(), Thrown> {
        run(Self::roll_back(self)).map_err(|e| thrown(&e))
    }

    fn is_transaction_active(&self) -> bool {
        Self::is_transaction_active(self)
    }

    fn get_transaction_nesting_level(&self) -> i64 {
        Self::get_transaction_nesting_level(self)
    }
}

/// An ORM entity manager as the middlewares call it.
struct OrmEntityManager(Arc<dyn EntityManagerInterface>);

impl MessengerEntityManager for OrmEntityManager {
    fn get_connection(&self) -> Arc<dyn MessengerConnection> {
        Arc::clone(self.0.get_connection()) as Arc<dyn MessengerConnection>
    }

    fn is_open(&self) -> bool {
        self.0.is_open()
    }

    fn flush(&self) -> Result<(), Thrown> {
        run_now(self.0.flush())
    }
}

/// The ORM entity managers of a persistence `ManagerRegistry`.
pub struct OrmEntityManagers(pub Arc<dyn ManagerRegistry>);

impl fmt::Debug for OrmEntityManagers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("OrmEntityManagers").finish_non_exhaustive()
    }
}

impl EntityManagers for OrmEntityManagers {
    fn get_manager(
        &self,
        name: Option<&str>,
    ) -> Result<Option<Arc<dyn MessengerEntityManager>>, Thrown> {
        let manager = self.0.get_manager(name)?;
        Ok(entity_manager_of(manager)
            .map(|em| Arc::new(OrmEntityManager(em)) as Arc<dyn MessengerEntityManager>))
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        self.0.get_manager_names()
    }

    fn reset_manager(&self, name: Option<&str>) -> Result<(), Thrown> {
        self.0.reset_manager(name).map(drop)
    }
}
