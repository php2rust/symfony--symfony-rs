//! Port of Symfony\Component\Notifier\Bridge\Mattermost\MattermostTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mattermost-notifier MattermostTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::MattermostTransport;

const SCHEME: &str = "mattermost";

/// `final class MattermostTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MattermostTransportFactory {
    base: AbstractTransportFactory,
}

impl MattermostTransportFactory {
    /// `new MattermostTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `MattermostTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_mattermost(&self, dsn: &Dsn) -> Result<MattermostTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let path = dsn.get_path().map(str::to_owned);
        let token = AbstractTransportFactory::get_user(dsn)?;
        let channel = text(&dsn.get_required_option("channel")?);
        let host = Some(dsn.get_host());
        let port = dsn.get_port(None);

        let transport = MattermostTransport::new(
            &token,
            &channel,
            path.as_deref(),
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

impl TransportFactoryInterface for MattermostTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_mattermost(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
