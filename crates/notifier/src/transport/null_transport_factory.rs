//! Port of symfony/notifier Transport/NullTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/NullTransportFactory.php

use std::sync::Arc;

use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use super::abstract_transport_factory::AbstractTransportFactory;
use super::dsn::Dsn;
use super::null_transport::NullTransport;
use super::transport_factory_interface::TransportFactoryInterface;
use super::transport_interface::SharedTransport;
use crate::{Error, Result};

const SCHEMES: [&str; 1] = ["null"];

/// `final class NullTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct NullTransportFactory {
    base: AbstractTransportFactory,
}

impl NullTransportFactory {
    /// `NullTransportFactory::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Transport\\NullTransportFactory";

    /// `new NullTransportFactory($dispatcher, $client)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Self {
        Self {
            base: AbstractTransportFactory::new(dispatcher),
        }
    }

    /// `create($dsn)` as a `NullTransport`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException` for a scheme other than `null`.
    pub fn create_null(&self, dsn: &Dsn) -> Result<NullTransport> {
        if dsn.get_scheme() == "null" {
            return Ok(NullTransport::new(self.base.dispatcher().cloned()));
        }
        Err(Error::unsupported_scheme(dsn, Some("null"), &SCHEMES))
    }
}

impl TransportFactoryInterface for NullTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        Ok(Arc::new(self.create_null(dsn)?))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, &SCHEMES)
    }
}
