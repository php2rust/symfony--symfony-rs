//! Port of Symfony\Component\Notifier\Bridge\Zendesk\ZendeskTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/zendesk-notifier ZendeskTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::ZendeskTransport;

const SCHEME: &str = "zendesk";

/// `final class ZendeskTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct ZendeskTransportFactory {
    base: AbstractTransportFactory,
}

impl ZendeskTransportFactory {
    /// `new ZendeskTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `ZendeskTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_zendesk(&self, dsn: &Dsn) -> Result<ZendeskTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let email_address = AbstractTransportFactory::get_user(dsn)?;
        let api_token = AbstractTransportFactory::get_password(dsn)?;
        let host = Self::get_host(dsn)?;

        let transport = ZendeskTransport::new(
            &email_address,
            &api_token,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(Some(&host))
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }

    /// `getHost($dsn)`.
    fn get_host(dsn: &Dsn) -> Result<String> {
        let host = dsn.get_host();
        if host == "default" {
            return Err(Error::incomplete_dsn(
                "Host is not set.",
                Some("zendesk://default"),
            ));
        }

        if !host.ends_with(".zendesk.com") {
            return Err(Error::incomplete_dsn(
                "Host must be in format: \"subdomain.zendesk.com\".",
                Some(&format!("zendesk://{host}")),
            ));
        }

        Ok(host.to_owned())
    }
}

impl TransportFactoryInterface for ZendeskTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_zendesk(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
