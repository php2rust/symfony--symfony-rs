//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrinePingConnectionMiddleware:
//! checks the connection of a message the worker consumed, and opens it
//! again when it was lost.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrinePingConnectionMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use php2rust_doctrine_dbal::Exception as DbalException;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable};
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::ConsumedByWorkerStamp;

use super::abstract_doctrine_middleware::AbstractDoctrineMiddleware;
use super::managers::{DbalThrowable, EntityManagers, MessengerConnection, MessengerEntityManager};

/// `DoctrinePingConnectionMiddleware`.
pub struct DoctrinePingConnectionMiddleware {
    manager_registry: Arc<dyn EntityManagers>,
    entity_manager_name: Option<String>,
}

/// An entity manager with the name it was asked by (`None` for the
/// default one).
type NamedManager = (Option<String>, Arc<dyn MessengerEntityManager>);

/// Why a ping failed: the DBAL exception of the query, or what resetting
/// the manager threw.
enum PingError {
    Dbal(DbalException),
    Other(Thrown),
}

impl PingError {
    fn throwable(self) -> Throwable {
        match self {
            Self::Dbal(e) => DbalThrowable::throwable(e),
            Self::Other(e) => Arc::new(e),
        }
    }
}

impl DoctrinePingConnectionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrinePingConnectionMiddleware";

    /// `new DoctrinePingConnectionMiddleware($managerRegistry,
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

    /// `getTargetEntityManagers($entityManager)`.
    fn get_target_entity_managers(
        &self,
        entity_manager: Arc<dyn MessengerEntityManager>,
    ) -> std::result::Result<Vec<NamedManager>, Thrown> {
        if let Some(name) = &self.entity_manager_name {
            return Ok(vec![(Some(name.clone()), entity_manager)]);
        }

        let mut managers = Vec::new();
        for (name, _service_id) in self.manager_registry.get_manager_names() {
            if let Some(manager) = self.manager_registry.get_manager(Some(&name))? {
                managers.push((Some(name), manager));
            }
        }
        Ok(managers)
    }

    /// `pingConnection($entityManager, $entityManagerName)`.
    fn ping_connection(
        &self,
        entity_manager: &dyn MessengerEntityManager,
        entity_manager_name: Option<&str>,
    ) -> std::result::Result<(), PingError> {
        let connection = entity_manager.get_connection();
        if !connection.is_connected() {
            return Ok(());
        }

        if execute_dummy_sql(connection.as_ref()).is_err() {
            connection.close();
            // Attempt to reestablish the lazy connection by sending another query.
            execute_dummy_sql(connection.as_ref()).map_err(PingError::Dbal)?;
        }

        if !entity_manager.is_open() {
            self.manager_registry
                .reset_manager(entity_manager_name.or(self.entity_manager_name.as_deref()))
                .map_err(PingError::Other)?;
        }
        Ok(())
    }
}

/// `executeDummySql($connection)`.
fn execute_dummy_sql(
    connection: &dyn MessengerConnection,
) -> std::result::Result<(), DbalException> {
    connection.execute_dummy_sql()
}

impl AbstractDoctrineMiddleware for DoctrinePingConnectionMiddleware {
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
        if envelope.last(ConsumedByWorkerStamp::CLASS).is_some() {
            // In multi-EM mode (no explicit entityManagerName), ping every manager and let healthy ones
            // proceed even if a secondary connection failed. The first failure is rethrown at the end.
            let mut first_failure = None;
            let targets = self
                .get_target_entity_managers(entity_manager)
                .map_err(|e| Arc::new(e) as Throwable)?;
            for (name, target_entity_manager) in targets {
                match self.ping_connection(target_entity_manager.as_ref(), name.as_deref()) {
                    Ok(()) => {}
                    Err(PingError::Dbal(e)) => {
                        if self.entity_manager_name.is_some() {
                            return Err(PingError::Dbal(e).throwable());
                        }
                        first_failure.get_or_insert(e);
                    }
                    Err(other) => return Err(other.throwable()),
                }
            }

            if let Some(first_failure) = first_failure {
                return Err(PingError::Dbal(first_failure).throwable());
            }
        }

        stack.next().handle(envelope, stack)
    }
}

impl MiddlewareInterface for DoctrinePingConnectionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        self.handle_with_manager(envelope, stack)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
