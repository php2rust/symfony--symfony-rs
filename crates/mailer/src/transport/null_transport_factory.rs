//! Port of Symfony\Component\Mailer\Transport\NullTransportFactory.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/NullTransportFactory.php

use std::sync::Arc;

use crate::exception::{Error, Result};
use crate::transport::abstract_transport_factory::AbstractTransportFactory;
use crate::transport::dsn::Dsn;
use crate::transport::null_transport::NullTransport;
use crate::transport::transport_factory_interface::TransportFactoryInterface;
use crate::transport::transport_interface::SharedTransport;

const SCHEMES: &[&str] = &["null"];

/// `final class NullTransportFactory extends AbstractTransportFactory`.
#[derive(Debug, Clone, Default)]
pub struct NullTransportFactory {
    base: AbstractTransportFactory,
}

impl NullTransportFactory {
    /// `new NullTransportFactory($dispatcher, $client, $logger)`.
    pub fn new(base: AbstractTransportFactory) -> Self {
        Self { base }
    }
}

impl TransportFactoryInterface for NullTransportFactory {
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport> {
        if dsn.get_scheme() == "null" {
            return Ok(Arc::new(NullTransport::new(
                self.base.dispatcher.clone(),
                self.base.logger.clone(),
            )));
        }
        Err(Error::unsupported_scheme(dsn, Some("null"), SCHEMES))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractTransportFactory::supports(dsn, SCHEMES)
    }
}
