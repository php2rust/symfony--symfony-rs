//! Port of Symfony\Component\Notifier\Bridge\MessageMedia\MessageMediaTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/message-media-notifier MessageMediaTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::MessageMediaTransport;

const SCHEME: &str = "messagemedia";

/// `final class MessageMediaTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MessageMediaTransportFactory {
    base: AbstractTransportFactory,
}

impl MessageMediaTransportFactory {
    /// `new MessageMediaTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `MessageMediaTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_message_media(&self, dsn: &Dsn) -> Result<MessageMediaTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_key = AbstractTransportFactory::get_user(dsn)?;
        let api_secret = AbstractTransportFactory::get_password(dsn)?;
        let from = dsn.get_string_option("from");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = MessageMediaTransport::new(
            &api_key,
            &api_secret,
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

impl TransportFactoryInterface for MessageMediaTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_message_media(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
