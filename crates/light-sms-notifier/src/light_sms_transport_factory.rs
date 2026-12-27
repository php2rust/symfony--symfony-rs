//! Port of Symfony\Component\Notifier\Bridge\LightSms\LightSmsTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/light-sms-notifier LightSmsTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::LightSmsTransport;

const SCHEMES: [&str; 1] = ["lightsms"];

/// `final class LightSmsTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct LightSmsTransportFactory {
    base: AbstractTransportFactory,
}

impl LightSmsTransportFactory {
    /// `new LightSmsTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `LightSmsTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_light_sms(&self, dsn: &Dsn) -> Result<LightSmsTransport> {
        if dsn.get_scheme() != "lightsms" {
            return Err(Error::unsupported_scheme(dsn, Some("lightsms"), &SCHEMES));
        }

        let login = AbstractTransportFactory::get_user(dsn)?;
        let token = AbstractTransportFactory::get_password(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = LightSmsTransport::new(
            &login,
            &token,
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

impl TransportFactoryInterface for LightSmsTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_light_sms(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
