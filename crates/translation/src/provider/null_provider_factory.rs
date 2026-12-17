//! Port of Symfony\Component\Translation\Provider\NullProviderFactory.php:
//! the factory of the `null://` provider.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Provider/NullProviderFactory.php

use std::sync::Arc;

use super::{
    AbstractProviderFactory, Dsn, NullProvider, ProviderFactoryInterface, ProviderInterface,
    unsupported_scheme_exception,
};
use crate::exception::Error;

/// `NullProviderFactory`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NullProviderFactory;

impl AbstractProviderFactory for NullProviderFactory {
    fn get_supported_schemes(&self) -> Vec<&str> {
        vec!["null"]
    }
}

impl ProviderFactoryInterface for NullProviderFactory {
    fn create(&self, dsn: &Dsn) -> Result<Arc<dyn ProviderInterface>, Error> {
        if dsn.get_scheme().as_bytes() == b"null" {
            return Ok(Arc::new(NullProvider));
        }
        Err(unsupported_scheme_exception(
            dsn,
            Some("null"),
            &self.get_supported_schemes(),
        ))
    }

    fn supports(&self, dsn: &Dsn) -> bool {
        AbstractProviderFactory::supports(self, dsn)
    }
}
