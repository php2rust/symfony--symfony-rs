//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineDbalTransactionMiddleware:
//! wraps all handlers in a single DBAL transaction.
//!
//! Unlike `DoctrineTransactionMiddleware`, this middleware does not flush
//! any entity manager before committing: flushing is up to the handlers.
//!
//! When the rollback throws, its exception gets the one in flight as its
//! previous one, as PHP does for an exception thrown in a `finally` block.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineDbalTransactionMiddleware.php

use std::sync::Arc;

use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};

use super::abstract_doctrine_dbal_middleware::AbstractDoctrineDbalMiddleware;
use super::doctrine_transaction_middleware::roll_back;
use super::managers::DbalConnections;

/// `DoctrineDbalTransactionMiddleware`: handles a message in a
/// transaction, committed on success.
pub struct DoctrineDbalTransactionMiddleware {
    connection_registry: Arc<dyn DbalConnections>,
    connection_name: Option<String>,
}

impl DoctrineDbalTransactionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineDbalTransactionMiddleware";

    /// `new DoctrineDbalTransactionMiddleware($connectionRegistry,
    /// $connectionName)`.
    #[must_use]
    pub fn new(
        connection_registry: Arc<dyn DbalConnections>,
        connection_name: Option<&str>,
    ) -> Self {
        Self {
            connection_registry,
            connection_name: connection_name.map(str::to_owned),
        }
    }
}

impl AbstractDoctrineDbalMiddleware for DoctrineDbalTransactionMiddleware {
    fn connection_registry(&self) -> &dyn DbalConnections {
        self.connection_registry.as_ref()
    }
}

impl MiddlewareInterface for DoctrineDbalTransactionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let connection = self.get_connection(self.connection_name.as_deref())?;

        connection
            .begin_transaction()
            .map_err(|e| Arc::new(e) as Throwable)?;

        let result = stack.next().handle(envelope, stack).and_then(|envelope| {
            connection.commit().map_err(|e| Arc::new(e) as Throwable)?;
            Ok(envelope)
        });

        result.map_err(|exception| roll_back(connection.as_ref(), exception))
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
