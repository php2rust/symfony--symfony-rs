//! Upstream: symfony/mailer Tests/Transport/RoundRobinTransportTest.php

use std::sync::{Arc, OnceLock, Weak};

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::transport::{RoundRobinTransport, TransportInterface};
use psr_log::{ContextValue, LogLevel};
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_mime::Message;
use symfony_mime::header::{HeaderBody, Headers};
use symfony_mime::raw_message::RawMessage;

use crate::smtp::dummy_stream::DummyStream;
use crate::support::{
    Behavior, MockTransport, RecordingLogger, envelope, failure, interactive_sendmail, smtp,
};

fn raw() -> SharedMessage {
    SharedMessage::from(RawMessage::new(""))
}

/// `assertTransports()`: the cursor (`None` = any) and the dead
/// transports; gives the cursor.
fn assert_transports(
    transport: &RoundRobinTransport,
    cursor: Option<i64>,
    dead: &[&Arc<MockTransport>],
) -> i64 {
    if let Some(cursor) = cursor {
        assert_eq!(cursor, transport.cursor());
    }
    let actual = transport.dead_transports();
    assert_eq!(dead.len(), actual.len());
    for (expected, actual) in dead.iter().zip(&actual) {
        assert!(expected.is(actual));
    }
    transport.cursor()
}

#[test]
fn testSendNoTransports() {
    let error = RoundRobinTransport::new(Vec::new(), None, None).expect_err("no transport");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
}

#[test]
fn testToString() {
    let t1 = MockTransport::new("t1://local");
    let t2 = MockTransport::new("t2://local");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    assert_eq!("roundrobin(t1://local t2://local)", t.to_string());
}

#[test]
fn testSendAlternate() {
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::new("t2");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    t.send(&raw(), None).expect("sent");
    let cursor = assert_transports(&t, None, &[]);
    t.send(&raw(), None).expect("sent");
    let cursor = assert_transports(&t, Some(i64::from(cursor == 0)), &[]);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(i64::from(cursor == 0)), &[]);
    assert!(t1.calls() >= 1 && t2.calls() >= 1);
}

