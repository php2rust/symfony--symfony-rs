//! Port of Symfony\Component\Notifier\Bridge\SmsProxima\SmsProximaTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sms-proxima-notifier SmsProximaTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SmsProximaTransport;

const SCHEME: &str = "sms-proxima";

/// `final class SmsProximaTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SmsProximaTransportFactory {
    base: AbstractTransportFactory,
}

impl SmsProximaTransportFactory {
    /// `new SmsProximaTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `SmsProximaTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_sms_proxima(&self, dsn: &Dsn) -> Result<SmsProximaTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let token = AbstractTransportFactory::get_user(dsn)?;
        let from = text(&dsn.get_option("from", "".into()));
        let transport = SmsProximaTransport::new(
            &token,
            &from,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for SmsProximaTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_sms_proxima(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
