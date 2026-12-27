//! Port of Symfony\Component\Notifier\Bridge\Bandwidth\BandwidthTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/bandwidth-notifier BandwidthTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::BandwidthTransport;

const TRANSPORT_SCHEME: &str = "bandwidth";

/// `final class BandwidthTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct BandwidthTransportFactory {
    base: AbstractTransportFactory,
}

impl BandwidthTransportFactory {
    /// `new BandwidthTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `BandwidthTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_bandwidth(&self, dsn: &Dsn) -> Result<BandwidthTransport> {
        if dsn.get_scheme() != TRANSPORT_SCHEME {
            return Err(Error::unsupported_scheme(
                dsn,
                Some(TRANSPORT_SCHEME),
                &[TRANSPORT_SCHEME],
            ));
        }

        let username = AbstractTransportFactory::get_user(dsn)?;
        let password = AbstractTransportFactory::get_password(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let account_id = text(&dsn.get_required_option("account_id")?);
        let application_id = text(&dsn.get_required_option("application_id")?);
        let priority = dsn.get_string_option("priority");
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = BandwidthTransport::new(
            &username,
            &password,
            &from,
            &account_id,
            &application_id,
            priority.as_deref(),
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

impl TransportFactoryInterface for BandwidthTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_bandwidth(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[TRANSPORT_SCHEME])
    }
}
