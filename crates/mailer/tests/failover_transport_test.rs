//! Upstream: symfony/mailer Tests/Transport/FailoverTransportTest.php

use std::sync::Arc;

use php2rs_rustfony_mailer::SharedMessage;
use php2rs_rustfony_mailer::transport::{RoundRobinTransport, TransportInterface};
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;
use symfony_mime::raw_message::RawMessage;

use crate::support::{Behavior, MockTransport, failure};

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
