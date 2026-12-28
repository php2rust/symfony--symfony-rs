//! Upstream: symfony/messenger Tests/Transport/Sync/SyncTransportFactoryTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_messenger::container::ServiceMap;
use php2rs_rustfony_messenger::event::SyncMessageRetryingEvent;
use php2rs_rustfony_messenger::exception::{HandlerFailedException, Result, thrown};
use php2rs_rustfony_messenger::handler::HandlerDescriptor;
use php2rs_rustfony_messenger::retry::{MultiplierRetryStrategy, RetryStrategyInterface};
use php2rs_rustfony_messenger::stamp::{
    HandledStamp, RedeliveryStamp, SentToFailureTransportStamp,
};
use php2rs_rustfony_messenger::transport::in_memory::InMemoryTransport;
use php2rs_rustfony_messenger::transport::sender::SenderInterface;
use php2rs_rustfony_messenger::transport::sync::{SyncTransport, SyncTransportFactory};
use php2rs_rustfony_messenger::transport::{
    Transport, TransportFactoryInterface as _, transport_is,
};
use php2rs_rustfony_messenger::{Envelope, MessageBus};
use rstest::rstest;
use symfony_event_dispatcher_contracts::{
    EventDispatcherInterface, EventObject, Throwable as DispatcherError,
};

use crate::support::{DUMMY_MESSAGE, StubSerializer, dummy_message, handle_middleware};

/// `createFactory($failureTransport, $failures, $eventDispatcher)`, and
/// `$this->calls`.
struct Fixture {
    factory: SyncTransportFactory,
    calls: Arc<AtomicUsize>,
}

fn create_factory(failure_transport: Option<&Arc<InMemoryTransport>>, failures: usize) -> Fixture {
    let calls = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&calls);
    let handler = HandlerDescriptor::closure(
        move |_| {
            let call = counter.fetch_add(1, Ordering::SeqCst) + 1;
            if failures >= call {
                return Err(thrown("RuntimeException", format!("Attempt {call}")));
            }
            Ok(Value::Null)
        },
        PhpArray::new(),
    );
    let bus = MessageBus::new(vec![handle_middleware(vec![(
        DUMMY_MESSAGE,
        vec![handler],
    )])]);

    let mut retry_strategies = ServiceMap::<dyn RetryStrategyInterface>::default();
    let strategy = MultiplierRetryStrategy::new(1, 1000, 1.0, 0, 0.1).unwrap();
    retry_strategies.set("foo", Arc::new(strategy) as Arc<dyn RetryStrategyInterface>);
    let mut failure_senders = ServiceMap::<dyn SenderInterface>::default();
    if let Some(transport) = failure_transport {
        failure_senders.set("foo", Arc::clone(transport) as Arc<dyn SenderInterface>);
    }

    Fixture {
        factory: SyncTransportFactory::new(Arc::new(bus))
            .with_retry_strategy_locator(Arc::new(retry_strategies))
            .with_failure_sender_locator(Arc::new(failure_senders)),
        calls,
    }
}

impl Fixture {
    /// `createTransport($dsn, $options + ['transport_name' => 'foo'], ...)`.
    fn create(&self, dsn: &str, options: &PhpArray) -> Result<Transport> {
        create_transport(&self.factory, dsn, options)
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

fn create_transport(
    factory: &SyncTransportFactory,
    dsn: &str,
    options: &PhpArray,
) -> Result<Transport> {
    let mut options = options.clone();
    options.union(&php_array!["transport_name" => "foo"]);
    factory.create_transport(dsn, &options, StubSerializer::unused())
}

fn hey() -> Envelope {
    Envelope::new(dummy_message("Hey"), vec![])
}

fn in_memory() -> Arc<InMemoryTransport> {
    Arc::new(InMemoryTransport::new(None, None))
}

fn retry_count(envelope: &Envelope) -> i64 {
    RedeliveryStamp::get_retry_count_from_envelope(envelope)
}

#[test]
fn testCreateTransport() {
    let factory = SyncTransportFactory::new(Arc::new(MessageBus::default()));
    let transport = factory
        .create_transport("sync://", &PhpArray::new(), StubSerializer::unused())
        .unwrap();
    assert!(transport_is::<SyncTransport>(&transport));
}

/// The transport of `$dsn` and `$options` does not retry.
fn assert_does_not_retry(dsn: &str, options: &PhpArray) {
    let test = create_factory(None, 1);

    let error = test.create(dsn, options).unwrap().send(hey()).unwrap_err();

    assert_eq!(HandlerFailedException::CLASS, error.class());
    assert_eq!(1, test.calls());
}

#[test]
fn testTransportWithoutOptionsDoesNotRetry() {
    assert_does_not_retry("sync://", &php_array![]);
}

#[rstest]
#[case::dsn("sync://?retry=true", php_array![])]
#[case::dsn_with_1("sync://?retry=1", php_array![])]
#[case::options("sync://", php_array!["retry" => true])]
#[case::options_as_string("sync://", php_array!["retry" => "yes"])]
#[case::options_win_over_the_dsn("sync://?retry=false", php_array!["retry" => true])]
fn testRetryOption(#[case] dsn: &str, #[case] options: PhpArray) {
    let test = create_factory(None, 1);

    let envelope = test.create(dsn, &options).unwrap().send(hey()).unwrap();

    assert_eq!(2, test.calls());
    assert!(envelope.last(HandledStamp::CLASS).is_some());
    assert_eq!(1, retry_count(&envelope));
}

#[test]
fn testOptionsWinOverTheDsn() {
    assert_does_not_retry("sync://?retry=true", &php_array!["retry" => false]);
}

#[rstest]
#[case::dsn("sync://?failure_transport=true", php_array![])]
#[case::options("sync://", php_array!["failure_transport" => true])]
#[case::options_win_over_the_dsn(
    "sync://?failure_transport=false",
    php_array!["failure_transport" => "on"]
)]
fn testFailureTransportOption(#[case] dsn: &str, #[case] options: PhpArray) {
    let failure_transport = in_memory();
    let test = create_factory(Some(&failure_transport), 1);

    let envelope = test.create(dsn, &options).unwrap().send(hey()).unwrap();

    assert_eq!(1, test.calls());
    let sent = envelope.last_of::<SentToFailureTransportStamp>(SentToFailureTransportStamp::CLASS);
    assert_eq!("sync", sent.unwrap().get_original_receiver_name());
    assert_eq!(1, failure_transport.get_sent().unwrap().len());
}

