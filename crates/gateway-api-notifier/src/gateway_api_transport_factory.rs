//! Port of Symfony\Component\Notifier\Bridge\GatewayApi\GatewayApiTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/gateway-api-notifier GatewayApiTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::GatewayApiTransport;

const SCHEMES: [&str; 1] = ["gatewayapi"];

/// `final class GatewayApiTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct GatewayApiTransportFactory {
    base: AbstractTransportFactory,
}

impl GatewayApiTransportFactory {
    /// `new GatewayApiTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `GatewayApiTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`,
    /// `MissingRequiredOptionException`.
    pub fn create_gateway_api(&self, dsn: &Dsn) -> Result<GatewayApiTransport> {
        if dsn.get_scheme() != "gatewayapi" {
            return Err(Error::unsupported_scheme(dsn, Some("gatewayapi"), &SCHEMES));
        }

        let auth_token = AbstractTransportFactory::get_user(dsn)?;
        let from = text(&dsn.get_required_option("from")?);
        let host = (dsn.get_host() != "default").then(|| dsn.get_host());
        let port = dsn.get_port(None);

        let transport = GatewayApiTransport::new(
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

impl TransportFactoryInterface for GatewayApiTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_gateway_api(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
