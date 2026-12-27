//! Port of Symfony\Component\Notifier\Bridge\SmsSluzba\SmsSluzbaTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-sluzba-notifier SmsSluzbaTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SmsSluzbaTransport;

const SCHEME: &str = "sms-sluzba";

/// `final class SmsSluzbaTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SmsSluzbaTransportFactory {
    base: AbstractTransportFactory,
}

impl SmsSluzbaTransportFactory {
    /// `new SmsSluzbaTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `SmsSluzbaTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_sms_sluzba(&self, dsn: &Dsn) -> Result<SmsSluzbaTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let username = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = SmsSluzbaTransport::new(
            &username,
            &password,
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

impl TransportFactoryInterface for SmsSluzbaTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_sms_sluzba(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
