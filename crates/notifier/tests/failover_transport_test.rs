//! Upstream: symfony/notifier Tests/Transport/FailoverTransportTest.php

use php2rs_rustfony_notifier::transport::{TransportInterface, failover_transport};
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;

use crate::support::{DummyMessage, MockTransport, Send};

#[test]
fn testSendNoTransports() {
    let error = failover_transport(Vec::new(), None).expect_err("LogicException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}

#[test]
fn testToString() {
    let t1 = MockTransport::new("t1://local", true, vec![]);
    let t2 = MockTransport::new("t2://local", true, vec![]);

    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    assert_eq!("t1://local || t2://local", t.to_string());
    assert_eq!((1, 1), (t1.to_string_calls(), t2.to_string_calls()));
}

#[test]
fn testSendMessageNotSupportedByAnyTransport() {
    // createStub(): supports() answers false.
    let t1 = MockTransport::new("", false, vec![]);
    let t2 = MockTransport::new("", false, vec![]);
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    let error = t.send(&DummyMessage::shared()).expect_err("LogicException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\LogicException"));
}

#[test]
fn testSendFirstWork() {
    let message = DummyMessage::shared();
    let t1 = MockTransport::new("t1", true, vec![Send::Sent("test")]);
    let t2 = MockTransport::new("t2", true, vec![]);
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    t.send(&message).expect("sent");
    t.send(&message).expect("sent");
    t.send(&message).expect("sent");

    assert_eq!((3, 0), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testSendAllDead() {
    let message = DummyMessage::shared();
    let t1 = MockTransport::new("t1", true, vec![Send::Throw]);
    let t2 = MockTransport::new("t2", true, vec![Send::Throw]);
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    let error = t.send(&message).expect_err("RuntimeException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\RuntimeException"));
    assert_eq!("All transports failed.", error.message());
    assert_eq!((1, 1), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testSendOneDead() {
    let message = DummyMessage::shared();
    let t1 = MockTransport::new("t1", true, vec![Send::Throw]);
    let t2 = MockTransport::new("t2", true, vec![Send::Sent("test")]);
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    t.send(&message).expect("sent");

    assert_eq!((1, 1), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testSendAllDeadWithinRetryPeriod() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let message = DummyMessage::shared();
    let t1 = MockTransport::new("t1", true, vec![Send::Throw]);
    let t2 = MockTransport::new(
        "t2",
        true,
        vec![Send::Sent("t2"), Send::Sent("t2"), Send::Throw],
    );
    let t = failover_transport(vec![t1.shared(), t2.shared()], Some(40)).expect("transport");

    t.send(&message).expect("sent");
    clock.sleep(Seconds::from(4.0)).expect("slept");
    t.send(&message).expect("sent");
    clock.sleep(Seconds::from(4.0)).expect("slept");

    let error = t.send(&message).expect_err("RuntimeException");
    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\RuntimeException"));
    assert_eq!("All transports failed.", error.message());
    assert_eq!((1, 3), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testSendOneDeadButRecover() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let message = DummyMessage::shared();
    let t1 = MockTransport::new("t1", true, vec![Send::Throw, Send::Sent("t1")]);
    let t2 = MockTransport::new("t2", true, vec![Send::Sent("t1"), Send::Throw]);
    let t = failover_transport(vec![t1.shared(), t2.shared()], Some(1)).expect("transport");

    t.send(&message).expect("sent");
    clock.sleep(Seconds::from(2.0)).expect("slept");
    t.send(&message).expect("sent");

    assert_eq!((2, 2), (t1.send_calls(), t2.send_calls()));
}
