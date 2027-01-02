//! Upstream: symfony/mailer Tests/Transport/FailoverTransportTest.php

use std::sync::{Arc, OnceLock, Weak};

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::transport::{RoundRobinTransport, TransportInterface};
use rstest::rstest;
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_mime::part::Body;
use symfony_mime::raw_message::RawMessage;
use symfony_mime::stream::Stream;

use crate::support::{Behavior, MockTransport, email, failure};

fn raw() -> SharedMessage {
    SharedMessage::from(RawMessage::new(""))
}

fn assert_transports(transport: &RoundRobinTransport, cursor: i64, dead: &[&Arc<MockTransport>]) {
    assert_eq!(cursor, transport.cursor());
    let actual = transport.dead_transports();
    assert_eq!(dead.len(), actual.len());
    for (expected, actual) in dead.iter().zip(&actual) {
        assert!(expected.is(actual));
    }
}

#[test]
fn testSendNoTransports() {
    let error = RoundRobinTransport::failover(Vec::new(), None, None).expect_err("no transport");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
}

#[test]
fn testToString() {
    let t1 = MockTransport::new("t1://local");
    let t2 = MockTransport::new("t2://local");
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], None, None)
        .expect("transport");
    assert_eq!("failover(t1://local t2://local)", t.to_string());
}

#[test]
fn testSendFirstWork() {
    let t1 = MockTransport::new("t1");
    let t2 = MockTransport::new("t2");
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], None, None)
        .expect("transport");
    for _ in 0..3 {
        t.send(&raw(), None).expect("sent");
        assert_transports(&t, 1, &[]);
    }
    assert_eq!((3, 0), (t1.calls(), t2.calls()));
}

#[test]
fn testSendAllDead() {
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::with("t2", vec![failure()]);
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], None, None)
        .expect("transport");

    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("All transports failed."));
    assert_transports(&t, 0, &[&t1, &t2]);
    assert_eq!((1, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDead() {
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::new("t2");
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], None, None)
        .expect("transport");
    for _ in 0..3 {
        t.send(&raw(), None).expect("sent");
        assert_transports(&t, 0, &[&t1]);
    }
    assert_eq!((1, 3), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDeadAndRecoveryWithinRetryPeriod() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let t1 = MockTransport::with("t1", vec![failure(), Behavior::Null]);
    let t2 = MockTransport::with(
        "t2",
        vec![Behavior::Null, Behavior::Null, Behavior::Null, failure()],
    );
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], Some(6), None)
        .expect("transport");
    t.send(&raw(), None).expect("sent"); // t1>fail - t2>sent
    assert_transports(&t, 0, &[&t1]);
    clock.sleep(Seconds::Int(4)).expect("sleep");
    t.send(&raw(), None).expect("sent"); // t2>sent
    assert_transports(&t, 0, &[&t1]);
    clock.sleep(Seconds::Int(4)).expect("sleep");
    t.send(&raw(), None).expect("sent"); // t2>sent
    assert_transports(&t, 0, &[&t1]);
    clock.sleep(Seconds::Int(4)).expect("sleep");
    t.send(&raw(), None).expect("sent"); // t2>fail - t1>sent
    assert_transports(&t, 1, &[&t2]);
    clock.sleep(Seconds::Int(4)).expect("sleep");
    t.send(&raw(), None).expect("sent"); // t1>sent
    assert_transports(&t, 1, &[&t2]);
    assert_eq!(4, t2.calls());
}

#[test]
fn testSendAllDeadWithinRetryPeriod() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let t1 = MockTransport::with("t1", vec![failure()]);
    let t2 = MockTransport::with("t2", vec![Behavior::Null, Behavior::Null, failure()]);
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], Some(40), None)
        .expect("transport");
    t.send(&raw(), None).expect("sent");
    clock.sleep(Seconds::Int(4)).expect("sleep");
    t.send(&raw(), None).expect("sent");
    clock.sleep(Seconds::Int(4)).expect("sleep");
    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("All transports failed."));
    assert_eq!((1, 3), (t1.calls(), t2.calls()));
}

