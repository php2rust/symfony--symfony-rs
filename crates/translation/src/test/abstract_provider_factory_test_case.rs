//! Port of Symfony\Component\Translation\Test\AbstractProviderFactoryTestCase.php:
//! the shared tests of the provider factories of the translation bridges.
//! The data providers stay in each bridge's test; this trait gives the
//! factory and runs each test's body.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Test/AbstractProviderFactoryTestCase.php

use crate::exception::{Class, Error};
use crate::provider::{Dsn, ProviderFactoryInterface};

/// `abstract class AbstractProviderFactoryTestCase`.
pub trait AbstractProviderFactoryTestCase {
    /// `createFactory()`.
    fn create_factory(&self) -> Box<dyn ProviderFactoryInterface>;

    /// `testSupports($expected, $dsn)`: what the factory says.
    ///
    /// # Errors
    ///
    /// The DSN does not parse.
    fn supports(&self, dsn: &str) -> Result<bool, Error> {
        Ok(self.create_factory().supports(&Dsn::new(dsn)?))
    }

    /// `testCreate($expected, $dsn)`: `(string) $provider` of the provider
    /// the factory creates.
    ///
    /// # Errors
    ///
    /// The DSN does not parse, or what the factory throws.
    fn create(&self, dsn: &str) -> Result<String, Error> {
        let provider = self.create_factory().create(&Dsn::new(dsn)?)?;
        Ok(String::from_utf8_lossy(provider.to_php_string().as_bytes()).into_owned())
    }

    /// `testUnsupportedSchemeException($dsn, $message)`: the
    /// `UnsupportedSchemeException` the factory throws (`None` when it
    /// creates a provider or throws another exception).
    fn unsupported_scheme_exception(&self, dsn: &str) -> Option<Error> {
        create_error(self.create_factory().as_ref(), dsn)
            .filter(|error| *error.class() == Class::UnsupportedScheme)
    }
}

/// What `create(new Dsn($dsn))` throws, `None` when it creates a provider.
pub(crate) fn create_error(factory: &dyn ProviderFactoryInterface, dsn: &str) -> Option<Error> {
    match Dsn::new(dsn) {
        Ok(dsn) => factory.create(&dsn).err(),
        Err(error) => Some(error),
    }
}
