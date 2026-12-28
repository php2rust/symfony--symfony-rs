//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineDbalOpenTransactionLoggerMiddleware:
//! logs an error when a handler leaves a transaction open.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineDbalOpenTransactionLoggerMiddleware.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use psr_log::{LoggerInterface, context};
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};

use super::abstract_doctrine_dbal_middleware::AbstractDoctrineDbalMiddleware;
use super::managers::DbalConnections;

/// `DoctrineDbalOpenTransactionLoggerMiddleware`: logs the
/// connections whose transaction has been left open.
pub struct DoctrineDbalOpenTransactionLoggerMiddleware {
    connection_registry: Arc<dyn DbalConnections>,
    logger: Option<Arc<dyn LoggerInterface>>,
    connection_names: Vec<String>,
    is_handling: AtomicBool,
}

impl DoctrineDbalOpenTransactionLoggerMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineDbalOpenTransactionLoggerMiddleware";

    /// `new DoctrineDbalOpenTransactionLoggerMiddleware($connectionRegistry,
    /// $logger, $connectionNames)`; no name checks them all.
    #[must_use]
    pub fn new(
        connection_registry: Arc<dyn DbalConnections>,
        logger: Option<Arc<dyn LoggerInterface>>,
        connection_names: &[&str],
    ) -> Self {
        Self {
            connection_registry,
            logger,
            connection_names: connection_names.iter().map(ToString::to_string).collect(),
            is_handling: AtomicBool::new(false),
        }
    }
}

impl AbstractDoctrineDbalMiddleware for DoctrineDbalOpenTransactionLoggerMiddleware {
    fn connection_registry(&self) -> &dyn DbalConnections {
        self.connection_registry.as_ref()
    }
}

impl MiddlewareInterface for DoctrineDbalOpenTransactionLoggerMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if self.is_handling.load(Ordering::SeqCst) {
            return stack.next().handle(envelope, stack);
        }

        let connections: Vec<_> = self
            .get_connections(&self.connection_names)?
            .into_iter()
            .map(|(name, connection)| {
                let level = connection.get_transaction_nesting_level();
                (name, connection, level)
            })
            .collect();

        self.is_handling.store(true, Ordering::SeqCst);

        let message = envelope.get_message().clone();
        let result = stack.next().handle(envelope, stack);
        let unclosed: Vec<Value> = connections
            .iter()
            .filter(|(_, connection, level)| connection.get_transaction_nesting_level() > *level)
            .map(|(name, ..)| Value::from(name.as_str()))
            .collect();
        if !unclosed.is_empty()
            && let Some(logger) = &self.logger
        {
            logger.error(
                "A handler opened a transaction but did not close it.",
                context([
                    ("connections", Value::Array(PhpArray::list(unclosed))),
                    ("message", Value::Object(message)),
                ]),
            );
        }
        self.is_handling.store(false, Ordering::SeqCst);
        result
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
