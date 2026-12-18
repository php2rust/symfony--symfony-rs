//! Port of Symfony\Component\Mailer\Test\IncompleteDsnTestTrait.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Test/IncompleteDsnTestTrait.php

use crate::exception::Error;
use crate::test::AbstractTransportFactoryTestCase;
use crate::transport::Dsn;

const INCOMPLETE_DSN: &str = "Symfony\\Component\\Mailer\\Exception\\IncompleteDsnException";

/// `trait IncompleteDsnTestTrait`.
pub trait IncompleteDsnTestTrait: AbstractTransportFactoryTestCase {
    /// `testIncompleteDsnException($dsn)`: the `IncompleteDsnException`
    /// the factory throws (`None` when it creates a transport or throws
    /// another exception).
    fn incomplete_dsn_exception(&self, dsn: &Dsn) -> Option<Error> {
        self.get_factory()
            .create(dsn)
            .err()
            .filter(|error| error.is_a(INCOMPLETE_DSN))
    }
}

impl<T: AbstractTransportFactoryTestCase> IncompleteDsnTestTrait for T {}
