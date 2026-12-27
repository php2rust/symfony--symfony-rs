//! Port of Symfony\Component\Notifier\Bridge\OvhCloud\OvhCloudTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/ovh-cloud-notifier OvhCloudTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::OvhCloudTransport;

const SCHEME: &str = "ovhcloud";

/// `final class OvhCloudTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct OvhCloudTransportFactory {
    base: AbstractTransportFactory,
}

impl OvhCloudTransportFactory {
    /// `new OvhCloudTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as an `OvhCloudTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_ovh_cloud(&self, dsn: &Dsn) -> Result<OvhCloudTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let application_key = AbstractTransportFactory::get_user(dsn)?;
        let application_secret = AbstractTransportFactory::get_password(dsn)?;
        let consumer_key = text(&dsn.get_required_option("consumer_key")?);
        let service_name = text(&dsn.get_required_option("service_name")?);
        let sender = dsn.get_string_option("sender");
        let no_stop_clause = dsn.get_boolean_option("no_stop_clause", false);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = OvhCloudTransport::new(
            &application_key,
            &application_secret,
            &consumer_key,
            &service_name,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport
            .set_host(host)
            .set_port(port)
            .set_ssl(AbstractTransportFactory::get_ssl(dsn));
        Ok(transport
            .set_sender(sender.as_deref())
            .set_no_stop_clause(no_stop_clause))
    }
}

impl TransportFactoryInterface for OvhCloudTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_ovh_cloud(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
