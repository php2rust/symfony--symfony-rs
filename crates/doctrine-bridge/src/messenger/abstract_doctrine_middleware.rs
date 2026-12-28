//! Port of Symfony\Bridge\Doctrine\Messenger\AbstractDoctrineMiddleware:
//! the entity manager of a middleware, or an unrecoverable error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/AbstractDoctrineMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface,
};
use symfony_messenger::middleware::StackInterface;

use super::managers::{EntityManagers, MessengerEntityManager};

/// `abstract class AbstractDoctrineMiddleware implements
/// MiddlewareInterface`: the registry and manager name, and the
/// `handleForManager()` of each middleware.
pub trait AbstractDoctrineMiddleware {
    /// `$this->managerRegistry`.
    fn manager_registry(&self) -> &dyn EntityManagers;

    /// `$this->entityManagerName`.
    fn entity_manager_name(&self) -> Option<&str>;

    /// `handleForManager($entityManager, $envelope, $stack)`.
    ///
    /// # Errors
    ///
    /// What the middleware or the next ones throw.
    fn handle_for_manager(
        &self,
        entity_manager: Arc<dyn MessengerEntityManager>,
        envelope: Envelope,
        stack: &dyn StackInterface,
    ) -> Result<Envelope>;

    /// `handle($envelope, $stack)`.
    ///
    /// # Errors
    ///
    /// `UnrecoverableMessageHandlingException` when the registry has no
    /// such manager, else what the middleware throws.
    fn handle_with_manager(
        &self,
        envelope: Envelope,
        stack: &dyn StackInterface,
    ) -> Result<Envelope> {
        let name = self.entity_manager_name();
        let entity_manager = match self.manager_registry().get_manager(name) {
            Ok(Some(entity_manager)) => entity_manager,
            Ok(None) => return Err(not_an_entity_manager()),
            Err(e) if e.is_a("InvalidArgumentException") => {
                let message = e.message.clone();
                let previous: Throwable = Arc::new(e);
                return Err(Arc::new(
                    MessengerException::new(ExceptionClass::UnrecoverableMessageHandling, message)
                        .with_previous(previous),
                ));
            }
            Err(e) => return Err(Arc::new(e)),
        };

        self.handle_for_manager(entity_manager, envelope, stack)
    }
}

/// The `TypeError` of `handleForManager()` for a manager that is not an
/// `EntityManagerInterface`.
fn not_an_entity_manager() -> Throwable {
    Arc::new(Thrown::new(
        "TypeError",
        "handleForManager(): Argument #1 ($entityManager) must be of type Doctrine\\ORM\\EntityManagerInterface",
        0,
    ))
}
