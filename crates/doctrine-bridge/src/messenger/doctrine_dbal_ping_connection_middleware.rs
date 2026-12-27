//! Port of Symfony\Bridge\Doctrine\Messenger\DoctrineDbalPingConnectionMiddleware:
//! checks whether connections are still open and reconnects them otherwise.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/DoctrineDbalPingConnectionMiddleware.php

use std::sync::Arc;

use php2rust_doctrine_dbal::Exception as DbalException;
use symfony_messenger::Envelope;
use symfony_messenger::exception::Result;
use symfony_messenger::middleware::{MiddlewareInterface, StackInterface};
use symfony_messenger::stamp::ConsumedByWorkerStamp;

use super::abstract_doctrine_dbal_middleware::AbstractDoctrineDbalMiddleware;
use super::managers::{DbalConnections, DbalThrowable, MessengerConnection};

/// `DoctrineDbalPingConnectionMiddleware`: checks the
/// connections before a message the worker consumed is handled.
pub struct DoctrineDbalPingConnectionMiddleware {
    connection_registry: Arc<dyn DbalConnections>,
    connection_names: Vec<String>,
}

impl DoctrineDbalPingConnectionMiddleware {
    /// `CLASS`.
    pub const CLASS: &'static str =
        "Symfony\\Bridge\\Doctrine\\Messenger\\DoctrineDbalPingConnectionMiddleware";

    /// `new DoctrineDbalPingConnectionMiddleware($connectionRegistry,
    /// $connectionNames)`; no name pings them all.
    #[must_use]
    pub fn new(connection_registry: Arc<dyn DbalConnections>, connection_names: &[&str]) -> Self {
        Self {
            connection_registry,
            connection_names: connection_names.iter().map(ToString::to_string).collect(),
        }
    }
}

impl AbstractDoctrineDbalMiddleware for DoctrineDbalPingConnectionMiddleware {
    fn connection_registry(&self) -> &dyn DbalConnections {
        self.connection_registry.as_ref()
    }
}

impl MiddlewareInterface for DoctrineDbalPingConnectionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        if envelope.last(ConsumedByWorkerStamp::CLASS).is_some() {
            // Ping every connection and let healthy ones proceed even if another one failed.
            // The first failure is rethrown at the end.
            let mut first_failure = None;
            for (_, connection) in self.get_connections(&self.connection_names)? {
                if let Err(e) = ping_connection(connection.as_ref()) {
                    first_failure.get_or_insert(e);
                }
            }

            if let Some(first_failure) = first_failure {
                return Err(DbalThrowable::throwable(first_failure));
            }
        }

        stack.next().handle(envelope, stack)
    }

    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }
}

/// `pingConnection($connection)`.
fn ping_connection(connection: &dyn MessengerConnection) -> std::result::Result<(), DbalException> {
    if !connection.is_connected() || connection.execute_dummy_sql().is_ok() {
        return Ok(());
    }
    connection.close();
    // Attempt to reestablish the lazy connection by sending another query.
    connection.execute_dummy_sql()
}
