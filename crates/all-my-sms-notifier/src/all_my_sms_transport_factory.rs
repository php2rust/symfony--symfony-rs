//! Port of Symfony\Component\Notifier\Bridge\AllMySms\AllMySmsTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/all-my-sms-notifier AllMySmsTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::AllMySmsTransport;

const SCHEMES: [&str; 1] = ["allmysms"];

/// `final class AllMySmsTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct AllMySmsTransportFactory {
    base: AbstractTransportFactory,
}

impl AllMySmsTransportFactory {
    /// `new AllMySmsTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `AllMySmsTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_all_my_sms(&self, dsn: &Dsn) -> Result<AllMySmsTransport> {
        if dsn.get_scheme() != "allmysms" {
            return Err(Error::unsupported_scheme(dsn, Some("allmysms"), &SCHEMES));
        }

        let login = AbstractTransportFactory::get_user(dsn)?;
        let api_key = AbstractTransportFactory::get_password(dsn)?;
        let from = dsn.get_string_option("from");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = AllMySmsTransport::new(
            &login,
            &api_key,
            from.as_deref(),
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

impl TransportFactoryInterface for AllMySmsTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_all_my_sms(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
