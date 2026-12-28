//! Upstream: symfony/mailer Tests/EventListener/MessengerTransportListenerTest.php

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::event_listener::MessengerTransportListener;
use symfony_messenger::stamp::{TransportNamesStamp, stamp_as};
use symfony_mime::Message;
use symfony_mime::header::Headers;

use crate::support::envelope;

fn event(transport_header: Option<&str>) -> (SharedMessage, MessageEvent) {
    let mut headers = Headers::default();
    if let Some(value) = transport_header {
        headers
            .add_text_header("X-Bus-Transport", value)
            .expect("header");
    }
    let message = SharedMessage::from(Message::new(Some(headers), None));
    let event = MessageEvent::new(
        message.clone(),
        envelope("sender@example.com", "recipient@example.com"),
        "smtp",
        true,
    );
    (message, event)
}

/// The transport names of the only stamp.
fn transport_names(event: &MessageEvent) -> Vec<String> {
    let stamps = event.get_stamps().expect("queued");
    assert_eq!(1, stamps.len());
    stamp_as::<TransportNamesStamp>(&stamps[0])
        .expect("a TransportNamesStamp")
        .get_transport_names()
        .clone()
}

#[test]
fn testNoMessengerTransportStampsByDefault() {
    let (_, mut event) = event(None);
    MessengerTransportListener::on_message(&mut event).expect("listener");
    assert!(event.get_stamps().expect("queued").is_empty());
}

#[test]
fn testMessengerTransportStampViaHeader() {
    let (message, mut event) = event(Some("async"));
    MessengerTransportListener::on_message(&mut event).expect("listener");
    assert_eq!(vec!["async".to_owned()], transport_names(&event));
    assert_eq!(
        Some(false),
        message.with_headers(|h| h.has("X-Bus-Transport"))
    );
}

#[test]
fn testMessengerTransportStampsViaHeader() {
    let name = "söme_very_long_and_weïrd transport name-for-messenger!";
    let (message, mut event) = event(Some(&format!(" async , async1,{name}")));
    MessengerTransportListener::on_message(&mut event).expect("listener");
    assert_eq!(
        vec!["async".to_owned(), "async1".to_owned(), name.to_owned()],
        transport_names(&event)
    );
    assert_eq!(
        Some(false),
        message.with_headers(|h| h.has("X-Bus-Transport"))
    );
}

#[test]
fn testMessengerTransportHeaderIsRemovedBeforeSending() {
    let (message, _) = event(Some("async"));
    let mut event = MessageEvent::new(
        message.clone(),
        envelope("sender@example.com", "recipient@example.com"),
        "smtp",
        false,
    );
    MessengerTransportListener::on_message(&mut event).expect("listener");
    assert_eq!(
        Some(false),
        message.with_headers(|h| h.has("X-Bus-Transport"))
    );
}
