//! Port of Symfony\Component\Notifier\Bridge\Pushover\PushoverTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/pushover-notifier PushoverTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::PushoverTransport;

const SCHEME: &str = "pushover";

/// `final class PushoverTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct PushoverTransportFactory {
    base: AbstractTransportFactory,
}

impl PushoverTransportFactory {
    /// `new PushoverTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `PushoverTransport`. The user key and app
    /// token are the DSN's user and password (empty when not given).
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`.
    pub fn create_pushover(&self, dsn: &Dsn) -> Result<PushoverTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let user_key = dsn.get_user().unwrap_or_default();
        let app_token = dsn.get_password().unwrap_or_default();
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = PushoverTransport::new(
            user_key,
            app_token,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for PushoverTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_pushover(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
