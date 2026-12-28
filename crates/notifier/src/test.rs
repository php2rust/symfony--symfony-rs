//! `Symfony\Component\Notifier\Test`: the PHPUnit constraints on the
//! events a `NotificationLoggerListener` logged, and the shared tests of
//! the bridges' transports and factories.
//!
//! Upstream: none

pub mod abstract_transport_factory_test_case;
pub mod constraint;
#[cfg(feature = "mailer")]
pub mod dummy_mailer;
pub mod dummy_message;
pub mod http;
pub mod messages;
pub mod test_options;
pub mod transport_test_case;

#[cfg(feature = "mailer")]
pub use dummy_mailer::DummyMailer;
pub use dummy_message::DummyMessage;
pub use test_options::TestOptions;

/// `assertSame($expected, $actual)` of two PHP arrays.
///
/// # Panics
///
/// When they are not identical.
pub fn assert_same_array(
    expected: php2rs_compatibility_tools::value::PhpArray,
    actual: php2rs_compatibility_tools::value::PhpArray,
) {
    let (expected, actual) = (
        php2rs_compatibility_tools::value::Value::Array(expected),
        php2rs_compatibility_tools::value::Value::Array(actual),
    );
    assert!(expected.identical(&actual), "{expected:?} !== {actual:?}");
}
