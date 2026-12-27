//! Port of Symfony\Component\Notifier\Bridge\Engagespot\EngagespotTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/engagespot-notifier EngagespotTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::EngagespotTransport;

const SCHEMES: [&str; 1] = ["engagespot"];

/// `final class EngagespotTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct EngagespotTransportFactory {
    base: AbstractTransportFactory,
}

impl EngagespotTransportFactory {
    /// `new EngagespotTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `EngagespotTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `MissingRequiredOptionException`, and
    /// a `TypeError` when the DSN has no user (the API key).
    pub fn create_engagespot(&self, dsn: &Dsn) -> Result<EngagespotTransport> {
        if dsn.get_scheme() != "engagespot" {
            return Err(Error::unsupported_scheme(dsn, Some("engagespot"), &SCHEMES));
        }

        let api_key = dsn.get_user().map(str::to_owned);
        let campaign_name = text(&dsn.get_required_option("campaign_name")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        // PHP passes the nullable user to a `string` parameter.
        let Some(api_key) = api_key else {
            return Err(Error::other(
                vec!["TypeError".to_owned(), "Error".to_owned()],
                format!(
                    "{}::__construct(): Argument #1 ($apiKey) must be of type string, null given",
                    EngagespotTransport::CLASS
                ),
            ));
        };
        let transport = EngagespotTransport::new(
            &api_key,
            &campaign_name,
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

impl TransportFactoryInterface for EngagespotTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_engagespot(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
