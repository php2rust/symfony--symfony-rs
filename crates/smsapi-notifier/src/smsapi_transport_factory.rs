//! Port of Symfony\Component\Notifier\Bridge\Smsapi\SmsapiTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsapi-notifier SmsapiTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SmsapiTransport;

const SCHEME: &str = "smsapi";

/// `final class SmsapiTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SmsapiTransportFactory {
    base: AbstractTransportFactory,
}

impl SmsapiTransportFactory {
    /// `new SmsapiTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `SmsapiTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_smsapi(&self, dsn: &Dsn) -> Result<SmsapiTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let auth_token = AbstractTransportFactory::get_user(dsn)?;
        let from = dsn.get_string_option("from").unwrap_or_default();
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let fast = dsn.get_boolean_option("fast", false);
        let test = dsn.get_boolean_option("test", false);
        let port = dsn.get_port(None);

        let transport = SmsapiTransport::new(
            &auth_token,
            &from,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_fast(fast)
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        transport.set_test(test);
        Ok(transport)
    }
}

impl TransportFactoryInterface for SmsapiTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_smsapi(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
