//! Port of Symfony\Component\Notifier\Bridge\GoIp\GoIpTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/go-ip-notifier GoIpTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::GoIpTransport;

/// `GoIpTransportFactory::SCHEME_NAME`.
const SCHEME_NAME: &str = "goip";

const SCHEMES: [&str; 1] = [SCHEME_NAME];

/// `final class GoIpTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct GoIpTransportFactory {
    base: AbstractTransportFactory,
}

impl GoIpTransportFactory {
    /// `new GoIpTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `GoIpTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`, and an `InvalidArgumentException`
    /// for a SIM slot of 0.
    pub fn create_go_ip(&self, dsn: &Dsn) -> Result<GoIpTransport> {
        if SCHEME_NAME != dsn.get_scheme() {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME_NAME), &SCHEMES));
        }

        let username = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let sim_slot =
            php2rs_compatibility_tools::value::ops::to_int(&dsn.get_required_option("sim_slot")?);
        if 0 == sim_slot {
            return Err(Error::invalid_argument(format!(
                "The provided SIM-Slot: \"{sim_slot}\" is not valid."
            )));
        }

        let transport = GoIpTransport::new(
            &username,
            &password,
            sim_slot,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(Some(dsn.get_host()))
            .set_port(dsn.get_port(None))
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport)
    }
}

impl TransportFactoryInterface for GoIpTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_go_ip(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
