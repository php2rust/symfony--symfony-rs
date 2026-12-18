//! Port of Symfony\Component\Notifier\Bridge\LinkedIn\LinkedInTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/linked-in-notifier LinkedInTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::LinkedInTransport;

const SCHEME: &str = "linkedin";

/// `final class LinkedInTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct LinkedInTransportFactory {
    base: AbstractTransportFactory,
}

impl LinkedInTransportFactory {
    /// `new LinkedInTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `LinkedInTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_linked_in(&self, dsn: &Dsn) -> Result<LinkedInTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let auth_token = AbstractTransportFactory::get_user(dsn)?;
        let account_id = AbstractTransportFactory::get_password(dsn)?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = LinkedInTransport::new(
            &auth_token,
            &account_id,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport.set_host(host).set_port(port);
        Ok(transport)
    }
}

impl TransportFactoryInterface for LinkedInTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_linked_in(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
