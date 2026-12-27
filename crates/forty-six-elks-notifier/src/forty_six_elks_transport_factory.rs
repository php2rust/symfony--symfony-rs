//! Port of Symfony\Component\Notifier\Bridge\FortySixElks\FortySixElksTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/forty-six-elks-notifier FortySixElksTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::FortySixElksTransport;

const SCHEMES: [&str; 1] = ["forty-six-elks"];

/// `final class FortySixElksTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct FortySixElksTransportFactory {
    base: AbstractTransportFactory,
}

impl FortySixElksTransportFactory {
    /// `new FortySixElksTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `FortySixElksTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `MissingRequiredOptionException`,
    /// `IncompleteDsnException`.
    pub fn create_forty_six_elks(&self, dsn: &Dsn) -> Result<FortySixElksTransport> {
        if dsn.get_scheme() != "forty-six-elks" {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("forty-six-elks"),
                &SCHEMES,
            ));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let from = text(&dsn.get_required_option("from")?);

        let transport = FortySixElksTransport::new(
            &AbstractTransportFactory::get_user(dsn)?,
            &AbstractTransportFactory::get_password(dsn)?,
            &from,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for FortySixElksTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_forty_six_elks(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
