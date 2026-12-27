//! Port of Symfony\Component\Notifier\Bridge\ClickSend\ClickSendTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/click-send-notifier ClickSendTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::ClickSendTransport;

const TRANSPORT_SCHEME: &str = "clicksend";

/// `final class ClickSendTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ClickSendTransportFactory {
    base: AbstractTransportFactory,
}

impl ClickSendTransportFactory {
    /// `new ClickSendTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `ClickSendTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_click_send(&self, dsn: &Dsn) -> Result<ClickSendTransport> {
        if dsn.get_scheme() != TRANSPORT_SCHEME {
            return Err(Error::unsupported_scheme(
                dsn,
                Some(TRANSPORT_SCHEME),
                &[TRANSPORT_SCHEME],
            ));
        }

        let api_username = AbstractTransportFactory::get_user(dsn)?;
        let api_key = AbstractTransportFactory::get_password(dsn)?;
        let from = dsn.get_string_option("from");
        let source = dsn.get_string_option("source");
        let list_id = dsn.get_string_option("list_id");
        let from_email = dsn.get_string_option("from_email");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = ClickSendTransport::new(
            &api_username,
            &api_key,
            from.as_deref(),
            source.as_deref(),
            list_id.as_deref(),
            from_email.as_deref(),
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

impl TransportFactoryInterface for ClickSendTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_click_send(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[TRANSPORT_SCHEME])
    }
}
