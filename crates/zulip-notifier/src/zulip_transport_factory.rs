//! Port of Symfony\Component\Notifier\Bridge\Zulip\ZulipTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zulip-notifier ZulipTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::ZulipTransport;

const SCHEME: &str = "zulip";

/// `final class ZulipTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ZulipTransportFactory {
    base: AbstractTransportFactory,
}

impl ZulipTransportFactory {
    /// `new ZulipTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `ZulipTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_zulip(&self, dsn: &Dsn) -> Result<ZulipTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let email = AbstractTransportFactory::get_user(dsn)?;
        let token = AbstractTransportFactory::get_password(dsn)?;
        let channel = text(&dsn.get_required_option("channel")?);
        let host = dsn.get_host();
        let port = dsn.get_port(None);

        let transport = ZulipTransport::new(
            &email,
            &token,
            &channel,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(Some(host))
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for ZulipTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_zulip(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
