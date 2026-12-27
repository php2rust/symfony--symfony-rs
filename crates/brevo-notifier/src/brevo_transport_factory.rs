//! Port of Symfony\Component\Notifier\Bridge\Brevo\BrevoTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-notifier BrevoTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::BrevoTransport;

const SCHEMES: [&str; 1] = ["brevo"];

/// `final class BrevoTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct BrevoTransportFactory {
    base: AbstractTransportFactory,
}

impl BrevoTransportFactory {
    /// `new BrevoTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `BrevoTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_brevo(&self, dsn: &Dsn) -> Result<BrevoTransport> {
        if dsn.get_scheme() != "brevo" {
            return Err(Error::unsupported_scheme(dsn, Some("brevo"), &SCHEMES));
        }

        let api_key = AbstractTransportFactory::get_user(dsn)?;
        let sender = text(&dsn.get_required_option("sender")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = BrevoTransport::new(
            &api_key,
            &sender,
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

impl TransportFactoryInterface for BrevoTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_brevo(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
