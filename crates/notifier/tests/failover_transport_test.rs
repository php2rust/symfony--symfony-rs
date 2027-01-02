//! Upstream: symfony/notifier Tests/Transport/FailoverTransportTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use php2rs_rustfony_notifier::Error;
use php2rs_rustfony_notifier::message::SharedMessage;
use php2rs_rustfony_notifier::transport::{
    RoundRobinTransport, TransportInterface, failover_transport,
};
use symfony_clock::Seconds;
use symfony_clock::test::ClockSensitiveTrait;

use crate::support::{CallbackTransport, DummyMessage, MockTransport, Send, is_same, sent};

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

/// `$this->createStub(TransportExceptionInterface::class)`.
fn failure() -> Error {
    Error::transport("", "")
}

/// Sends a message for which each transport fails.
fn assert_all_transports_failed(transport: &RoundRobinTransport, message: &SharedMessage) {
    let error = transport.send(message).expect_err("RuntimeException");

    assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\RuntimeException"));
    assert_eq!("All transports failed.", error.message());
}

#[cfg(feature = "http-client")]
#[test]
fn testFailoverAfterWrappedHttpTransportFailure() {
    let message = DummyMessage::shared();
    let first = CallbackTransport::new(|_| {
        Err(Error::runtime("Request failed").with_previous(Arc::new(
            symfony_http_client::Exception::transport("Connection failed"),
        )))
    });
    let second = CallbackTransport::new(|message| Ok(sent(message, "fallback")));
    let t = failover_transport(vec![first.shared(), second.shared()], None).expect("transport");

    let result = t.send(&message).expect("sent").expect("a message");

    assert_eq!("fallback", result.get_transport());
    assert!(Arc::ptr_eq(&message, result.get_original_message()));
    assert_eq!(1, second.send_calls());
}

/// A Rust list has no gaps, so the list holds only the transports that
/// stay after the filter.
#[test]
fn testFailoverAfterFilteringTransports() {
    let first = CallbackTransport::new(|_| Err(failure()));
    let backup = CallbackTransport::new(|message| Ok(sent(message, "backup")));
    let t = failover_transport(vec![first.shared(), backup.shared()], None).expect("transport");

    t.send(&DummyMessage::shared()).expect("sent");

    assert_eq!(1, backup.send_calls());
}

#[test]
fn testSwitchesToATransportSupportingTheNextMessage() {
    let first = DummyMessage::shared();
    let second = DummyMessage::shared();
    let only = |expected: &SharedMessage, name: &'static str| {
        let expected = expected.clone();
        CallbackTransport::with_supports(
            move |message| is_same(message, &expected),
            move |message| Ok(sent(message, name)),
        )
    };
    let t1 = only(&first, "t1");
    let t2 = only(&second, "t2");
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");
    let transport_of = |message| {
        let sent = t.send(message).expect("sent").expect("a message");
        sent.get_transport().to_owned()
    };

    assert_eq!("t1", transport_of(&first));
    assert_eq!("t2", transport_of(&second));
    assert_eq!((1, 1), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testFailoverAfterAllTransportsInAGroupFail() {
    let primary = CallbackTransport::new(|_| Err(failure()));
    let backup = CallbackTransport::new(|message| Ok(sent(message, "backup")));
    let group = RoundRobinTransport::new(vec![primary.shared()], None).expect("transport");
    let t = failover_transport(vec![Arc::new(group), backup.shared()], None).expect("transport");

    let result = t.send(&DummyMessage::shared()).expect("sent");

    assert_eq!("backup", result.expect("a message").get_transport());
    assert_eq!((1, 1), (primary.send_calls(), backup.send_calls()));
}

#[test]
fn testSendAfterAllTransportsFailed() {
    let rejected = DummyMessage::shared();
    let accepted = DummyMessage::shared();
    let transport = || {
        let rejected = rejected.clone();
        CallbackTransport::new(move |message| {
            if is_same(&**message, &rejected) {
                Err(failure())
            } else {
                Ok(sent(message, "test"))
            }
        })
    };
    let (t1, t2) = (transport(), transport());
    let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

    assert_all_transports_failed(&t, &rejected);

    let result = t.send(&accepted).expect("sent").expect("a message");
    assert!(Arc::ptr_eq(&accepted, result.get_original_message()));
    assert_eq!((2, 1), (t1.send_calls(), t2.send_calls()));
}

#[test]
fn testNestedRecoveryDoesNotRetryTheOuterMessage() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let outer: Arc<OnceLock<Arc<RoundRobinTransport>>> = Arc::default();
    let failed = AtomicBool::new(false);
    let first = CallbackTransport::new(move |message| {
        if failed.swap(true, Ordering::SeqCst) {
            Ok(sent(message, "primary"))
        } else {
            Err(failure())
        }
    });
    let nested = AtomicBool::new(false);
    let transport = Arc::clone(&outer);
    let second = CallbackTransport::new(move |_| {
        if !nested.swap(true, Ordering::SeqCst) {
            clock.sleep(Seconds::from(2.0)).expect("slept");
            let transport = transport.get().expect("the transport");
            transport.send(&DummyMessage::shared())?;
        }
        Err(failure())
    });
    let t = failover_transport(vec![first.shared(), second.shared()], Some(1)).expect("transport");
    let t = outer.get_or_init(|| Arc::new(t));

    assert_all_transports_failed(t, &DummyMessage::shared());

    assert_eq!((2, 2), (first.send_calls(), second.send_calls()));
}

