//! Port of Symfony\Component\Notifier\Bridge\Esendex\EsendexTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/esendex-notifier EsendexTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::EsendexTransport;

const SCHEMES: [&str; 1] = ["esendex"];

/// `final class EsendexTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct EsendexTransportFactory {
    base: AbstractTransportFactory,
}

impl EsendexTransportFactory {
    /// `new EsendexTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `EsendexTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_esendex(&self, dsn: &Dsn) -> Result<EsendexTransport> {
        if dsn.get_scheme() != "esendex" {
            return Err(Error::unsupported_scheme(dsn, Some("esendex"), &SCHEMES));
        }

        let email = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let account_reference = text(&dsn.get_required_option("accountreference")?);
        let from = text(&dsn.get_required_option("from")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = EsendexTransport::new(
            &email,
            &password,
            &account_reference,
            &from,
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

impl TransportFactoryInterface for EsendexTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_esendex(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
