//! Port of Symfony\Component\Notifier\Bridge\OneSignal\OneSignalTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/one-signal-notifier OneSignalTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::OneSignalTransport;

const SCHEME: &str = "onesignal";

/// `final class OneSignalTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct OneSignalTransportFactory {
    base: AbstractTransportFactory,
}

impl OneSignalTransportFactory {
    /// `new OneSignalTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `OneSignalTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_one_signal(&self, dsn: &Dsn) -> Result<OneSignalTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let app_id = AbstractTransportFactory::get_user(dsn)?;
        let api_key = AbstractTransportFactory::get_password(dsn)?;
        let default_recipient_id = dsn.get_string_option("defaultRecipientId");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = OneSignalTransport::new(
            &app_id,
            &api_key,
            default_recipient_id.as_deref(),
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

impl TransportFactoryInterface for OneSignalTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_one_signal(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
