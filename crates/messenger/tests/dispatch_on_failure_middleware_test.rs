//! Upstream: symfony/messenger Tests/Middleware/DispatchOnFailureMiddlewareTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Object, Value};
use php2rs_rustfony_messenger::Envelope;
use php2rs_rustfony_messenger::exception::{
    DelayedMessageHandlingException, HandlerFailedException, Throwable, thrown,
};
use php2rs_rustfony_messenger::middleware::{
    DispatchOnFailureMiddleware, Middleware, MiddlewareInterface as _, StackMiddleware,
};
use php2rs_rustfony_messenger::stamp::{
    BusNameStamp, DispatchOnFailureStamp, ErrorDetailsStamp, FailedMessageStamp, ReceivedStamp,
    SentToFailureTransportStamp, Stamp, TrustStamp, stamp,
};
use psr_log::{ContextValue, LogLevel};
use rstest::rstest;

use crate::support::{
    CallbackMiddleware, DUMMY_MESSAGE, RecordingBus, RecordingLogger, SECOND_MESSAGE,
    dummy_message, get_stack_mock, logged_exception, same_envelope, second_message, throwing_stack,
};

/// Handles `envelope` with a stack that throws, and checks that the same
/// exception is thrown.
fn handle_throwing(envelope: Envelope, throwable: &Throwable) -> Arc<RecordingBus> {
    let bus = Arc::new(RecordingBus::default());
    let error = DispatchOnFailureMiddleware::new(Arc::clone(&bus) as _, None)
        .handle(envelope, &throwing_stack(throwable))
        .expect_err("The exception should have been rethrown.");
    assert!(Arc::ptr_eq(throwable, &error));
    bus
}

fn from_next() -> Throwable {
    thrown("RuntimeException", "Thrown from next middleware.")
}

fn it_failed() -> Throwable {
    thrown("RuntimeException", "It failed.")
}

fn failed(stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(dummy_message("failed"), stamps)
}

fn on_failure() -> Stamp {
    stamp(DispatchOnFailureStamp::new(second_message()))
}

fn failed_message(envelope: &Envelope) -> Object {
    let stamp = envelope.last_of::<FailedMessageStamp>(FailedMessageStamp::CLASS);
    Arc::clone(stamp.unwrap().get_message())
}

/// `assertEquals(ErrorDetailsStamp::create($throwable), ...)` for the only
/// stamp of `envelope`.
fn assert_error_details(throwable: &Throwable, envelope: &Envelope) {
    let stamps = envelope.all_of(ErrorDetailsStamp::CLASS);
    assert_eq!(1, stamps.len());
    let actual = envelope.last_of::<ErrorDetailsStamp>(ErrorDetailsStamp::CLASS);
    let actual = actual.as_ref().unwrap();
    assert!(ErrorDetailsStamp::create(throwable).equals(Some(actual)));
}

#[test]
fn testReceivedEnvelopeIsPassedThrough() {
    let envelope = failed(vec![stamp(ReceivedStamp::new("async")), on_failure()]);

    let bus = handle_throwing(envelope, &from_next());

    assert_eq!(0, bus.dispatched().len());
}

#[test]
fn testEnvelopeWithoutTheStampIsPassedThrough() {
    let bus = handle_throwing(failed(vec![]), &from_next());

    assert_eq!(0, bus.dispatched().len());
}

#[test]
fn testFailureMessageIsDispatchedWhenHandlingThrows() {
    let failed = dummy_message("failed");
    let failure = second_message();
    let exception = it_failed();
    let envelope = Envelope::new(
        Arc::clone(&failed),
        vec![
            stamp(BusNameStamp::new("the_bus")),
            stamp(DispatchOnFailureStamp::new(Arc::clone(&failure))),
        ],
    );

    let dispatched = handle_throwing(envelope, &exception).one();

    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&failed, &failed_message(&dispatched)));
    assert_error_details(&exception, &dispatched);
    let bus_name = dispatched.last_of::<BusNameStamp>(BusNameStamp::CLASS);
    assert_eq!("the_bus", bus_name.unwrap().get_bus_name());
    assert_eq!(0, dispatched.all_of(DispatchOnFailureStamp::CLASS).len());
}

#[test]
fn testTheFailureMessagesOfTheDelayedMessagesThatFailedAreDispatchedWhenTheEnvelopeHasNone() {
    let delayed = dummy_message("delayed");
    let failure = second_message();
    let delayed_failure = thrown("RuntimeException", "The delayed message failed.");
    let handler_exception = HandlerFailedException::new(
        Envelope::new(
            Arc::clone(&delayed),
            vec![stamp(DispatchOnFailureStamp::new(Arc::clone(&failure)))],
        ),
        vec![(0.into(), delayed_failure)],
    )
    .into_throwable();
    let exception: Throwable = Arc::new(DelayedMessageHandlingException::new(
        vec![(0.into(), Arc::clone(&handler_exception))],
        None,
    ));

    let dispatched = handle_throwing(self::failed(vec![]), &exception).one();

    assert!(Arc::ptr_eq(&failure, dispatched.get_message()));
    assert!(Arc::ptr_eq(&delayed, &failed_message(&dispatched)));
    assert_error_details(&handler_exception, &dispatched);
}

