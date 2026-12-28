//! Port of Symfony\Component\Messenger\Tests\EventListener\SendFailedMessageToFailureTransportListenerTest.php.
//!
//! Upstream: symfony/messenger Tests/EventListener/SendFailedMessageToFailureTransportListenerTest.php

use std::sync::Arc;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::container::{ContainerInterface, ServiceMap};
use php2rs_rustfony_messenger::event::{WorkerMessageFailedEvent, WorkerMessageSkipEvent};
use php2rs_rustfony_messenger::event_listener::SendFailedMessageToFailureTransportListener;
use php2rs_rustfony_messenger::exception::thrown;
use php2rs_rustfony_messenger::stamp::{SentToFailureTransportStamp, Stamp};
use php2rs_rustfony_messenger::transport::sender::SenderInterface;

use crate::support::{MockSender, std_class};

/// `new ServiceLocator([$name => fn () => $sender, ...])`.
fn locator(
    senders: &[(&str, &Arc<MockSender>)],
) -> Arc<dyn ContainerInterface<dyn SenderInterface>> {
    let mut map = ServiceMap::default();
    for (name, sender) in senders {
        map.set(*name, Arc::clone(sender) as Arc<dyn SenderInterface>);
    }
    Arc::new(map)
}

fn by_name(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

fn original_receiver_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS)
        .map(|stamp| stamp.get_original_receiver_name().clone())
}

fn failed(envelope: Envelope, receiver_name: &str) -> WorkerMessageFailedEvent {
    WorkerMessageFailedEvent::new(envelope, receiver_name, thrown("Exception", "no!"))
}

#[test]
fn testItSendsToTheFailureTransportWithSenderLocator() {
    let receiver_name = "my_receiver";
    let sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        vec![],
    );

    let mut event = failed(Envelope::new(std_class(), vec![]), "my_receiver");
    listener.on_message_failed(&mut event).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(
        Some(receiver_name.to_owned()),
        original_receiver_name(&sent[0])
    );
}

#[test]
fn testDoNothingOnRetryWithServiceLocator() {
    let sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageToFailureTransportListener::new(locator(&[]), None, vec![]);

    let mut event = failed(Envelope::new(std_class(), vec![]), "my_receiver");
    event.set_for_retry();
    listener.on_message_failed(&mut event).unwrap();

    assert!(sender.sent().is_empty());
}

#[test]
fn testDoNotRedeliverToSelfReferentialFailureTransport() {
    let receiver_name = "my_receiver";
    let sender = Arc::new(MockSender::default());
    // The failure transport for 'my_receiver' is itself: skip to prevent
    // an infinite loop
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        by_name(&[(receiver_name, receiver_name)]),
    );
    let mut event = failed(Envelope::new(std_class(), vec![]), receiver_name);
    listener.on_message_failed(&mut event).unwrap();

    assert!(sender.sent().is_empty());
}

#[test]
fn testItForwardsToChainedFailureTransportWhenDifferentFromReceiver() {
    let receiver_name = "failed";
    let chained_failure_transport_name = "super_failed";
    let sender = Arc::new(MockSender::default());
    // The failure transport for 'failed' is 'super_failed' (different): it
    // should forward
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        by_name(&[(receiver_name, chained_failure_transport_name)]),
    );
    let mut event = failed(Envelope::new(std_class(), vec![]), receiver_name);
    listener.on_message_failed(&mut event).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(
        Some(receiver_name.to_owned()),
        original_receiver_name(&sent[0])
    );
}

#[test]
fn testDoNotRedeliverToFailedWithStampFallback() {
    let receiver_name = "my_receiver";
    let sender = Arc::new(MockSender::default());
    // No $failureTransportsByName: falls back to SentToFailureTransportStamp
    // check
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        vec![],
    );
    let envelope = Envelope::new(
        std_class(),
        vec![Arc::new(SentToFailureTransportStamp::new(receiver_name)) as Stamp],
    );
    let mut event = failed(envelope, receiver_name);
    listener.on_message_failed(&mut event).unwrap();

    assert!(sender.sent().is_empty());
}

#[test]
fn testDoNotRedeliverToFailedWithStampWhenFailureTransportsAreConfigured() {
    let receiver_name = "my_receiver";
    let sender = Arc::new(MockSender::default());
    // Subscribers may add SentToFailureTransportStamp manually to opt out of
    // the failure transport, even when $failureTransportsByName is populated
    // (e.g. several transports share one listener).
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        by_name(&[(receiver_name, "failed")]),
    );
    let envelope = Envelope::new(
        std_class(),
        vec![Arc::new(SentToFailureTransportStamp::new(receiver_name)) as Stamp],
    );
    let mut event = failed(envelope, receiver_name);
    listener.on_message_failed(&mut event).unwrap();

    assert!(sender.sent().is_empty());
}

#[test]
fn testDoNothingIfFailureTransportIsNotDefined() {
    let sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageToFailureTransportListener::new(locator(&[]), None, vec![]);

    let mut event = failed(Envelope::new(std_class(), vec![]), "my_receiver");
    listener.on_message_failed(&mut event).unwrap();

    assert!(sender.sent().is_empty());
}

#[test]
fn testItSendsToTheFailureTransportWithMultipleFailedTransports() {
    let receiver_name = "my_receiver";
    let sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[(receiver_name, &sender)]),
        None,
        vec![],
    );

    let mut event = failed(Envelope::new(std_class(), vec![]), "my_receiver");
    listener.on_message_failed(&mut event).unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(
        Some(receiver_name.to_owned()),
        original_receiver_name(&sent[0])
    );
}

#[test]
fn testSkippedMessageWithoutOriginalTransportGoesBackToTheFailureTransportItWasReceivedFrom() {
    let sender = Arc::new(MockSender::default());
    let chained_sender = Arc::new(MockSender::default());
    let listener = SendFailedMessageToFailureTransportListener::new(
        locator(&[("my_receiver", &sender), ("failed", &chained_sender)]),
        None,
        by_name(&[("my_receiver", "failed"), ("failed", "super_failed")]),
    );

    listener
        .on_message_skip(&mut WorkerMessageSkipEvent::new(
            Envelope::new(std_class(), vec![]),
            "failed",
        ))
        .unwrap();

    let sent = sender.sent();
    assert_eq!(1, sent.len());
    assert_eq!(None, original_receiver_name(&sent[0]));
    assert!(chained_sender.sent().is_empty());
}
