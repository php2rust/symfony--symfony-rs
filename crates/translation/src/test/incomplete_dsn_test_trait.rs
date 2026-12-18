//! Port of Symfony\Component\Translation\Test\IncompleteDsnTestTrait.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation Test/IncompleteDsnTestTrait.php

use super::abstract_provider_factory_test_case::create_error;
use crate::exception::{Class, Error};
use crate::test::AbstractProviderFactoryTestCase;

/// `trait IncompleteDsnTestTrait`.
pub trait IncompleteDsnTestTrait: AbstractProviderFactoryTestCase {
    /// `testIncompleteDsnException($dsn, $message)`: the
    /// `IncompleteDsnException` (or subclass) the factory throws (`None`
    /// when it creates a provider or throws another exception).
    fn incomplete_dsn_exception(&self, dsn: &str) -> Option<Error> {
        create_error(self.create_factory().as_ref(), dsn).filter(|error| {
            matches!(
                error.class(),
                Class::IncompleteDsn | Class::MissingRequiredOption
            )
        })
    }
}

impl<T: AbstractProviderFactoryTestCase> IncompleteDsnTestTrait for T {}
