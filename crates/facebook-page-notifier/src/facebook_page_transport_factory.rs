//! Port of Symfony\Component\Notifier\Bridge\FacebookPage\FacebookPageTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/facebook-page-notifier FacebookPageTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::FacebookPageTransport;

const SCHEME: &str = "facebook-page";
const DEFAULT_API_VERSION: &str = "v26.0";

/// `final class FacebookPageTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct FacebookPageTransportFactory {
    base: AbstractTransportFactory,
}

impl FacebookPageTransportFactory {
    /// `new FacebookPageTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `FacebookPageTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`, `MissingRequiredOptionException`.
    pub fn create_facebook_page(&self, dsn: &Dsn) -> Result<FacebookPageTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let page_access_token = AbstractTransportFactory::get_user(dsn)?;
        let page_id = text(&dsn.get_required_option("page_id")?);
        let api_version = text(&dsn.get_option("api_version", DEFAULT_API_VERSION.into()));
        let transport = FacebookPageTransport::new(
            &page_access_token,
            &page_id,
            &api_version,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for FacebookPageTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_facebook_page(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
