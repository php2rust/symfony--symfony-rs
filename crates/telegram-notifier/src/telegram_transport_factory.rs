//! Port of Symfony\Component\Notifier\Bridge\Telegram\TelegramTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/telegram-notifier TelegramTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::TelegramTransport;

const SCHEME: &str = "telegram";

/// `final class TelegramTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct TelegramTransportFactory {
    base: AbstractTransportFactory,
}

/// `getToken($dsn)`: `user:password`.
fn get_token(dsn: &Dsn) -> Result<String> {
    let dsn_string = format!("telegram://{}", dsn.get_host());
    match (dsn.get_user(), dsn.get_password()) {
        (None, None) => Err(Error::incomplete_dsn("Missing token.", Some(&dsn_string))),
        (_, None) => Err(Error::incomplete_dsn("Malformed token.", Some(&dsn_string))),
        (user, Some(password)) => Ok(format!("{}:{password}", user.unwrap_or_default())),
    }
}

impl TelegramTransportFactory {
    /// `new TelegramTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `TelegramTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_telegram(&self, dsn: &Dsn) -> Result<TelegramTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let token = get_token(dsn)?;
        let channel = dsn.get_string_option("channel");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        // "sslmode=disable" is the legacy spelling of the "ssl=false" option
        let ssl = AbstractTransportFactory::get_ssl(dsn)
            .unwrap_or_else(|| dsn.get_string_option("sslmode").as_deref() != Some("disable"));

        let transport = TelegramTransport::new(
            &token,
            channel.as_deref(),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
            !ssl,
        )?;
        transport.set_host(host).set_port(port);
        Ok(transport)
    }
}

impl TransportFactoryInterface for TelegramTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_telegram(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
