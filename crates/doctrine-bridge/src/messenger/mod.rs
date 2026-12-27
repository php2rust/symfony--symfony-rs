//! The `Symfony\Bridge\Doctrine\Messenger` namespace (feature
//! `messenger`): middlewares that keep the Doctrine connections of a
//! messenger worker usable, and a worker subscriber that clears the
//! managers.
//!
//! The middlewares use the entity managers and their connections through
//! the small [`EntityManagers`], [`MessengerEntityManager`] and
//! [`MessengerConnection`] traits, the parts of `ManagerRegistry`,
//! `EntityManagerInterface` and `Connection` they call. [`OrmEntityManagers`]
//! gives them from a persistence `ManagerRegistry` of ORM entity managers.
//! The `DoctrineDbal*` middlewares use the connections of a
//! [`DbalConnections`], which [`RegistryConnections`] gives from a
//! persistence `ConnectionRegistry`.
//!
//! Upstream: none

mod abstract_doctrine_dbal_middleware;
mod abstract_doctrine_middleware;
mod doctrine_clear_entity_manager_worker_subscriber;
mod doctrine_close_connection_middleware;
mod doctrine_dbal_close_connection_middleware;
mod doctrine_dbal_open_transaction_logger_middleware;
mod doctrine_dbal_ping_connection_middleware;
mod doctrine_dbal_transaction_middleware;
mod doctrine_open_transaction_logger_middleware;
mod doctrine_ping_connection_middleware;
mod doctrine_transaction_middleware;
mod managers;

pub use abstract_doctrine_dbal_middleware::AbstractDoctrineDbalMiddleware;
pub use abstract_doctrine_middleware::AbstractDoctrineMiddleware;
pub use doctrine_clear_entity_manager_worker_subscriber::DoctrineClearEntityManagerWorkerSubscriber;
pub use doctrine_close_connection_middleware::DoctrineCloseConnectionMiddleware;
pub use doctrine_dbal_close_connection_middleware::DoctrineDbalCloseConnectionMiddleware;
pub use doctrine_dbal_open_transaction_logger_middleware::DoctrineDbalOpenTransactionLoggerMiddleware;
pub use doctrine_dbal_ping_connection_middleware::DoctrineDbalPingConnectionMiddleware;
pub use doctrine_dbal_transaction_middleware::DoctrineDbalTransactionMiddleware;
pub use doctrine_open_transaction_logger_middleware::DoctrineOpenTransactionLoggerMiddleware;
pub use doctrine_ping_connection_middleware::DoctrinePingConnectionMiddleware;
pub use doctrine_transaction_middleware::DoctrineTransactionMiddleware;
pub use managers::{
    DbalConnections, DbalThrowable, EntityManagers, MessengerConnection, MessengerEntityManager,
    OrmEntityManagers, RegisteredConnection, RegistryConnections,
};