#[test]
fn testSendAllDead() {
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::with("t2", vec![failure()]);
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    t.set_cursor(0);

    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("All transports failed."));
    assert_transports(&t, Some(0), &[&t1, &t2]);
    assert_eq!((1, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDead() {
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::new("t2");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    t.set_cursor(0);
    for _ in 0..3 {
        t.send(&raw(), None).expect("sent");
        assert_transports(&t, Some(0), &[&t1]);
    }
    assert_eq!((1, 3), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDeadAndRecoveryNotWithinRetryPeriod() {
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::with("t2", vec![failure()]);
    let t = RoundRobinTransport::new(vec![t1.shared(), t2.shared()], Some(60), None)
        .expect("transport");
    t.set_cursor(0);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[]);
    for _ in 0..3 {
        t.send(&raw(), None).expect("sent");
        assert_transports(&t, Some(1), &[&t2]);
    }
    assert_eq!((4, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDeadAndRecoveryWithinRetryPeriod() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::with("t2", vec![failure(), Behavior::Null]);
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], Some(3), None).expect("transport");
    t.set_cursor(0);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[]);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[&t2]);
    clock.sleep(Seconds::Int(5)).expect("sleep");
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(0), &[]);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[]);
    assert_eq!((3, 2), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDeadMessageAlterationsDoNotPersist() {
    let t1 = MockTransport::inspecting("t1", vec![failure()], |message| {
        message
            .with_headers_mut(|headers| {
                headers
                    .add_text_header("X-Transport-1", "value")
                    .map(|_| ())
            })
            .expect("a message has headers")
            .expect("header");
    });
    let t2 = MockTransport::new("t2");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    t.set_cursor(0);
    let mut headers = Headers::default();
    headers
        .add_text_header("X-Shared", "value")
        .expect("header");
    let message = SharedMessage::from(Message::new(Some(headers), None));
    t.send(&message, None).expect("sent");
    let shared = message
        .with_headers(|headers| headers.get_header_body("X-Shared"))
        .flatten();
    assert!(matches!(shared, Some(HeaderBody::Text(text)) if text == b"value"));
    assert_eq!(
        Some(false),
        message.with_headers(|headers| headers.has("X-Transport-1"))
    );
    assert_eq!((1, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testLoggerReceivesExceptions() {
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::with("t2", vec![failure()]);
    let log = Arc::new(RecordingLogger::default());
    let t = RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, Some(log.clone()))
        .expect("transport");
    t.set_cursor(0);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[]);
    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[&t2]);
    assert_eq!((2, 1), (t1.calls(), t2.calls()));

    let records = log.records();
    assert_eq!(1, records.len());
    let (level, message, context) = &records[0];
    assert_eq!(
        (LogLevel::Error, "Transport \"t2\" failed."),
        (*level, message.as_str())
    );
    // ['exception' => $ex]: the exception the transport threw
    assert_eq!(1, context.len());
    assert_eq!("exception", context[0].0);
    let ContextValue::Exception(exception) = &context[0].1 else {
        panic!("the context holds the exception");
    };
    let exception = exception
        .downcast_ref::<php2rs_rustfony_mailer::Error>()
        .expect("the mailer exception");
    assert!(exception.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert_eq!("", exception.message());
}

#[test]
fn testFailureDebugInformation() {
    let mut e1 = php2rs_rustfony_mailer::Error::transport("");
    e1.append_debug("Debug message 1");
    let t1 = MockTransport::with("t1", vec![Behavior::Throw(e1)]);
    let mut e2 = php2rs_rustfony_mailer::Error::transport("");
    e2.append_debug("Debug message 2");
    let t2 = MockTransport::with("t2", vec![Behavior::Throw(e2)]);
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");

    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_transport_exception());
    assert!(error.debug().contains("Transport \"t1\": Debug message 1"));
    assert!(error.debug().contains("Transport \"t2\": Debug message 2"));
}

#[test]
fn testStopStopsTheTransportsThatHoldAConnection() {
    let stream = DummyStream::default();
    let nested_stream = DummyStream::default();
    let sendmail_stream = DummyStream::default();
    let nested =
        RoundRobinTransport::failover(vec![smtp(&nested_stream)], None, None).expect("transport");
    let transport = RoundRobinTransport::new(
        vec![
            smtp(&stream),
            Arc::new(nested),
            Arc::new(interactive_sendmail(&sendmail_stream)),
            MockTransport::new("t").shared(),
        ],
        None,
        None,
    )
    .expect("transport");
    let envelope = envelope("sender@example.org", "recipient@example.org");
    let message = SharedMessage::from(RawMessage::new("Message"));
    let streams = [&stream, &nested_stream, &sendmail_stream];

    for _ in 0..4 {
        transport.send(&message, Some(&envelope)).expect("sent");
    }
    assert!(streams.iter().all(|stream| !stream.is_closed()));

    transport.stop().expect("stopped");

    assert!(streams.iter().all(|stream| stream.is_closed()));

    for _ in 0..4 {
        transport.send(&message, Some(&envelope)).expect("sent");
    }
    assert!(streams.iter().all(|stream| !stream.is_closed()));
}

/// Fails for the message `rejected`.
fn rejecting(name: &str) -> Arc<MockTransport> {
    MockTransport::deciding(name, |message| {
        let text = message.lock().to_string().expect("the message");
        if text == b"rejected" {
            failure()
        } else {
            Behavior::Null
        }
    })
}

/// Fails after more than the retry period.
fn slow_failure(name: &str) -> Arc<MockTransport> {
    MockTransport::deciding(name, |_| {
        std::thread::sleep(std::time::Duration::from_millis(1));
        failure()
    })
}

#[test]
fn testSendAfterAllTransportsFailed() {
    let t1 = rejecting("t1");
    let t2 = rejecting("t2");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], None, None).expect("transport");
    t.set_cursor(0);

    let error = t
        .send(&SharedMessage::from(RawMessage::new("rejected")), None)
        .expect_err("all transports fail");
    assert_eq!("All transports failed.", error.message());

    t.send(&SharedMessage::from(RawMessage::new("accepted")), None)
        .expect("sent");
    assert_transports(&t, Some(1), &[]);
    assert_eq!((2, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testSendTriesEachTransportOnceWhenFailuresLastLongerThanTheRetryPeriod() {
    let t1 = slow_failure("t1");
    let t2 = slow_failure("t2");
    let t =
        RoundRobinTransport::new(vec![t1.shared(), t2.shared()], Some(0), None).expect("transport");

    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("All transports failed."));
    assert_eq!((1, 1), (t1.calls(), t2.calls()));
}

/// `microtime(true)`.
fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("a time after 1970")
        .as_secs_f64()
}

#[test]
fn testSendKeepsSkippingDeadTransportsWhenAnotherOneCanBeRetried() {
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::new("t2");
    let t = RoundRobinTransport::new(vec![t1.shared(), t2.shared()], Some(60), None)
        .expect("transport");
    t.set_cursor(1);
    t.set_dead_transport(0, now() - 70.0);
    t.set_dead_transport(1, now() - 10.0);

    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(1), &[&t2]);
    assert_eq!((1, 0), (t1.calls(), t2.calls()));
}

#[test]
fn testSendRetriesADeadTransportWhenItsRetryPeriodEndsWhileTheOthersFail() {
    let group: Arc<OnceLock<Weak<RoundRobinTransport>>> = Arc::default();
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::new("t2");
    let in_t3 = group.clone();
    let t3 = MockTransport::inspecting("t3", vec![failure()], move |_| {
        // the retry period of $t2 ends
        let group = in_t3.get().and_then(Weak::upgrade).expect("the transport");
        group.set_dead_transport(1, 0.0);
    });
    let t = Arc::new(
        RoundRobinTransport::new(vec![t1.shared(), t2.shared(), t3.shared()], Some(0), None)
            .expect("transport"),
    );
    group.set(Arc::downgrade(&t)).expect("set one time");
    t.set_cursor(0);
    t.set_dead_transport(1, f64::INFINITY);

    t.send(&raw(), None).expect("sent");
    assert_transports(&t, Some(2), &[&t1, &t3]);
    assert_eq!((1, 1, 1), (t1.calls(), t2.calls(), t3.calls()));
}
