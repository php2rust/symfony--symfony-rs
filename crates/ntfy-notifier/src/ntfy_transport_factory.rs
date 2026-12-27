//! Port of Symfony\Component\Notifier\Bridge\Ntfy\NtfyTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ntfy-notifier NtfyTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::NtfyTransport;

const SCHEME: &str = "ntfy";

/// `final class NtfyTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct NtfyTransportFactory {
    base: AbstractTransportFactory,
}

impl NtfyTransportFactory {
    /// `new NtfyTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `NtfyTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`.
    pub fn create_ntfy(&self, dsn: &Dsn) -> Result<NtfyTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        // substr($dsn->getPath(), 1)
        let topic = dsn
            .get_path()
            .and_then(|path| path.get(1..))
            .unwrap_or_default();

        // "secureHttp" is the legacy spelling of the "ssl" option
        let ssl = AbstractTransportFactory::get_ssl(dsn)
            .unwrap_or_else(|| dsn.get_boolean_option("secureHttp", true));

        let mut transport = NtfyTransport::new(
            topic,
            ssl,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport.set_host(host);
        if let Some(port) = dsn.get_port(None).filter(|port| *port != 0) {
            transport.set_port(Some(port));
        }

        if let Some(user) = dsn
            .get_user()
            .filter(|user| !user.is_empty() && *user != "0")
        {
            transport = transport.set_user(Some(user));
        }

        if let Some(password) = dsn
            .get_password()
            .filter(|password| !password.is_empty() && *password != "0")
        {
            transport = transport.set_password(Some(password));
        }

        Ok(transport)
    }
}

impl TransportFactoryInterface for NtfyTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_ntfy(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
