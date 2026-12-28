//! Upstream: symfony/messenger Tests/Retry/RetryDeciderTest.php

use std::sync::Mutex;

use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    ExceptionClass, HandlerFailedException, MessengerException, Result, Throwable, thrown,
};
use php2rs_rustfony_messenger::retry::{RetryDecider, RetryStrategyInterface};
use rstest::rstest;

use crate::support::{same_envelope, std_class};

/// `createMock(RetryStrategyInterface::class)`: `isRetryable()` gives
/// `true` and records its arguments.
#[derive(Default)]
struct Strategy(Mutex<Vec<(Envelope, Option<Throwable>)>>);

impl RetryStrategyInterface for Strategy {
    fn is_retryable(&self, message: &Envelope, throwable: Option<&Throwable>) -> bool {
        let call = (message.clone(), throwable.cloned());
        self.0.lock().unwrap().push(call);
        true
    }

    fn get_waiting_time(&self, _message: &Envelope, _throwable: Option<&Throwable>) -> Result<i64> {
        panic!("getWaitingTime() is not called");
    }
}

fn envelope() -> Envelope {
    Envelope::new(std_class(), vec![])
}

/// `new RecoverableMessageHandlingException('retry', forceRetry: $force)`.
fn recoverable(force_retry: bool) -> Throwable {
    let class = ExceptionClass::RecoverableMessageHandling {
        retry_delay: None,
        force_retry,
    };
    MessengerException::new(class, "retry").into()
}

/// `new UnrecoverableMessageHandlingException($message)`.
fn unrecoverable(message: &str) -> Throwable {
    MessengerException::new(ExceptionClass::UnrecoverableMessageHandling, message).into()
}

/// `new \RuntimeException('no!')`.
fn no() -> Throwable {
    thrown("RuntimeException", "no!")
}

/// `new HandlerFailedException($envelope, $exceptions)`.
fn failed(exceptions: Vec<Throwable>) -> Throwable {
    let exceptions = (0..).zip(exceptions).map(|(i, e): (i64, _)| (i.into(), e));
    HandlerFailedException::new(envelope(), exceptions.collect()).into_throwable()
}

/// Checks `shouldRetry()` when the strategy is not asked.
fn assert_decided(expected: bool, exception: &Throwable) {
    let strategy = Strategy::default();

    let retry = RetryDecider::should_retry(exception, &envelope(), &strategy);

    assert_eq!(expected, retry);
    assert_eq!(0, strategy.0.lock().unwrap().len());
}

#[test]
fn testForcedRecoverableExceptionIsRetriedWithoutAskingTheStrategy() {
    assert_decided(true, &recoverable(true));
}

#[test]
fn testUnrecoverableExceptionIsNeverRetried() {
    assert_decided(false, &unrecoverable("stop"));
}

#[rstest]
#[case::plain_exception(no())]
#[case::recoverable_exception_without_forced_retry(recoverable(false))]
#[case::nested_recoverable_exception_without_forced_retry(failed(vec![recoverable(false)]))]
#[case::nested_plain_exception_next_to_an_unrecoverable_one(
    failed(vec![unrecoverable("stop"), no()])
)]
fn testTheStrategyDecidesForOtherExceptions(#[case] exception: Throwable) {
    let envelope = envelope();
    let strategy = Strategy::default();

    assert!(RetryDecider::should_retry(&exception, &envelope, &strategy));

    let calls = strategy.0.lock().unwrap();
    let [(asked, Some(throwable))] = calls.as_slice() else {
        panic!("one call expected");
    };
    assert!(same_envelope(&envelope, asked));
    assert!(std::sync::Arc::ptr_eq(&exception, throwable));
}

#[test]
fn testNestedExceptionsAreNotRetriedWhenAllAreUnrecoverable() {
    let exceptions = vec![unrecoverable("stop"), unrecoverable("stop again")];
    assert_decided(false, &failed(exceptions));
}

#[test]
fn testNestedForcedRecoverableExceptionWinsOverUnrecoverableOnes() {
    assert_decided(
        true,
        &failed(vec![unrecoverable("stop"), recoverable(true)]),
    );
}

#[rstest]
#[case::plain_exception(no(), None)]
#[case::forced_recoverable_exception(recoverable(true), Some(true))]
#[case::recoverable_exception_without_forced_retry(recoverable(false), None)]
#[case::unrecoverable_exception(unrecoverable("stop"), Some(false))]
#[case::nested_unrecoverable_exceptions_only(
    failed(vec![unrecoverable("stop"), unrecoverable("stop again")]),
    Some(false)
)]
#[case::nested_forced_recoverable_exception(
    failed(vec![unrecoverable("stop"), recoverable(true)]),
    Some(true)
)]
#[case::nested_plain_exception(failed(vec![unrecoverable("stop"), no()]), None)]
fn testDecideFromException(#[case] exception: Throwable, #[case] expected: Option<bool>) {
    assert_eq!(expected, RetryDecider::decide_from_exception(&exception));
}
