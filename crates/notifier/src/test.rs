//! `Symfony\Component\Notifier\Test`: the PHPUnit constraints on the
//! events a `NotificationLoggerListener` logged, and the shared tests of
//! the bridges' transports and factories.
//!
//! Upstream: none

pub mod abstract_transport_factory_test_case;
pub mod constraint;
pub mod dummy_message;
pub mod http;
pub mod messages;
pub mod transport_test_case;

pub use dummy_message::DummyMessage;
