//! `Symfony\Component\Mailer\Test`: the PHPUnit constraints on the
//! events a `MessageLoggerListener` logged.
//!
//! Upstream: none

pub mod abstract_transport_factory_test_case;
#[cfg(feature = "http-client")]
pub mod api;
pub mod constraint;
pub mod incomplete_dsn_test_trait;

pub use abstract_transport_factory_test_case::{
    AbstractTransportFactoryTestCase, PASSWORD, USER, dsn,
};
pub use incomplete_dsn_test_trait::IncompleteDsnTestTrait;
