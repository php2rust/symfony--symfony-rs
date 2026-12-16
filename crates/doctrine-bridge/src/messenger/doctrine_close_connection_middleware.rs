//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineCloseConnectionMiddleware:
//! closes the connection after a message the worker consumed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineCloseConnectionMiddleware.php

use std::sync::Arc;

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::ConsumedByWorkerStamp;

use super::abstract_doctrine_middleware::AbstractDoctrineMiddleware;
use super::managers::{EntityManagers, MessengerEntityManager};

/// `DoctrineCloseConnectionMiddleware`.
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
