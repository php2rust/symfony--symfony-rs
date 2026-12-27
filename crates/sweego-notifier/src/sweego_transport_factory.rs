//! Port of Symfony\Component\Notifier\Bridge\Sweego\SweegoTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-notifier SweegoTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::{SweegoOptions, SweegoSettings, SweegoTransport};

const SCHEME: &str = "sweego";

/// `final class SweegoTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SweegoTransportFactory {
    base: AbstractTransportFactory,
}

impl SweegoTransportFactory {
    /// `new SweegoTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `SweegoTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_sweego(&self, dsn: &Dsn) -> Result<SweegoTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let api_key = AbstractTransportFactory::get_user(dsn)?;
        let settings = SweegoSettings {
            region: text(&dsn.get_required_option(SweegoOptions::REGION)?),
            campaign_type: text(&dsn.get_required_option(SweegoOptions::CAMPAIGN_TYPE)?),
            bat: Some(dsn.get_boolean_option(SweegoOptions::BAT, false)),
            campaign_id: dsn.get_string_option(SweegoOptions::CAMPAIGN_ID),
            shorten_urls: Some(dsn.get_boolean_option(SweegoOptions::SHORTEN_URLS, true)),
            shorten_with_protocol: Some(
                dsn.get_boolean_option(SweegoOptions::SHORTEN_WITH_PROTOCOL, true),
            ),
        };
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = SweegoTransport::new(
            &api_key,
            settings,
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

impl TransportFactoryInterface for SweegoTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_sweego(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
