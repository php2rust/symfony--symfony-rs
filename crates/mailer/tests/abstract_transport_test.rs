//! Upstream: symfony/mailer Tests/Transport/AbstractTransportTest.php
//!
//! testNotRenderedTemplatedEmail and testRenderedTemplatedEmail need
//! twig-bridge's `TemplatedEmail`: not ported.

use std::time::Instant;

use symfony_mailer::SharedMessage;
use symfony_mailer::transport::{AbstractTransport, NullTransport, TransportInterface};
use symfony_mime::raw_message::RawMessage;

use crate::support::{FakeTransport, envelope, rejecting_dispatcher};

/// `time() - $start`.
fn elapsed(start: Instant) -> f64 {
    start.elapsed().as_secs_f64()
}

/// `assertEqualsWithDelta($expected, $actual, 1)`.
fn assert_near(expected: f64, actual: f64) {
    assert!(
        (expected - actual).abs() <= 1.0,
        "{actual} is not {expected} (+/- 1)"
    );
}

#[test]
fn testThrottling() {
    let transport = NullTransport::new(None, None);
    transport.base().set_max_per_second(2.0 / 10.0);
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");

    let start = Instant::now();
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(5.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(10.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(15.0, elapsed(start));

    let start = Instant::now();
    transport.base().set_max_per_second(-3.0);
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
    transport.send(&message, Some(&envelope)).expect("sent");
    assert_near(0.0, elapsed(start));
}

#[test]
fn testSendingRawMessages() {
    let transport = NullTransport::new(None, None);
    let error = transport
        .send(
            &SharedMessage::from(RawMessage::new("Some raw email message")),
            None,
        )
        .expect_err("a raw message without an envelope");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\LogicException"));
}

#[test]
fn testRejectMessage() {
    let dispatcher = rejecting_dispatcher();
    let transport = FakeTransport {
        base: AbstractTransport::new(Some(dispatcher), None),
    };
    let message = SharedMessage::from(RawMessage::new(""));
    let envelope = envelope("fabien@example.com", "helene@example.com");
    assert!(
        transport
            .send(&message, Some(&envelope))
            .expect("no error")
            .is_none()
    );
}
