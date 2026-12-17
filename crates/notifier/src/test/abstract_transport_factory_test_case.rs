//! Port of Symfony\Component\Notifier\Test\AbstractTransportFactoryTestCase.php,
//! IncompleteDsnTestTrait.php and MissingRequiredOptionTestTrait.php: the
//! shared tests of the bridges' transport factories. The data providers
//! stay in each bridge's test; these functions run each test's body.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Test/AbstractTransportFactoryTestCase.php Test/IncompleteDsnTestTrait.php Test/MissingRequiredOptionTestTrait.php

#![expect(
    clippy::panic,
    clippy::missing_panics_doc,
    reason = "test helpers: a panic is a test failure, as PHPUnit's assertions"
)]

use crate::transport::{Dsn, TransportFactoryInterface};

fn dsn(dsn: &str) -> Dsn {
    Dsn::new(dsn).unwrap_or_else(|e| panic!("{dsn}: {}", e.message()))
}

/// `testSupports($expected, $dsn)`.
pub fn supports(factory: &dyn TransportFactoryInterface, expected: bool, dsn_string: &str) {
    assert_eq!(expected, factory.supports(&dsn(dsn_string)), "{dsn_string}");
}

/// `testCreate($expected, $dsn)`.
pub fn create(factory: &dyn TransportFactoryInterface, expected: &str, dsn_string: &str) {
    match factory.create(&dsn(dsn_string)) {
        Ok(transport) => assert_eq!(expected, transport.to_string()),
        Err(error) => panic!("{dsn_string}: {}: {}", error.class_name(), error.message()),
    }
}

fn expect_exception(
    factory: &dyn TransportFactoryInterface,
    class: &str,
    dsn_string: &str,
    message: Option<&str>,
) {
    let Err(error) = factory.create(&dsn(dsn_string)) else {
        panic!("{dsn_string}: expected {class}");
    };
    assert!(
        error.is_a(class),
        "{dsn_string}: {}: {}",
        error.class_name(),
        error.message()
    );
    if let Some(message) = message {
        assert!(
            error.message().contains(message),
            "{:?} does not contain {message:?}",
            error.message()
        );
    }
}

/// `testUnsupportedSchemeException($dsn, $message)`.
pub fn unsupported_scheme_exception(
    factory: &dyn TransportFactoryInterface,
    dsn_string: &str,
    message: Option<&str>,
) {
    expect_exception(
        factory,
        "Symfony\\Component\\Notifier\\Exception\\UnsupportedSchemeException",
        dsn_string,
        message,
    );
}

/// `testIncompleteDsnException($dsn, $message)` of `IncompleteDsnTestTrait`.
pub fn incomplete_dsn_exception(
    factory: &dyn TransportFactoryInterface,
    dsn_string: &str,
    message: Option<&str>,
) {
    expect_exception(
        factory,
        "Symfony\\Component\\Notifier\\Exception\\IncompleteDsnException",
        dsn_string,
        message,
    );
}

/// `testMissingRequiredOptionException($dsn, $message)` of
/// `MissingRequiredOptionTestTrait`.
pub fn missing_required_option_exception(
    factory: &dyn TransportFactoryInterface,
    dsn_string: &str,
    message: Option<&str>,
) {
    expect_exception(
        factory,
        "Symfony\\Component\\Notifier\\Exception\\MissingRequiredOptionException",
        dsn_string,
        message,
    );
}
