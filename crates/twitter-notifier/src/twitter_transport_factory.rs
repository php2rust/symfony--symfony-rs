//! Port of Symfony\Component\Notifier\Bridge\Twitter\TwitterTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twitter-notifier TwitterTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::TwitterTransport;

const SCHEME: &str = "twitter";

/// `final class TwitterTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct TwitterTransportFactory {
    base: AbstractTransportFactory,
}

impl TwitterTransportFactory {
    /// `new TwitterTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `TwitterTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_twitter(&self, dsn: &Dsn) -> Result<TwitterTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_key = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let mut parts = password.split(':').map(str::to_owned);
        let api_secret = parts.next();
        let access_token = parts.next();
        let access_secret = parts.next();

        for (name, key) in [
            ("API Key", Some(&api_key)),
            ("API Key Secret", api_secret.as_ref()),
            ("Access Token", access_token.as_ref()),
            ("Access Token Secret", access_secret.as_ref()),
        ] {
            if !key.is_some_and(|key| Value::from(key.as_str()).is_truthy()) {
                return Err(Error::incomplete_dsn(
                    &format!("{name} is missing."),
                    Some(&format!("twitter://{}", dsn.get_host())),
                ));
            }
        }

        let transport = TwitterTransport::new(
            &api_key,
            api_secret.as_deref().unwrap_or_default(),
            access_token.as_deref().unwrap_or_default(),
            access_secret.as_deref().unwrap_or_default(),
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host((dsn.get_host() != "default").then(|| dsn.get_host()))
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for TwitterTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_twitter(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
