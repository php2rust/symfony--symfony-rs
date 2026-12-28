//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineOpenTransactionLoggerMiddleware:
//! logs an error when a handler leaves a transaction open.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineOpenTransactionLoggerMiddleware.php

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::Value;
use psr_log::{LoggerInterface, context};
use symfony_deprecation_contracts::trigger_deprecation;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};

use super::abstract_doctrine_middleware::AbstractDoctrineMiddleware;
use super::doctrine_dbal_open_transaction_logger_middleware::DoctrineDbalOpenTransactionLoggerMiddleware;
use super::managers::{EntityManagers, MessengerEntityManager};

/// `DoctrineOpenTransactionLoggerMiddleware`, deprecated since Symfony 8.2 in favor of
/// [`DoctrineDbalOpenTransactionLoggerMiddleware`]: its constructor reports it.
pub struct DoctrineOpenTransactionLoggerMiddleware {
    manager_registry: Arc<dyn EntityManagers>,
    entity_manager_name: Option<String>,
    logger: Option<Arc<dyn LoggerInterface>>,
    is_handling: AtomicBool,
}

impl DoctrineOpenTransactionLoggerMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineOpenTransactionLoggerMiddleware";

    /// `new DoctrineOpenTransactionLoggerMiddleware($managerRegistry,
    /// $entityManagerName, $logger)`.
    #[must_use]
    pub fn new(
        manager_registry: Arc<dyn EntityManagers>,
        entity_manager_name: Option<&str>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        trigger_deprecation(
            b"symfony/doctrine-bridge",
            b"8.2",
            format!(
                "The \"{}\" class is deprecated, use \"{}\" instead.",
                Self::CLASS,
                DoctrineDbalOpenTransactionLoggerMiddleware::CLASS
            )
            .as_bytes(),
        );

        Self {
            manager_registry,
            entity_manager_name: entity_manager_name.map(str::to_owned),
            logger,
            is_handling: AtomicBool::new(false),
        }
    }
}

impl AbstractDoctrineMiddleware for DoctrineOpenTransactionLoggerMiddleware {
    fn manager_registry(&self) -> &dyn EntityManagers {
        self.manager_registry.as_ref()
    }

    fn entity_manager_name(&self) -> Option<&str> {
        self.entity_manager_name.as_deref()
    }

    fn handle_for_manager(
        &self,
        entity_manager: Arc<dyn MessengerEntityManager>,
        envelope: Envelope,
        stack: &dyn StackInterface,
    ) -> Result<Envelope> {
        if self.is_handling.load(Ordering::SeqCst) {
            return stack.next().handle(envelope, stack);
        }

        self.is_handling.store(true, Ordering::SeqCst);
        let initial_transaction_level = entity_manager
            .get_connection()
            .get_transaction_nesting_level();

        let message = envelope.get_message().clone();
        let result = stack.next().handle(envelope, stack);
        if entity_manager
            .get_connection()
            .get_transaction_nesting_level()
            > initial_transaction_level
            && let Some(logger) = &self.logger
        {
            logger.error(
                "A handler opened a transaction but did not close it.",
                context([("message", Value::Object(message))]),
            );
        }
        self.is_handling.store(false, Ordering::SeqCst);
        result
    }
}

impl MiddlewareInterface for DoctrineOpenTransactionLoggerMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        self.handle_with_manager(envelope, stack)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
