//! Port of Symfony\Component\Notifier\Bridge\Firebase\FirebaseTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/firebase-notifier FirebaseTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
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
    /// `UnsupportedSchemeException`, `IncompleteDsnException`, or
    /// `MissingRequiredOptionException`.
    pub fn create_firebase(&self, dsn: &Dsn) -> Result<FirebaseTransport> {
        if dsn.get_scheme() != "firebase" {
            return Err(Error::unsupported_scheme(dsn, Some("firebase"), &SCHEMES));
        }

        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);
        let user = AbstractTransportFactory::get_user(dsn)?;

        let options = || -> Result<[String; 3]> {
            Ok([
                text(&dsn.get_required_option("project_id")?),
                text(&dsn.get_required_option("private_key_id")?),
                text(&dsn.get_required_option("private_key")?),
            ])
        };
        let (user, [project_id, private_key_id, private_key]) = match options() {
            Ok(options) => (user, options),
            Err(error) => {
                // a service account DSN has no password, only the legacy
                // server key DSN has one
                if dsn.get_password().is_none() {
                    return Err(error);
                }

                symfony_deprecation_contracts::trigger_deprecation(
                    b"symfony/firebase-notifier",
                    b"8.2",
                    b"Using the \"firebase://USERNAME:PASSWORD@default\" DSN is deprecated, it cannot send messages since Google shut down the legacy Firebase Cloud Messaging API. Use \"firebase://CLIENT_EMAIL@default?project_id=...&private_key_id=...&private_key=...\" instead.",
                );

                Default::default()
            }
        };

        let transport = FirebaseTransport::new(
            &project_id,
            &user,
            &private_key_id,
            &private_key,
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

impl TransportFactoryInterface for FirebaseTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_firebase(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
