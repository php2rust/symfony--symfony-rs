//! Port of Symfony\Component\Mailer\Test\AbstractTransportFactoryTestCase.php:
//! the shared tests of the transport factories of the mailer bridges.
//! The data providers stay in each bridge's test; this trait gives the
//! factory and runs each test's body.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Test/AbstractTransportFactoryTestCase.php

use std::any::Any;
use std::sync::Arc;

use crate::exception::{Error, Result};
use crate::transport::{Dsn, TransportFactoryInterface, TransportInterface};

/// `AbstractTransportFactoryTestCase::USER`.
pub const USER: &str = "u$er";

/// `AbstractTransportFactoryTestCase::PASSWORD`.
pub const PASSWORD: &str = "pa$s";

const UNSUPPORTED_SCHEME: &str =
    "Symfony\\Component\\Mailer\\Exception\\UnsupportedSchemeException";

/// `abstract class AbstractTransportFactoryTestCase`.
pub trait AbstractTransportFactoryTestCase {
    /// `getFactory()`.
    fn get_factory(&self) -> Box<dyn TransportFactoryInterface>;

    /// `testSupports($dsn, $supports)`: what the factory says.
    fn supports(&self, dsn: &Dsn) -> bool {
        self.get_factory().supports(dsn)
    }

    /// `testCreate($dsn, $transport)`: the transport the factory creates,
    /// as `T` (`None` when it is another class). The test compares it with
    /// the expected transport (`assertEquals`).
    ///
    /// # Errors
    ///
    /// What the factory throws.
    fn create<T: TransportInterface>(&self, dsn: &Dsn) -> Result<Option<Arc<T>>>
    where
        Self: Sized,
    {
        let transport: Arc<dyn Any + Send + Sync> = self.get_factory().create(dsn)?;
        Ok(transport.downcast::<T>().ok())
    }

    /// `testUnsupportedSchemeException($dsn, $message)`: the
    /// `UnsupportedSchemeException` the factory throws (`None` when it
    /// creates a transport or throws another exception).
    fn unsupported_scheme_exception(&self, dsn: &Dsn) -> Option<Error> {
        self.get_factory()
            .create(dsn)
            .err()
            .filter(|error| error.is_a(UNSUPPORTED_SCHEME))
    }
}

/// `new Dsn($scheme, $host, $user, $password, $port, $options)`.
#[must_use]
pub fn dsn(
    scheme: &str,
    host: &str,
    user: Option<&str>,
    password: Option<&str>,
    port: Option<i64>,
    options: &[(&str, &str)],
) -> Dsn {
    let mut array = php2rs_compatibility_tools::value::PhpArray::new();
    for (key, value) in options {
        array.insert(*key, php2rs_compatibility_tools::value::Value::from(*value));
    }
    Dsn::new(
        scheme,
        host,
        user.map(str::to_owned),
        password.map(str::to_owned),
        port,
        array,
    )
}
