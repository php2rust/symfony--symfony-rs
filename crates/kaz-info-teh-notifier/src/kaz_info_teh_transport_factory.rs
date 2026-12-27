//! Port of Symfony\Component\Notifier\Bridge\KazInfoTeh\KazInfoTehTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/kaz-info-teh-notifier KazInfoTehTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::KazInfoTehTransport;

const SCHEMES: [&str; 1] = ["kaz-info-teh"];

/// `final class KazInfoTehTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct KazInfoTehTransportFactory {
    base: AbstractTransportFactory,
}

impl KazInfoTehTransportFactory {
    /// `new KazInfoTehTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `KazInfoTehTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_kaz_info_teh(&self, dsn: &Dsn) -> Result<KazInfoTehTransport> {
        if dsn.get_scheme() != "kaz-info-teh" {
            return Err(Error::unsupported_scheme(
                dsn,
                Some("kaz-info-teh"),
                &SCHEMES,
            ));
        }

        let username = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let sender = text(&dsn.get_required_option("sender")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = KazInfoTehTransport::new(
            &username,
            &password,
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

impl TransportFactoryInterface for KazInfoTehTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_kaz_info_teh(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
