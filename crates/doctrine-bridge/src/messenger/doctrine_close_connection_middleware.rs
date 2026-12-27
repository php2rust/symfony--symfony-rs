//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineCloseConnectionMiddleware:
//! closes the connection after a message the worker consumed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineCloseConnectionMiddleware.php

use std::sync::Arc;

use symfony_deprecation_contracts::trigger_deprecation;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::ConsumedByWorkerStamp;

use super::abstract_doctrine_middleware::AbstractDoctrineMiddleware;
use super::doctrine_dbal_close_connection_middleware::DoctrineDbalCloseConnectionMiddleware;
use super::managers::{EntityManagers, MessengerEntityManager};

/// `DoctrineCloseConnectionMiddleware`, deprecated since Symfony 8.2 in favor of
/// [`DoctrineDbalCloseConnectionMiddleware`]: its constructor reports it.
pub struct DoctrineCloseConnectionMiddleware {
    manager_registry: Arc<dyn EntityManagers>,
    entity_manager_name: Option<String>,
}

impl DoctrineCloseConnectionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineCloseConnectionMiddleware";

    /// `new DoctrineCloseConnectionMiddleware($managerRegistry,
    /// $entityManagerName)`.
    #[must_use]
    pub fn new(
        manager_registry: Arc<dyn EntityManagers>,
        entity_manager_name: Option<&str>,
    ) -> Self {
        trigger_deprecation(
            b"symfony/doctrine-bridge",
            b"8.2",
            format!(
                "The \"{}\" class is deprecated, use \"{}\" instead.",
                Self::CLASS,
                DoctrineDbalCloseConnectionMiddleware::CLASS
            )
            .as_bytes(),
        );

        Self {
            manager_registry,
            entity_manager_name: entity_manager_name.map(str::to_owned),
        }
    }
}

impl AbstractDoctrineMiddleware for DoctrineCloseConnectionMiddleware {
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
        let connection = entity_manager.get_connection();
        let consumed = envelope.last(ConsumedByWorkerStamp::CLASS).is_some();
        let result = stack.next().handle(envelope, stack);
        if consumed {
            connection.close();
        }
        result
    }
}

impl MiddlewareInterface for DoctrineCloseConnectionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        self.handle_with_manager(envelope, stack)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
