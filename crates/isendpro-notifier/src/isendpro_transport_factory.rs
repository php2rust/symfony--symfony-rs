//! Port of Symfony\Component\Notifier\Bridge\Isendpro\IsendproTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/isendpro-notifier IsendproTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::IsendproTransport;

const SCHEMES: [&str; 1] = ["isendpro"];

/// `final class IsendproTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct IsendproTransportFactory {
    base: AbstractTransportFactory,
}

impl IsendproTransportFactory {
    /// `new IsendproTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `IsendproTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_isendpro(&self, dsn: &Dsn) -> Result<IsendproTransport> {
        if dsn.get_scheme() != "isendpro" {
            return Err(Error::unsupported_scheme(dsn, Some("isendpro"), &SCHEMES));
        }

        let keyid = AbstractTransportFactory::get_user(dsn)?;
        let from = dsn.get_string_option("from");
        let no_stop = dsn.get_boolean_option("no_stop", false);
        let sandbox = dsn.get_boolean_option("sandbox", false);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = IsendproTransport::new(
            &keyid,
            from.as_deref(),
            no_stop,
            sandbox,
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

impl TransportFactoryInterface for IsendproTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_isendpro(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
