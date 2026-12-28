//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineTransactionMiddleware:
//! handles a message in a transaction, flushed and committed on success.
//!
//! When the rollback throws, its exception gets the one in flight as its
//! previous one, as PHP does for an exception thrown in a `finally` block.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineTransactionMiddleware.php

use std::sync::Arc;

use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    HandlerFailedException, Result, Throwable, WrappedExceptions, downcast, to_thrown,
};
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::HandledStamp;

use super::abstract_doctrine_middleware::AbstractDoctrineMiddleware;
use super::managers::{EntityManagers, MessengerConnection, MessengerEntityManager};

/// `DoctrineTransactionMiddleware`.
pub struct DoctrineTransactionMiddleware {
    manager_registry: Arc<dyn EntityManagers>,
    entity_manager_name: Option<String>,
}

impl DoctrineTransactionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineTransactionMiddleware";

    /// `new DoctrineTransactionMiddleware($managerRegistry,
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

fn throwable(thrown: php2rs_compatibility_tools::value::Thrown) -> Throwable {
    Arc::new(thrown)
}

impl AbstractDoctrineMiddleware for DoctrineTransactionMiddleware {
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
        entity_manager
            .get_connection()
            .begin_transaction()
            .map_err(throwable)?;

        let result = (|| {
            let envelope = stack.next().handle(envelope, stack)?;
            entity_manager.flush().map_err(throwable)?;
            entity_manager
                .get_connection()
                .commit()
                .map_err(throwable)?;
            Ok(envelope)
        })();

        result.map_err(|exception| roll_back(entity_manager.get_connection().as_ref(), exception))
    }
}

/// The `catch` and `finally` blocks of a transaction that failed with
/// `exception`: what is thrown once an active transaction is rolled back.
pub(super) fn roll_back(connection: &dyn MessengerConnection, exception: Throwable) -> Throwable {
    let exception = match downcast::<HandlerFailedException>(&exception) {
        // Remove all HandledStamp from the envelope so the retry will execute all handlers again.
        // When a handler fails, the queries of allegedly successful previous handlers just got rolled back.
        Some(failed) => HandlerFailedException::new(
            failed.get_envelope().without_all(HandledStamp::CLASS),
            failed.exceptions().to_vec(),
        )
        .into_throwable(),
        None => exception,
    };

    if connection.is_transaction_active()
        && let Err(rollback) = connection.roll_back()
    {
        return throwable(rollback.append_previous(to_thrown(&exception)));
    }
    exception
}

impl MiddlewareInterface for DoctrineTransactionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        self.handle_with_manager(envelope, stack)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