#[test]
fn testBothOptionsTogether() {
    let failure_transport = in_memory();
    let test = create_factory(Some(&failure_transport), 5);
    let dsn = "sync://?retry=true&failure_transport=true";

    let envelope = test
        .create(dsn, &php_array![])
        .unwrap()
        .send(hey())
        .unwrap();

    assert_eq!(2, test.calls());
    assert!(envelope.last(SentToFailureTransportStamp::CLASS).is_some());
    assert_eq!(1, failure_transport.get_sent().unwrap().len());
}

/// `createTransport()` throws an `InvalidArgumentException`.
fn assert_invalid(expected: &str, transport: Result<Transport>) {
    let Err(error) = transport else {
        panic!("an exception expected");
    };
    assert_eq!(
        "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException",
        error.class()
    );
    assert_eq!(expected, error.message().to_string_lossy());
}

#[rstest]
#[case::retry_in_the_dsn("sync://?retry=maybe", php_array![], "retry")]
#[case::retry_in_the_options("sync://", php_array!["retry" => "maybe"], "retry")]
#[case::failure_transport_in_the_dsn(
    "sync://?failure_transport=maybe",
    php_array![],
    "failure_transport"
)]
#[case::failure_transport_in_the_options(
    "sync://",
    php_array!["failure_transport" => php_array![]],
    "failure_transport"
)]
fn testInvalidBooleansAreRejected(
    #[case] dsn: &str,
    #[case] options: PhpArray,
    #[case] option: &str,
) {
    assert_invalid(
        &format!("The \"{option}\" option of the \"foo\" transport must be a boolean."),
        create_factory(None, 1).create(dsn, &options),
    );
}

#[test]
fn testRetryWithoutConfiguredStrategyIsRejected() {
    assert_invalid(
        "The \"retry\" option is enabled on the \"bar\" transport but no retry strategy is configured for it.",
        create_factory(None, 1)
            .create("sync://?retry=true", &php_array!["transport_name" => "bar"]),
    );
}

#[test]
fn testRetryWithoutLocatorIsRejected() {
    let factory = SyncTransportFactory::new(Arc::new(MessageBus::default()));
    assert_invalid(
        "The \"retry\" option is enabled on the \"foo\" transport but no retry strategy is configured for it.",
        create_transport(&factory, "sync://?retry=true", &php_array![]),
    );
}

#[test]
fn testFailureTransportWithoutConfiguredFailureTransportIsRejected() {
    assert_invalid(
        "The \"failure_transport\" option is enabled on the \"foo\" transport but no failure transport is configured for it.",
        create_factory(None, 1).create("sync://?failure_transport=true", &php_array![]),
    );
}

#[test]
fn testMissingTransportNameIsRejectedWhenAnOptionNeedsIt() {
    let transport = create_factory(None, 1).factory.create_transport(
        "sync://?retry=true",
        &PhpArray::new(),
        StubSerializer::unused(),
    );
    assert_invalid(
        "The \"retry\" option is enabled on the \"sync\" transport but no retry strategy is configured for it.",
        transport,
    );
}

/// A listener of `SyncMessageRetryingEvent`: keeps the envelopes.
#[derive(Default)]
struct RetryingListener(Mutex<Vec<Envelope>>);

impl EventDispatcherInterface for RetryingListener {
    fn dispatch(
        &self,
        event: &mut dyn EventObject,
        _event_name: Option<&str>,
    ) -> std::result::Result<(), DispatcherError> {
        if let Some(event) = event.downcast_ref::<SyncMessageRetryingEvent>() {
            self.0.lock().unwrap().push(event.get_envelope().clone());
        }
        Ok(())
    }
}

#[test]
fn testTheEventDispatcherIsPassedToTheTransport() {
    let listener = Arc::new(RetryingListener::default());
    let Fixture { factory, calls } = create_factory(None, 1);
    let factory = factory.with_event_dispatcher(Arc::clone(&listener) as _);

    create_transport(&factory, "sync://?retry=true", &php_array![])
        .unwrap()
        .send(hey())
        .unwrap();

    assert_eq!(2, calls.load(Ordering::SeqCst));
    let envelopes = listener.0.lock().unwrap();
    assert_eq!(1, envelopes.len());
    assert_eq!(1, retry_count(&envelopes[0]));
}

#[test]
fn testSupports() {
    let factory = SyncTransportFactory::new(Arc::new(MessageBus::default()));

    assert!(factory.supports("sync://", &PhpArray::new()));
    assert!(factory.supports("sync://?retry=true", &PhpArray::new()));
    assert!(!factory.supports("in-memory://", &PhpArray::new()));
}
