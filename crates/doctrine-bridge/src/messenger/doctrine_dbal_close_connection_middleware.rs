//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineDbalCloseConnectionMiddleware:
//! closes connections and therefore saves number of connections.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineDbalCloseConnectionMiddleware.php

use std::sync::Arc;

use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::ConsumedByWorkerStamp;

use super::abstract_doctrine_dbal_middleware::AbstractDoctrineDbalMiddleware;
use super::managers::DbalConnections;

/// `DoctrineDbalCloseConnectionMiddleware`: closes the
/// connections after a message the worker consumed.
pub struct DoctrineDbalCloseConnectionMiddleware {
    connection_registry: Arc<dyn DbalConnections>,
    connection_names: Vec<String>,
}

impl DoctrineDbalCloseConnectionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineDbalCloseConnectionMiddleware";

    /// `new DoctrineDbalCloseConnectionMiddleware($connectionRegistry,
    /// $connectionNames)`; no name closes them all.
    #[must_use]
    pub fn new(connection_registry: Arc<dyn DbalConnections>, connection_names: &[&str]) -> Self {
        Self {
            connection_registry,
            connection_names: connection_names.iter().map(ToString::to_string).collect(),
        }
    }
}

impl AbstractDoctrineDbalMiddleware for DoctrineDbalCloseConnectionMiddleware {
    fn connection_registry(&self) -> &dyn DbalConnections {
        self.connection_registry.as_ref()
    }
}

impl MiddlewareInterface for DoctrineDbalCloseConnectionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let connections = self.get_connections(&self.connection_names)?;
        let consumed = envelope.last(ConsumedByWorkerStamp::CLASS).is_some();
        let result = stack.next().handle(envelope, stack);
        if consumed {
            for (_, connection) in connections {
                connection.close();
            }
        }
        result
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}
