//! Port of `Tests/Server/TraceableTransportTest.php`.
//!
//! Upstream: symfony/webhook Tests/Server/TraceableTransportTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use php2rs_rustfony_webhook::Subscriber;
use php2rs_rustfony_webhook::messenger::SendWebhookMessage;
use php2rs_rustfony_webhook::server::{TraceableTransport, TransportInterface};
use symfony_remote_event::RemoteEvent;

/// `class RecordingTransport`: records what it sends, or fails.
#[derive(Default)]
struct RecordingTransport {
    failure: Option<&'static str>,
    sent: Mutex<Vec<(Subscriber, RemoteEvent)>>,
}

impl TransportInterface for RecordingTransport {
    fn send(
        &self,
        subscriber: &Subscriber,
        event: &RemoteEvent,
    ) -> php2rs_rustfony_webhook::Result<()> {
        if let Some(message) = self.failure {
            return Err(Thrown::new("RuntimeException", message, 0).into());
        }

        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((subscriber.clone(), event.clone()));
        Ok(())
    }
}

fn subscriber() -> Subscriber {
    Subscriber::new("https://example.com/webhook", "s3cr3t").expect("a subscriber")
}

#[test]
fn test_sent_webhooks_are_recorded() {
    let inner = Arc::new(RecordingTransport::default());
    let transport = TraceableTransport::new(Arc::clone(&inner) as Arc<dyn TransportInterface>);
    let mut payload = PhpArray::new();
    payload.insert("order", Value::Int(42));
    let event = RemoteEvent::new("order.paid", "order-42", payload);

    transport.send(&subscriber(), &event).expect("sent");

    assert_eq!(
        vec![SendWebhookMessage::new(subscriber(), event.clone())],
        transport.get_sent_webhooks()
    );
    assert_eq!(
        vec![(subscriber(), event)],
        *inner.sent.lock().unwrap_or_else(PoisonError::into_inner)
    );
}

#[test]
fn test_webhooks_the_inner_transport_fails_to_send_are_recorded() {
    let transport = TraceableTransport::new(Arc::new(RecordingTransport {
        failure: Some("Connection refused."),
        ..RecordingTransport::default()
    }));

    let error = transport
        .send(
            &subscriber(),
            &RemoteEvent::new("order.paid", "order-42", PhpArray::new()),
        )
        .expect_err("the failure of the inner transport");
    assert_eq!("Connection refused.", error.message());

    assert_eq!(1, transport.get_sent_webhooks().len());
}

#[test]
fn test_reset_forgets_the_sent_webhooks() {
    let transport = TraceableTransport::new(Arc::new(RecordingTransport::default()));
    transport
        .send(
            &subscriber(),
            &RemoteEvent::new("order.paid", "order-42", PhpArray::new()),
        )
        .expect("sent");

    transport.reset();

    assert_eq!(transport.get_sent_webhooks().len(), 0);
}
