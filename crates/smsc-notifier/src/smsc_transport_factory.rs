//! Port of Symfony\Component\Notifier\Bridge\Smsc\SmscTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/smsc-notifier SmscTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::SmscTransport;

const SCHEME: &str = "smsc";

/// `final class SmscTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct SmscTransportFactory {
    base: AbstractTransportFactory,
}

impl SmscTransportFactory {
    /// `new SmscTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `SmscTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_smsc(&self, dsn: &Dsn) -> Result<SmscTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        // `$dsn->getUser()`/`getPassword()` may be null: PHP's TypeError
        // in the constructor.
        let login = dsn.get_user().map(str::to_owned);
        let password = dsn.get_password().map(str::to_owned);
        let from = text(&dsn.get_required_option("from")?);
        let (Some(login), Some(password)) = (login, password) else {
            let argument = if dsn.get_user().is_none() {
                "#1 ($login)"
            } else {
                "#2 ($password)"
            };
            return Err(Error::from_throwable(Box::new(
                php2rs_compatibility_tools::value::Thrown::new(
                    "TypeError",
                    format!(
                        "{}::__construct(): Argument {argument} must be of type string, null given",
                        SmscTransport::CLASS
                    ),
                    0,
                ),
            )));
        };

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());

        let transport = SmscTransport::new(
            &login,
            &password,
            &from,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for SmscTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_smsc(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
