//! Port of Symfony\Component\Notifier\Bridge\FreeMobile\FreeMobileTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/free-mobile-notifier FreeMobileTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::FreeMobileTransport;

const SCHEMES: [&str; 1] = ["freemobile"];

/// `final class FreeMobileTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct FreeMobileTransportFactory {
    base: AbstractTransportFactory,
}

impl FreeMobileTransportFactory {
    /// `new FreeMobileTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `FreeMobileTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_free_mobile(&self, dsn: &Dsn) -> Result<FreeMobileTransport> {
        if dsn.get_scheme() != "freemobile" {
            return Err(Error::unsupported_scheme(dsn, Some("freemobile"), &SCHEMES));
        }

        let login = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let phone = text(&dsn.get_required_option("phone")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = FreeMobileTransport::new(
            &login,
            &password,
            &phone,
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

impl TransportFactoryInterface for FreeMobileTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_free_mobile(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
