//! Upstream: symfony/messenger Tests/Message/RedispatchMessageTest.php

use php2rs_compatibility_tools::value::{Object, PhpObject};
use php2rs_rustfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use rstest::rstest;

use crate::support::{DUMMY_MESSAGE, dummy_message, enveloped};

/// `(string) new RedispatchMessage($message, $transportNames)`.
fn to_string(message: Object, transport_names: TransportNames) -> String {
    let message = RedispatchMessage::new(message, transport_names);
    message
        .to_php_string()
        .expect("a \\Stringable")
        .to_string_lossy()
        .into_owned()
}

fn one(name: &str) -> TransportNames {
    TransportNames::Name(name.to_owned())
}

#[rstest]
#[case::no_transport(TransportNames::List(vec![]), "")]
#[case::empty_transport(one(""), "")]
#[case::one_transport(one("async"), " via async")]
#[case::several_transports(
    TransportNames::List(vec!["async".to_owned(), "failed".to_owned()]),
    " via async, failed"
)]
fn testToString(#[case] transport_names: TransportNames, #[case] expected: &str) {
    assert_eq!(
        format!("{DUMMY_MESSAGE}{expected}"),
        to_string(dummy_message("dummy"), transport_names)
    );
}

#[test]
fn testToStringOfAnEnvelope() {
    assert_eq!(
        format!("{DUMMY_MESSAGE} via async"),
        to_string(enveloped(dummy_message("dummy"), vec![]), one("async"))
    );
}
