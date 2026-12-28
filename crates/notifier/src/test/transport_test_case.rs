//! Port of Symfony\Component\Notifier\Test\TransportTestCase.php: the
//! shared tests of the bridges' transports. The data providers stay in
//! each bridge's test; these functions run each test's body.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Test/TransportTestCase.php

#![expect(
    clippy::panic,
    clippy::missing_panics_doc,
    reason = "test helpers: a panic is a test failure, as PHPUnit's assertions"
)]

use php2rs_compatibility_tools::regex::Pcre;

use crate::message::SharedMessage;
use crate::transport::{ConfigurableTransport, TransportInterface};

/// `TransportTestCase::CUSTOM_HOST`.
pub const CUSTOM_HOST: &str = "host.test";

/// `TransportTestCase::CUSTOM_PORT`.
pub const CUSTOM_PORT: i64 = 42;

const UNSUPPORTED_MESSAGE_TYPE: &str =
    "Symfony\\Component\\Notifier\\Exception\\UnsupportedMessageTypeException";

/// `testToString($expected, $transport)`.
pub fn to_string(expected: &str, transport: &dyn TransportInterface) {
    assert_eq!(expected, transport.to_string());
}

/// `testSupportedMessages($message, $transport)`.
pub fn supported_messages(message: &SharedMessage, transport: &dyn TransportInterface) {
    assert!(transport.supports(&**message));
}

/// `testUnsupportedMessages($message, $transport)`.
pub fn unsupported_messages(message: &SharedMessage, transport: &dyn TransportInterface) {
    assert!(!transport.supports(&**message));
}

/// `testUnsupportedMessagesTrowUnsupportedMessageTypeExceptionWhenSend()`.
pub fn unsupported_messages_throw(message: &SharedMessage, transport: &dyn TransportInterface) {
    match transport.send(message) {
        Ok(_) => panic!("expected {UNSUPPORTED_MESSAGE_TYPE}"),
        Err(error) => assert!(
            error.is_a(UNSUPPORTED_MESSAGE_TYPE),
            "{}: {}",
            error.class_name(),
            error.message()
        ),
    }
}

fn assert_matches(pattern: &str, subject: &str) {
    let regex = Pcre::new(pattern.as_bytes()).unwrap_or_else(|e| panic!("{pattern}: {e}"));
    assert!(
        regex.is_match(subject.as_bytes()).unwrap_or(false),
        "{subject} does not match {pattern}"
    );
}

/// `testCanSetCustomHost()`.
pub fn can_set_custom_host<T: ConfigurableTransport>(transport: &T) {
    transport.set_host(Some(CUSTOM_HOST));
    assert_matches(
        &format!("/^.*\\:\\/\\/({CUSTOM_HOST}|.*\\@{CUSTOM_HOST})/"),
        &transport.to_string(),
    );
}

/// `testCanSetCustomPort()`.
pub fn can_set_custom_port<T: ConfigurableTransport>(transport: &T) {
    transport.set_port(Some(CUSTOM_PORT));
    assert_matches(
        &format!("/^.*\\:\\/\\/.*(\\@.*)?\\:{CUSTOM_PORT}((\\?.*|\\/.*))?$/"),
        &transport.to_string(),
    );
}

/// `testCanSetCustomHostAndPort()`.
pub fn can_set_custom_host_and_port<T: ConfigurableTransport>(transport: &T) {
    transport.set_host(Some(CUSTOM_HOST));
    transport.set_port(Some(CUSTOM_PORT));
    assert_matches(
        &format!("/^.*\\:\\/\\/({CUSTOM_HOST}|.*\\@{CUSTOM_HOST})\\:{CUSTOM_PORT}/"),
        &transport.to_string(),
    );
}
