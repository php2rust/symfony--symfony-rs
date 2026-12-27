//! Port of Symfony\Component\Notifier\Bridge\Bluesky\BlueskyTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bluesky-notifier BlueskyTransportFactory.php

use std::sync::Arc;

use psr_log::{LoggerInterface, NullLogger};
use symfony_clock::SharedClock;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::BlueskyTransport;

const SCHEME: &str = "bluesky";

/// `final class BlueskyTransportFactory extends AbstractTransportFactory`.
#[derive(Clone, Default)]
pub struct BlueskyTransportFactory {
    base: AbstractTransportFactory,
    logger: Option<Arc<dyn LoggerInterface>>,
    clock: Option<SharedClock>,
}

impl std::fmt::Debug for BlueskyTransportFactory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlueskyTransportFactory")
            .field("base", &self.base)
            .field("logger", &self.logger.is_some())
            .field("clock", &self.clock.is_some())
            .finish()
    }
}

impl BlueskyTransportFactory {
    /// `new BlueskyTransportFactory($dispatcher, $client, $logger, $clock)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
        logger: Option<Arc<dyn LoggerInterface>>,
        clock: Option<SharedClock>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
            logger,
            clock,
        }
    }

    /// `create($dsn)` as a `BlueskyTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_bluesky(&self, dsn: &Dsn) -> Result<BlueskyTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let user = AbstractTransportFactory::get_user(dsn)?;
        let secret = AbstractTransportFactory::get_password(dsn)?;

        let transport = BlueskyTransport::new(
            &user,
            &secret,
            self.logger.clone().unwrap_or_else(|| Arc::new(NullLogger)),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
            self.clock.clone(),
        )?;
        transport
            .set_host(Some(dsn.get_host()))
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for BlueskyTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_bluesky(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
