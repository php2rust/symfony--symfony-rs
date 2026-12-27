//! Port of Symfony\Component\Notifier\Bridge\Sendberry\SendberryTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendberry-notifier SendberryTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SendberryTransport;

const SCHEME: &str = "sendberry";

/// `final class SendberryTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SendberryTransportFactory {
    base: AbstractTransportFactory,
}

impl SendberryTransportFactory {
    /// `new SendberryTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `SendberryTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_sendberry(&self, dsn: &Dsn) -> Result<SendberryTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        let username = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let auth_key = text(&dsn.get_required_option("auth_key")?);
        let from = text(&dsn.get_required_option("from")?);

        let transport = SendberryTransport::new(
            &username,
            &password,
            &auth_key,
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

impl TransportFactoryInterface for SendberryTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_sendberry(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
