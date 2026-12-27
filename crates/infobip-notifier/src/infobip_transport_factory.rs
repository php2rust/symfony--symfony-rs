//! Port of Symfony\Component\Notifier\Bridge\Infobip\InfobipTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/infobip-notifier InfobipTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::InfobipTransport;

const SCHEMES: [&str; 1] = ["infobip"];

/// `final class InfobipTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct InfobipTransportFactory {
    base: AbstractTransportFactory,
}

impl InfobipTransportFactory {
    /// `new InfobipTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `InfobipTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_infobip(&self, dsn: &Dsn) -> Result<InfobipTransport> {
        if dsn.get_scheme() != "infobip" {
            return Err(Error::unsupported_scheme(dsn, Some("infobip"), &SCHEMES));
        }

        let auth_token = AbstractTransportFactory::get_user(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let host = Some(dsn.get_host());
        let port = dsn.get_port(None);

        let transport = InfobipTransport::new(
            &auth_token,
            &from,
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

impl TransportFactoryInterface for InfobipTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_infobip(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
