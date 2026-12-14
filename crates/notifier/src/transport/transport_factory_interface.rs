//! Port of symfony/notifier Transport/TransportFactoryInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/TransportFactoryInterface.php

use super::dsn::Dsn;
use super::transport_interface::SharedTransport;
use crate::Result;

/// `TransportFactoryInterface`.
pub trait TransportFactoryInterface: std::any::Any + Send + Sync {
    /// `create($dsn)`.
    ///
    /// # Errors
    ///
    /// `UnsupportedSchemeException`, `IncompleteDsnException`, ...
    fn create(&self, dsn: &Dsn) -> Result<SharedTransport>;

    /// `supports($dsn)`.
    fn supports(&self, dsn: &Dsn) -> bool;
}
