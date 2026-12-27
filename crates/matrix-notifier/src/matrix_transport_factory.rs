//! Port of Symfony\Component\Notifier\Bridge\Matrix\MatrixTransportFactory.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/matrix-notifier MatrixTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_notifier::transport::http_support::text;
use symfony_notifier::transport::{
    AbstractTransportFactory, ConfigurableTransport, Dsn, SharedHttpClient, SharedTransport,
    TransportFactoryInterface,
};
use symfony_notifier::{Error, Result};

use crate::MatrixTransport;

const SCHEME: &str = "matrix";

/// `class MatrixTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct MatrixTransportFactory {
    base: AbstractTransportFactory,
}

impl MatrixTransportFactory {
    /// `new MatrixTransportFactory($dispatcher, $client)`.
    #[must_use]
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        client: Option<SharedHttpClient>,
    ) -> Self {
        Self {
            base: AbstractTransportFactory::with_client(dispatcher, client),
        }
    }

    /// `create($dsn)` as a `MatrixTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `MissingRequiredOptionException`.
    pub fn create_matrix(&self, dsn: &Dsn) -> Result<MatrixTransport> {
        if dsn.get_scheme() != SCHEME {
            return Err(Error::unsupported_scheme(dsn, Some(SCHEME), &[SCHEME]));
        }

        let token = text(&dsn.get_required_option("accessToken")?);
        let host = Some(dsn.get_host());
        let port = dsn.get_port(None);
        let ssl = AbstractTransportFactory::get_ssl(dsn).unwrap_or(true);

        let transport = MatrixTransport::new(
            &token,
            ssl,
            self.base.client().cloned(),
            self.base.dispatcher().cloned(),
        )?;
        transport.set_host(host).set_port(port);
        Ok(transport)
    }
}

impl TransportFactoryInterface for MatrixTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_matrix(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &[SCHEME])
    }
}
