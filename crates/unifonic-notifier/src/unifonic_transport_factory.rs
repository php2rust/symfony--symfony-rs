//! Port of Symfony\Component\Notifier\Bridge\Unifonic\UnifonicTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/unifonic-notifier UnifonicTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::UnifonicTransport;

const SCHEME: &str = "unifonic";

/// `final class UnifonicTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct UnifonicTransportFactory {
    base: AbstractTransportFactory,
}

impl UnifonicTransportFactory {
    /// `new UnifonicTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `UnifonicTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_unifonic(&self, dsn: &Dsn) -> Result<UnifonicTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let app_sid = AbstractTransportFactory::get_user(dsn)?;
        let from = dsn.get_string_option("from");
        let port = dsn.get_port(None);

        let transport = UnifonicTransport::new(
            &app_sid,
            from.as_deref(),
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

impl TransportFactoryInterface for UnifonicTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_unifonic(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