#[test]
fn testNestedSendDoesNotRestartFailoverForTheOuterMessage() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let outer: Arc<OnceLock<Arc<RoundRobinTransport>>> = Arc::default();
    let first = CallbackTransport::new(|_| Err(failure()));
    let nested = AtomicBool::new(false);
    let transport = Arc::clone(&outer);
    let second = CallbackTransport::new(move |message| {
        if nested.swap(true, Ordering::SeqCst) {
            return Ok(sent(message, "fallback"));
        }
        let transport = transport.get().expect("the transport");
        transport.send(&DummyMessage::shared())?;
        clock.sleep(Seconds::from(2.0)).expect("slept");
        Err(failure())
    });
    let t = failover_transport(vec![first.shared(), second.shared()], Some(1)).expect("transport");
    let t = outer.get_or_init(|| Arc::new(t));

    assert_all_transports_failed(t, &DummyMessage::shared());

    assert_eq!((1, 2), (first.send_calls(), second.send_calls()));
}

#[test]
fn testSendTriesEachTransportOnceWhenFailuresLastLongerThanTheRetryPeriod() {
    let _guard = ClockSensitiveTrait::before_test();
    let clock = ClockSensitiveTrait::mock_time(true).expect("a clock");
    let failing = || {
        let clock = clock.clone();
        CallbackTransport::new(move |_| {
            clock.sleep(Seconds::from(0.001)).expect("slept");
            Err(failure())
        })
    };
    let (t1, t2) = (failing(), failing());
    let t = failover_transport(vec![t1.shared(), t2.shared()], Some(0)).expect("transport");

    assert_all_transports_failed(&t, &DummyMessage::shared());

    assert_eq!((1, 1), (t1.send_calls(), t2.send_calls()));
}

#[cfg(feature = "http-client")]
mod http_client_errors {
    use php2rs_compatibility_tools::value::{PhpArray, Value};
    use rstest::rstest;
    use symfony_http_client::MockResponse;

    use super::*;

    #[rstest]
    #[case::network_error("", "error", Value::from("Could not resolve host."))]
    #[case::server_error("{}", "http_code", Value::Int(503))]
    #[case::response_that_is_not_json("<h1>Bad Gateway</h1>", "http_code", Value::Int(200))]
    fn testSwitchesToTheNextTransportOnHttpClientErrors(
        #[case] body: &'static str,
        #[case] name: &'static str,
        #[case] value: Value,
    ) {
        let message = DummyMessage::shared();
        let http_failure = move || {
            let info = PhpArray::from_iter([(name, value.clone())]);
            let client =
                php2rs_rustfony_notifier::test::http::responses_client(vec![MockResponse::new(
                    body, info,
                )]);
            client
                .request("POST", b"https://example.com", PhpArray::new())
                .and_then(|response| response.to_array(true))
                .expect_err("an HTTP client exception")
        };
        let t1 =
            CallbackTransport::new(move |_| Err(Error::from_throwable(Box::new(http_failure()))));
        let t2 = CallbackTransport::new(|message| Ok(sent(message, "nothing")));
        let t = failover_transport(vec![t1.shared(), t2.shared()], None).expect("transport");

        let result = t.send(&message).expect("sent").expect("a message");

        assert!(Arc::ptr_eq(&message, result.get_original_message()));
        assert_eq!(1, t2.send_calls());
    }
}
