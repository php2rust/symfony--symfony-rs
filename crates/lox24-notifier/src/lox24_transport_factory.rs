//! Port of Symfony\Component\Notifier\Bridge\Lox24\Lox24TransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier Lox24TransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::Lox24Transport;

const SCHEME: &str = "lox24";

/// `final class Lox24TransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct Lox24TransportFactory {
    base: AbstractTransportFactory,
}

impl Lox24TransportFactory {
    /// `new Lox24TransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `Lox24Transport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_lox24(&self, dsn: &Dsn) -> Result<Lox24Transport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(
                dsn,
                Some(dsn.get_scheme()),
                &[SCHEME],
            ));
        }

        let user = AbstractTransportFactory::get_user(dsn)?;
        let token = AbstractTransportFactory::get_password(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = Lox24Transport::new(
            &user,
            &token,
            &from,
            dsn.get_options().clone(),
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

impl TransportFactoryInterface for Lox24TransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_lox24(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
