//! Port of Symfony\Component\Notifier\Bridge\Expo\ExpoTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/expo-notifier ExpoTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::ExpoTransport;

const SCHEMES: [&str; 1] = ["expo"];

/// `final class ExpoTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ExpoTransportFactory {
    base: AbstractTransportFactory,
}

impl ExpoTransportFactory {
    /// `new ExpoTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `ExpoTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`.
    pub fn create_expo(&self, dsn: &Dsn) -> Result<ExpoTransport> {
        if dsn.get_scheme() != "expo" {
            return Err(Error::unsupported_scheme(dsn, Some("expo"), &SCHEMES));
        }

        let token = dsn.get_user();
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = ExpoTransport::new(
            token,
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

impl TransportFactoryInterface for ExpoTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_expo(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
