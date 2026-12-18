//! Port of Symfony\Component\Mailer\Transport\AbstractTransportFactory.php:
//! what the factories share. A factory holds an
//! [`AbstractTransportFactory`]; its `supports()` calls
//! [`AbstractTransportFactory::supports`] with its schemes.
//!
//! No bridge is ported, so the HTTP client argument is not kept.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/AbstractTransportFactory.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::exception::{Class, Error, Result};
use crate::transport::dsn::Dsn;

/// `abstract class AbstractTransportFactory`: its state.
#[derive(Clone, Default)]
pub struct AbstractTransportFactory {
    /// `$this->dispatcher`.
    pub dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    /// `$this->client`.
    #[cfg(feature = "http-client")]
    pub client: Option<Arc<dyn symfony_http_client::HttpClientInterface>>,
    /// `$this->logger`.
    pub logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for AbstractTransportFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug = f.debug_struct("AbstractTransportFactory");
        debug.field("dispatcher", &self.dispatcher.is_some());
        #[cfg(feature = "http-client")]
        debug.field("client", &self.client.is_some());
        debug.field("logger", &self.logger.is_some()).finish()
    }
}

impl AbstractTransportFactory {
    /// `__construct($dispatcher, $client, $logger)`.
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            dispatcher,
            #[cfg(feature = "http-client")]
            client: None,
            logger,
        }
    }

    /// `__construct($dispatcher, $client, $logger)` with a client.
    #[cfg(feature = "http-client")]
    #[must_use]
    pub fn with_client(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<Arc<dyn symfony_http_client::HttpClientInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            dispatcher,
            client,
            logger,
        }
    }

    /// `supports($dsn)`: the scheme is one of `schemes`
    /// (`getSupportedSchemes()`).
    pub fn supports(dsn: &Dsn, schemes: &[&str]) -> bool {
        schemes.contains(&dsn.get_scheme())
    }

    /// `getUser($dsn)`.
    ///
    /// # Errors
    ///
    /// The `IncompleteDsnException` when the DSN has no user.
    pub fn get_user(dsn: &Dsn) -> Result<&str> {
        dsn.get_user()
            .ok_or_else(|| Error::new(Class::IncompleteDsn, "User is not set."))
    }

    /// `getPassword($dsn)`.
    ///
    /// # Errors
    ///
    /// The `IncompleteDsnException` when the DSN has no password.
    pub fn get_password(dsn: &Dsn) -> Result<&str> {
        dsn.get_password()
            .ok_or_else(|| Error::new(Class::IncompleteDsn, "Password is not set."))
    }
}
