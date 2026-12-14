//! Port of Symfony\Component\Mailer\Transport\TransportFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/TransportFactoryInterface.php

use std::sync::Arc;

use crate::exception::Result;
use crate::transport::dsn::Dsn;
use crate::transport::transport_interface::SharedTransport;

/// `interface TransportFactoryInterface`.
pub trait TransportFactoryInterface: Send + Sync {
    /// `create($dsn)`.
    ///
    /// # Errors
    ///
    /// The `UnsupportedSchemeException` and `IncompleteDsnException`.
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport>;

    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool;
}

/// A factory, shared.
pub type SharedTransportFactory = Arc<dyn TransportFactoryInterface>;
