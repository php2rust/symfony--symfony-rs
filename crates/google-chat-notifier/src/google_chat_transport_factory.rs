//! Port of Symfony\Component\Notifier\Bridge\GoogleChat\GoogleChatTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/google-chat-notifier GoogleChatTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::GoogleChatTransport;

const SCHEMES: [&str; 1] = ["googlechat"];

/// `final class GoogleChatTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct GoogleChatTransportFactory {
    base: AbstractTransportFactory,
}

impl GoogleChatTransportFactory {
    /// `new GoogleChatTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `GoogleChatTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`, and a
    /// `TypeError` when the DSN has no space in its path.
    pub fn create_google_chat(&self, dsn: &Dsn) -> Result<GoogleChatTransport> {
        if dsn.get_scheme() != "googlechat" {
            return Err(Error::unsupported_scheme(dsn, Some("googlechat"), &SCHEMES));
        }

        // `explode('/', $dsn->getPath())[1]`.
        let space = dsn.get_path().unwrap_or_default().split('/').nth(1);
        let access_key = AbstractTransportFactory::get_user(dsn)?;
        let access_token = AbstractTransportFactory::get_password(dsn)?;
        let thread_key = dsn.get_string_option("thread_key");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let Some(space) = space else {
            return Err(Error::other(
                vec!["TypeError".to_owned(), "Error".to_owned()],
                format!(
                    "{}::__construct(): Argument #1 ($space) must be of type string, null given",
                    GoogleChatTransport::CLASS
                ),
            ));
        };
        let transport = GoogleChatTransport::new(
            space,
            &access_key,
            &access_token,
            thread_key.as_deref(),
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

impl TransportFactoryInterface for GoogleChatTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_google_chat(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
