//! Port of Symfony\Component\Notifier\Bridge\Octopush\OctopushTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/octopush-notifier OctopushTransportFactory.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::url::urlencode;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::OctopushTransport;

const SCHEME: &str = "octopush";

/// `final class OctopushTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct OctopushTransportFactory {
    base: AbstractTransportFactory,
}

impl OctopushTransportFactory {
    /// `new OctopushTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `OctopushTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_octopush(&self, dsn: &Dsn) -> Result<OctopushTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let user_login = String::from_utf8_lossy(&urlencode(
            AbstractTransportFactory::get_user(dsn)?.as_bytes(),
        ))
        .into_owned();
        let api_key = AbstractTransportFactory::get_password(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let r#type = text(&dsn.get_required_option("type")?);

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = OctopushTransport::new(
            &user_login,
            &api_key,
            &from,
            &r#type,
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

impl TransportFactoryInterface for OctopushTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_octopush(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
