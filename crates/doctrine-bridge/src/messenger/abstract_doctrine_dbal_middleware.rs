//! Port of Symfony\Bridge\Doctrine\Messenger\AbstractDoctrineDbalMiddleware:
//! the DBAL connections of a middleware, or an unrecoverable error.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/doctrine-bridge Messenger/AbstractDoctrineDbalMiddleware.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Thrown;
use symfony_messenger::exception::{
    ExceptionClass, MessengerException, Result, Throwable, ThrowableInterface,
};

use super::managers::{DbalConnections, MessengerConnection, RegisteredConnection};

/// `abstract class AbstractDoctrineDbalMiddleware implements
/// MiddlewareInterface`: the connections of the registry.
pub trait AbstractDoctrineDbalMiddleware {
    /// `$this->connectionRegistry`.
    fn connection_registry(&self) -> &dyn DbalConnections;

    /// `getConnection($name)`.
    ///
    /// # Errors
    ///
    /// `UnrecoverableMessageHandlingException` when the registry has no
    /// such connection or it is not a DBAL one.
    fn get_connection(&self, name: Option<&str>) -> Result<Arc<dyn MessengerConnection>> {
        let registry = self.connection_registry();
        match registry.get_connection(name).map_err(unrecoverable)? {
            RegisteredConnection::Dbal(connection) => Ok(connection),
            RegisteredConnection::Other(class) => Err(not_a_dbal_connection(
                &name.map_or_else(|| registry.get_default_connection_name(), str::to_owned),
                &class,
            )),
        }
    }

    /// `getConnections($names)`: the connections with their names; no name
    /// gives every DBAL connection.
    ///
    /// # Errors
    ///
    /// `UnrecoverableMessageHandlingException` when the registry has no
    /// such connection or a named one is not a DBAL one.
    fn get_connections(
        &self,
        names: &[String],
    ) -> Result<Vec<(String, Arc<dyn MessengerConnection>)>> {
        let registry = self.connection_registry();
        let wanted = if names.is_empty() {
            registry
                .get_connection_names()
                .into_iter()
                .map(|(name, _service_id)| name)
                .collect()
        } else {
            names.to_vec()
        };

        let mut connections: Vec<(String, Arc<dyn MessengerConnection>)> = Vec::new();
        for name in wanted {
            match registry
                .get_connection(Some(&name))
                .map_err(unrecoverable)?
            {
                RegisteredConnection::Dbal(connection) => {
                    // `$connections[$name] = $connection`
                    match connections.iter_mut().find(|(known, _)| *known == name) {
                        Some((_, known)) => *known = connection,
                        None => connections.push((name, connection)),
                    }
                }
                RegisteredConnection::Other(class) if !names.is_empty() => {
                    return Err(not_a_dbal_connection(&name, &class));
                }
                RegisteredConnection::Other(_) => {}
            }
        }
        Ok(connections)
    }
}

fn not_a_dbal_connection(name: &str, class: &str) -> Throwable {
    MessengerException::new(
        ExceptionClass::UnrecoverableMessageHandling,
        format!("Expected \"{name}\" to be a DBAL connection, but got a \"{class}\"."),
    )
    .into_throwable()
}

/// `catch (\InvalidArgumentException $e)`: the unrecoverable exception with
/// `$e` as its previous one.
fn unrecoverable(e: Thrown) -> Throwable {
    if !e.is_a("InvalidArgumentException") {
        return Arc::new(e);
    }
    let message = e.message.clone();
    MessengerException::new(ExceptionClass::UnrecoverableMessageHandling, message)
        .with_previous(Arc::new(e))
        .into_throwable()
}
