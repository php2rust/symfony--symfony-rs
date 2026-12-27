//! Port of Symfony\Component\Notifier\Bridge\Redlink\RedlinkTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/redlink-notifier RedlinkTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::RedlinkTransport;

const SCHEME: &str = "redlink";

/// `final class RedlinkTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct RedlinkTransportFactory {
    base: AbstractTransportFactory,
}

impl RedlinkTransportFactory {
    /// `new RedlinkTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `RedlinkTransport`. The API and app tokens are
    /// the DSN's user and password (empty when not given).
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `MissingRequiredOptionException`.
    pub fn create_redlink(&self, dsn: &Dsn) -> Result<RedlinkTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_key = dsn.get_user().unwrap_or_default();
        let app_token = dsn.get_password().unwrap_or_default();
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let from = text(&dsn.get_required_option("from")?);
        let version = text(&dsn.get_required_option("version")?);

        let transport = RedlinkTransport::new(
            api_key,
            app_token,
            Some(&from),
            Some(&version),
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

impl TransportFactoryInterface for RedlinkTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_redlink(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
