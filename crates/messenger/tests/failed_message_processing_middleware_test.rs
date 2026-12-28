//! Upstream: symfony/messenger Tests/Middleware/FailedMessageProcessingMiddlewareTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::middleware::{
    FailedMessageProcessingMiddleware, MiddlewareInterface as _,
};
use php2rs_rustfony_messenger::stamp::{ReceivedStamp, SentToFailureTransportStamp, Stamp};
use rstest::rstest;

use crate::support::{dummy_message, get_stack_mock};

/// The transport that a message which failed on `orders`, with the given
/// other stamps, is received from.
fn received_from(
    failure_transport_names: Option<&[&str]>,
    received: Option<&str>,
) -> Option<String> {
    let mut stamps: Vec<Stamp> = vec![Arc::new(SentToFailureTransportStamp::new("orders"))];
    if let Some(transport) = received {
        stamps.push(Arc::new(ReceivedStamp::new(transport)));
    }
    let failure_transport_names =
        failure_transport_names.map(|names| names.iter().map(|&name| name.to_owned()).collect());
    let (stack, next) = get_stack_mock(true);

    let envelope = FailedMessageProcessingMiddleware::new(failure_transport_names)
        .handle(Envelope::new(dummy_message("Hey"), stamps), &*stack)
        .unwrap();

    assert_eq!(
        1,
        next.unwrap()
            .calls
            .load(std::sync::atomic::Ordering::SeqCst)
    );
    envelope
        .last_of::<ReceivedStamp>(ReceivedStamp::CLASS)
        .map(|stamp| stamp.get_transport_name().to_owned())
}

#[rstest]
#[case(None)]
#[case(Some(&["failed"][..]))]
fn testAMessageRetriedFromAFailureTransportIsReceivedFromTheTransportItFailedOn(
    #[case] failure_transport_names: Option<&[&str]>,
) {
    assert_eq!(
        Some("orders".to_owned()),
        received_from(failure_transport_names, Some("failed"))
    );
}

#[test]
fn testTheTransportItFailedOnIsTrustedOnlyFromAFailureTransport() {
    assert_eq!(
        Some("invoices".to_owned()),
        received_from(Some(&["failed"]), Some("invoices"))
    );
}

#[test]
fn testTheTransportItFailedOnIsTrustedFromAnyTransportWithoutTheNamesOfTheFailureTransports() {
    assert_eq!(
        Some("orders".to_owned()),
        received_from(None, Some("invoices"))
    );
}

#[test]
fn testADispatchedMessageIsNotMarkedAsReceived() {
    assert_eq!(None, received_from(Some(&["failed"]), None));
}
