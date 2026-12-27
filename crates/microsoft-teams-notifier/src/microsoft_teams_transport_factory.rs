//! Port of Symfony\Component\Notifier\Bridge\MicrosoftTeams\MicrosoftTeamsTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/microsoft-teams-notifier MicrosoftTeamsTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::http_build_query;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::MicrosoftTeamsTransport;

const SCHEME: &str = "microsoftteams";

/// `final class MicrosoftTeamsTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MicrosoftTeamsTransportFactory {
    base: AbstractTransportFactory,
}

impl MicrosoftTeamsTransportFactory {
    /// `new MicrosoftTeamsTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `MicrosoftTeamsTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_microsoft_teams(&self, dsn: &Dsn) -> Result<MicrosoftTeamsTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let Some(mut path) = dsn.get_path().map(str::to_owned) else {
            return Err(Error::incomplete_dsn(
                "Path is not set.",
                Some(&format!("microsoftteams://{}", dsn.get_host())),
            ));
        };

        let host = dsn.get_host();
        let port = dsn.get_port(None);
        let query = dsn.get_options();
        if !query.is_empty() {
            path.push('?');
            path.push_str(&http_build_query(query));
        }

        let transport = MicrosoftTeamsTransport::new(
            &path,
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

impl TransportFactoryInterface for MicrosoftTeamsTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_microsoft_teams(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