#[test]
fn testSendOneDeadButRecover() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let t1 = MockTransport::with("t1", vec![failure(), Behavior::Null]);
    let t2 = MockTransport::with("t2", vec![Behavior::Null, Behavior::Null, failure()]);
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], Some(1), None)
        .expect("transport");
    t.send(&raw(), None).expect("sent");
    clock.sleep(Seconds::Int(1)).expect("sleep");
    t.send(&raw(), None).expect("sent");
    clock.sleep(Seconds::Int(1)).expect("sleep");
    t.send(&raw(), None).expect("sent");
    assert_eq!(3, t2.calls());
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
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], None, None)
        .expect("transport");
    let error = t
        .send(&SharedMessage::from(RawMessage::new("rejected")), None)
        .expect_err("all transports fail");
    assert_eq!("All transports failed.", error.message());

    t.send(&SharedMessage::from(RawMessage::new("accepted")), None)
        .expect("sent");
    assert_transports(&t, 1, &[]);
    assert_eq!((2, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testSendTriesEachTransportOnceWhenFailuresLastLongerThanTheRetryPeriod() {
    let t1 = slow_failure("t1");
    let t2 = slow_failure("t2");
    let t = RoundRobinTransport::failover(vec![t1.shared(), t2.shared()], Some(0), None)
        .expect("transport");

    let error = t.send(&raw(), None).expect_err("all transports fail");
    assert!(error.is_a("Symfony\\Component\\Mailer\\Exception\\TransportException"));
    assert!(error.message().contains("All transports failed."));
    assert_eq!((1, 1), (t1.calls(), t2.calls()));
}

#[test]
fn testFailoverReplaysNonSeekableEmailBodies() {
    let mut message = email("a@example.com", "b@example.com", "");
    message
        .text(
            Some(Body::Stream(Stream::forward(&b"content\n"[..]))),
            "utf-8",
        )
        .expect("text");
    let read = |message: &SharedMessage| {
        let text = message.lock().to_string().expect("the message");
        assert!(String::from_utf8_lossy(&text).contains("content"));
    };
    let first = MockTransport::inspecting("first", vec![failure()], read);
    let second = MockTransport::inspecting("second", vec![Behavior::Null], read);

    RoundRobinTransport::failover(vec![first.shared(), second.shared()], None, None)
        .expect("transport")
        .send(&SharedMessage::from(message), None)
        .expect("sent");
    assert_eq!((1, 1), (first.calls(), second.calls()));
}

#[rstest]
#[case::testFailoverReplaysAGeneratorAfterTheFirstTransportReadsIt(RawMessage::from_generator(
    ["some ", "content"].into_iter().map(|chunk| chunk.as_bytes().to_vec())
))]
#[case::testFailoverReplaysRawMessageFromPipe(RawMessage::new(Stream::forward(&b"some content"[..])))]
fn testFailoverReplays(#[case] message: RawMessage) {
    let read = |message: &SharedMessage| {
        let text = message.lock().to_iterable().expect("the chunks").concat();
        assert_eq!(b"some content".to_vec(), text);
    };
    let first = MockTransport::inspecting("first", vec![failure()], read);
    let second = MockTransport::inspecting("second", vec![Behavior::Null], read);

    RoundRobinTransport::failover(vec![first.shared(), second.shared()], None, None)
        .expect("transport")
        .send(&SharedMessage::from(message), None)
        .expect("sent");
    assert_eq!((1, 1), (first.calls(), second.calls()));
}

/// The outer message goes to `first` and `second`, and `second` sends a
/// nested message with the same transport before it fails: the clock moves
/// 2 seconds before (`true`) or after the nested message. The calls of both
/// transports.
#[rstest]
#[case::testNestedRecoveryDoesNotRetryTheOuterMessage(true, (2, 2))]
#[case::testNestedSendDoesNotRestartFailoverForTheOuterMessage(false, (1, 2))]
fn testNestedSend(#[case] sleeps_before: bool, #[case] calls: (usize, usize)) {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let group: Arc<OnceLock<Weak<RoundRobinTransport>>> = Arc::default();
    let first = MockTransport::with("first", vec![failure(), Behavior::Null]);
    let in_second = group.clone();
    let second = MockTransport::deciding("second", move |message| {
        if message.lock().to_string().expect("the message") == b"nested" {
            // the recovered first transport sends it in the first case
            return if sleeps_before {
                failure()
            } else {
                Behavior::Null
            };
        }
        let group = in_second
            .get()
            .and_then(Weak::upgrade)
            .expect("the transport");
        if sleeps_before {
            clock.sleep(Seconds::Int(2)).expect("sleep");
        }
        group
            .send(&SharedMessage::from(RawMessage::new("nested")), None)
            .expect("the nested message");
        if !sleeps_before {
            clock.sleep(Seconds::Int(2)).expect("sleep");
        }
        failure()
    });
    let transport = Arc::new(
        RoundRobinTransport::failover(vec![first.shared(), second.shared()], Some(1), None)
            .expect("transport"),
    );
    group.set(Arc::downgrade(&transport)).expect("set one time");

    let error = transport
        .send(&SharedMessage::from(RawMessage::new("outer")), None)
        .expect_err("all transports fail");
    assert!(error.message().contains("All transports failed."));
    assert_eq!(calls, (first.calls(), second.calls()));
}
