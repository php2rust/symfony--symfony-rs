//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::FirebaseTransport;

const SCHEMES: [&str; 1] = ["firebase"];

/// `final class FirebaseTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct FirebaseTransportFactory {
    base: AbstractTransportFactory,
}

impl FirebaseTransportFactory {
    /// `new FirebaseTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `FirebaseTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`.
    pub fn create_firebase(&self, dsn: &Dsn) -> Result<FirebaseTransport> {
        if dsn.get_scheme() != "firebase" {
            return Err(Error::unsupported_scheme(dsn, Some("firebase"), &SCHEMES));
        }

        let token = format!(
            "{}:{}",
            AbstractTransportFactory::get_user(dsn)?,
            AbstractTransportFactory::get_password(dsn)?
        );
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = FirebaseTransport::new(
            &token,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport.set_host(host).set_port(port);
        Ok(transport)
    }
}

impl TransportFactoryInterface for FirebaseTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_firebase(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