#[test]
fn testTheErrorDetailsDescribeTheCurrentFailureWhenTheEnvelopeCarriesOlderOnes() {
    let exception = it_failed();
    let older = thrown("RuntimeException", "It failed before.");
    let envelope = failed(vec![stamp(ErrorDetailsStamp::create(&older)), on_failure()]);

    let dispatched = handle_throwing(envelope, &exception).one();

    assert_error_details(&exception, &dispatched);
}

#[rstest]
#[case::dispatched_in_this_process(None, true)]
#[case::trusted(Some(TrustStamp::trusted()), true)]
#[case::untrusted(Some(TrustStamp::untrusted()), false)]
fn testTheFailureMessageIsUntrustedWhenTheFailedMessageIs(
    #[case] trust: Option<TrustStamp>,
    #[case] trusted: bool,
) {
    let mut stamps: Vec<Stamp> = trust.into_iter().map(stamp).collect();
    stamps.push(on_failure());

    let dispatched = handle_throwing(failed(stamps), &from_next()).one();

    let trust = dispatched
        .last_of::<TrustStamp>(TrustStamp::CLASS)
        .map(|stamp| stamp.is_trusted());
    let count = dispatched.all_of(TrustStamp::CLASS).len();
    let expected = if trusted { (0, None) } else { (1, Some(false)) };
    assert_eq!(expected, (count, trust));
}

#[test]
fn testTheOriginalExceptionIsRethrownWhenTheFailureMessageCannotBeDispatched() {
    let exception = it_failed();
    let dispatch_exception = thrown("LogicException", "No handler for the failure message.");
    let bus = Arc::new(RecordingBus {
        throws: Some(Arc::clone(&dispatch_exception)),
        ..RecordingBus::default()
    });
    let logger = Arc::new(RecordingLogger::default());

    let error =
        DispatchOnFailureMiddleware::new(Arc::clone(&bus) as _, Some(Arc::clone(&logger) as _))
            .handle(failed(vec![on_failure()]), &throwing_stack(&exception))
            .expect_err("The exception should have been rethrown.");

    assert!(Arc::ptr_eq(&exception, &error));
    assert_eq!(1, bus.dispatched().len());
    let errors = logger.at(LogLevel::Error);
    assert_eq!(1, errors.len());
    let (message, context) = &errors[0];
    assert!(message.contains("{failure_class}"));
    assert!(message.contains("{class}"));
    let entry = |name: &str| {
        context.iter().find_map(|(key, value)| match value {
            ContextValue::Value(value) if key == name => Some(value.clone()),
            ContextValue::String(value) if key == name => Some(Value::from(value.as_str())),
            _ => None,
        })
    };
    assert_eq!(Some(Value::from(DUMMY_MESSAGE)), entry("class"));
    assert_eq!(Some(Value::from(SECOND_MESSAGE)), entry("failure_class"));
    assert!(Arc::ptr_eq(&dispatch_exception, &logged_exception(context)));
}

#[test]
fn testNothingIsDispatchedWhenASynchronousTransportSentTheMessageToItsFailureTransport() {
    let bus = Arc::new(RecordingBus::default());
    let next = CallbackMiddleware::new(|envelope: Envelope, _| {
        Ok(envelope.with([
            stamp(SentToFailureTransportStamp::new("sync")),
            stamp(ErrorDetailsStamp::create(&it_failed())),
        ]))
    });

    let result = DispatchOnFailureMiddleware::new(Arc::clone(&bus) as _, None)
        .handle(
            failed(vec![on_failure()]),
            &StackMiddleware::of(next as Middleware),
        )
        .unwrap();

    assert_eq!(0, bus.dispatched().len());
    let sent = result.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS);
    assert_eq!("sync", sent.unwrap().get_original_receiver_name());
}

#[test]
fn testNothingIsDispatchedWhenHandlingSucceeds() {
    let envelope = Envelope::new(dummy_message("handled"), vec![on_failure()]);
    let bus = Arc::new(RecordingBus::default());
    let (stack, _) = get_stack_mock(true);

    let handled = DispatchOnFailureMiddleware::new(Arc::clone(&bus) as _, None)
        .handle(envelope.clone(), &*stack)
        .unwrap();

    assert_eq!(0, bus.dispatched().len());
    assert!(same_envelope(&envelope, &handled));
}
