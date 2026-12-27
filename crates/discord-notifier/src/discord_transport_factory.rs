//! Port of Symfony\Component\Notifier\Bridge\Discord\DiscordTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/discord-notifier DiscordTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::{DiscordBotTransport, DiscordTransport};

const SCHEMES: [&str; 2] = ["discord", "discord+bot"];

/// `final class DiscordTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct DiscordTransportFactory {
    base: AbstractTransportFactory,
}

impl DiscordTransportFactory {
    /// `new DiscordTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }
}

impl TransportFactoryInterface for DiscordTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        match dsn.get_scheme() {
            "discord" => {
                let token = AbstractTransportFactory::get_user(dsn)?;
                let webhook_id = text(&dsn.get_required_option("webhook_id")?);
                let transport = DiscordTransport::new(
                    &token,
                    &webhook_id,
                    self.base.client().cloned(),
                    self.base.dispatcher().cloned(),
                )?;
                transport
                    .set_host(host)
                    .set_port(port)
                    .set_ssl(AbstractTransportFactory::get_ssl(dsn));
                Ok(Arc::new(transport))
            }
            "discord+bot" => {
                let token = AbstractTransportFactory::get_user(dsn)?;
                let transport = DiscordBotTransport::new(
                    &token,
                    self.base.client().cloned(),
                    self.base.dispatcher().cloned(),
                )?;
                transport
                    .set_host(host)
                    .set_port(port)
                    .set_ssl(AbstractTransportFactory::get_ssl(dsn));
                Ok(Arc::new(transport))
            }
            _ => Err(Error::unsupported_scheme(dsn, Some("discord"), &SCHEMES)),
        }
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
