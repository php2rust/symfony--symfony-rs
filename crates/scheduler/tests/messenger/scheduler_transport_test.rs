//! Port of Tests/Messenger/SchedulerTransportTest.php.
//!
//! Upstream: symfony/scheduler Tests/Messenger/SchedulerTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Object, PhpArray, Value, php_array};
use php2rs_rustfony_scheduler::exception::Result;
use php2rs_rustfony_scheduler::generator::{MessageContext, MessageGeneratorInterface};
use php2rs_rustfony_scheduler::messenger::{
    ScheduledStamp, SchedulerThrowable, SchedulerTransport,
};
use rstest::rstest;
use symfony_deprecation_contracts::collect;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _};
use symfony_messenger::container::ServiceMap;
use symfony_messenger::event_listener::{
    SendFailedMessageToFailureTransportListener, StopWorkerOnMessageLimitListener,
};
use symfony_messenger::exception::{Result as MessengerResult, thrown};
use symfony_messenger::failure::FailedMessageRepository;
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::middleware::{
    DecodeFailedMessageMiddleware, HandleMessageMiddleware, SendMessageMiddleware,
};
use symfony_messenger::redispatch_message::{RedispatchMessage, TransportNames};
use symfony_messenger::stamp::{
    DelayStamp, ReceivedStamp, RedispatchStamp, SentToFailureTransportStamp, Stamp,
    TransportNamesStamp, TrustStamp, stamp_as,
};
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::receiver::{
    ListableReceiverInterface as _, MessageCountAwareInterface as _, Receiver, ReceiverInterface,
};
use symfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use symfony_messenger::transport::serialization::{
    PhpSerializer, SerializerInterface, SigningSerializer,
};
use symfony_messenger::worker::{RunOptions, Worker, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface as _};

use crate::support::{StubTrigger, object, std_class};

/// A `MessageGeneratorInterface` stub: `getMessages()` gives `items()`.
struct StubGenerator(Box<dyn Fn() -> Vec<(MessageContext, Object)> + Send>);

impl MessageGeneratorInterface for StubGenerator {
    fn messages(&mut self) -> Box<dyn Iterator<Item = Result<(MessageContext, Object)>> + '_> {
        Box::new((self.0)().into_iter().map(Ok))
    }
}

fn empty_generator() -> StubGenerator {
    StubGenerator(Box::new(Vec::new))
}

fn scheduled_stamp(envelope: &Envelope) -> ScheduledStamp {
    let stamp = envelope
        .last(ScheduledStamp::CLASS)
        .expect("a ScheduledStamp");
    stamp_as::<ScheduledStamp>(&stamp).unwrap().clone()
}

#[test]
fn testGetFromIterator() {
    let messages = [object("first"), object("second")];
    let generated = messages.clone();
    let generator = StubGenerator(Box::new(move || {
        let trigger = StubTrigger::null().shared();
        let triggered_at = DateTimeImmutable::new(
            "2020-02-20T02:00:00",
            Some(&DateTimeZone::new("UTC").unwrap()),
        )
        .unwrap();
        vec![
            (
                MessageContext::new(
                    "default",
                    "id1",
                    Arc::clone(&trigger),
                    triggered_at.clone(),
                    None,
                ),
                Arc::clone(&generated[0]),
            ),
            (
                MessageContext::new("default", "id2", trigger, triggered_at, None),
                Arc::clone(&generated[1]),
            ),
        ]
    }));
    let transport = SchedulerTransport::new(Box::new(generator), Some(false));

    let envelopes = transport.get(None).unwrap();
    let mut remaining = messages.to_vec();
    for (i, envelope) in envelopes.iter().enumerate() {
        let stamp = scheduled_stamp(envelope);
        assert!(Arc::ptr_eq(&remaining.remove(0), envelope.get_message()));
        assert_eq!("default", stamp.message_context.name);
        assert_eq!(format!("id{}", i + 1), stamp.message_context.id);
    }

    assert!(remaining.is_empty());
}

/// `createGenerator($message)`.
fn create_generator(message: Object) -> StubGenerator {
    StubGenerator(Box::new(move || {
        vec![(
            MessageContext::new(
                "default",
                "id",
                StubTrigger::null().shared(),
                DateTimeImmutable::now(),
                None,
            ),
            Arc::clone(&message),
        )]
    }))
}

fn transport(message: Object, use_messenger_routing: Option<bool>) -> SchedulerTransport {
    SchedulerTransport::new(Box::new(create_generator(message)), use_messenger_routing)
}

/// The only envelope of a transport with one message.
fn envelope(message: Object, use_messenger_routing: Option<bool>) -> Envelope {
    let mut envelopes = transport(message, use_messenger_routing).get(None).unwrap();
    assert_eq!(1, envelopes.len());
    envelopes.remove(0)
}

/// `new RedispatchMessage($message, $transportNames)`.
fn redispatch(message: Object, transport_names: TransportNames) -> Object {
    RedispatchMessage::new(message, transport_names).into_object()
}

fn list(names: &[&str]) -> TransportNames {
    TransportNames::List(names.iter().map(|&name| name.to_owned()).collect())
}

fn to_async() -> TransportNames {
    TransportNames::Name("async".to_owned())
}

/// `$envelope->last(TransportNamesStamp::class)?->getTransportNames()`.
fn transport_names(envelope: &Envelope) -> Option<Vec<String>> {
    let stamp = envelope.last(TransportNamesStamp::CLASS)?;
    Some(
        stamp_as::<TransportNamesStamp>(&stamp)
            .unwrap()
            .get_transport_names()
            .clone(),
    )
}

/// `$envelope->last(TrustStamp::class)?->isTrusted()`.
fn is_trusted(envelope: &Envelope) -> Option<bool> {
    let stamp = envelope.last(TrustStamp::CLASS)?;
    stamp_as::<TrustStamp>(&stamp).map(TrustStamp::is_trusted)
}

/// `(object) ['text' => 'Hello']`.
fn hello() -> Object {
    Arc::new(StdClass::from_array(php_array!["text" => "Hello"]))
}

/// `assertEquals((object) ['text' => 'Hello'], $message)`.
#[track_caller]
fn assert_is_hello(message: &Object) {
    assert_eq!("stdClass", message.class());
    assert_eq!(php_array!["text" => "Hello"], message.properties());
}

type Handled = Arc<Mutex<Vec<Object>>>;

/// `createSender()`: keeps what it sends.
#[derive(Default)]
struct RecordingSender(Mutex<Vec<Envelope>>);

impl SenderInterface for RecordingSender {
    fn class(&self) -> String {
        "SenderInterface@anonymous".to_owned()
    }

    fn send(&self, envelope: Envelope) -> MessengerResult<Envelope> {
        self.0.lock().unwrap().push(envelope.clone());
        Ok(envelope)
    }
}

/// `createBus($sender, $handled)`.
fn create_bus(sender: &Arc<RecordingSender>, handled: &Handled) -> MessageBus {
    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("async", Arc::clone(sender) as Arc<dyn SenderInterface>);
    let handled = Arc::clone(handled);

    MessageBus::new(vec![
        Arc::new(SendMessageMiddleware::new(
            Arc::new(SendersLocator::new(Vec::new(), Arc::new(senders))),
            None,
            true,
        )),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                "*".to_owned(),
                vec![HandlerDescriptor::closure(
                    move |arguments| {
                        let message = arguments[0].as_object().unwrap();
                        handled.lock().unwrap().push(Arc::clone(message));
                        Ok(Value::Null)
                    },
                    PhpArray::new(),
                )],
            )])),
            false,
            None,
        )),
    ])
}

#[test]
fn testRedispatchMessageIsUnwrapped() {
    let message = std_class();
    let delay: Stamp = Arc::new(DelayStamp::new(10));
    let inner = Envelope::new(Arc::clone(&message), vec![delay]);
    let envelope = envelope(redispatch(Arc::new(inner), list(&["transport"])), None);

    assert!(Arc::ptr_eq(&message, envelope.get_message()));
    assert!(envelope.last(RedispatchStamp::CLASS).is_some());
    assert_eq!(
        Some(vec!["transport".to_owned()]),
        transport_names(&envelope)
    );
    let delay = envelope.last(DelayStamp::CLASS).unwrap();
    assert_eq!(10, stamp_as::<DelayStamp>(&delay).unwrap().get_delay());
    let stamp = scheduled_stamp(&envelope);
    assert_eq!("default", stamp.message_context.name);
    assert_eq!("id", stamp.message_context.id);
}

#[rstest]
#[case::data_set_0(list(&[]), None)]
#[case::data_set_1(TransportNames::Name(String::new()), None)]
#[case::data_set_2(list(&[""]), None)]
#[case::data_set_3(TransportNames::Name("0".to_owned()), Some(&["0"][..]))]
#[case::data_set_4(list(&["", "async", "orders"]), Some(&["async", "orders"][..]))]
fn testTransportNamesOfARedispatchMessage(
    #[case] names: TransportNames,
    #[case] expected: Option<&[&str]>,
) {
    let envelope = envelope(redispatch(std_class(), names), None);

    assert!(envelope.last(RedispatchStamp::CLASS).is_some());
    assert_eq!(
        expected.map(|names| names.iter().map(|&n| n.to_owned()).collect()),
        transport_names(&envelope)
    );
}

#[test]
fn testTransportNamesOfARedispatchMessageOverrideTheOnesOfItsEnvelope() {
    let stamp: Stamp = Arc::new(TransportNamesStamp::new(["inner"]));
    let inner = Envelope::new(std_class(), vec![stamp]);
    let envelope = envelope(redispatch(Arc::new(inner), to_async()), None);

    assert_eq!(Some(vec!["async".to_owned()]), transport_names(&envelope));
}

#[test]
fn testRedispatchedMessageIsSentInsteadOfHandled() {
    let message = std_class();
    let sender = Arc::new(RecordingSender::default());
    let handled = Handled::default();
    let bus = create_bus(&sender, &handled);

    let transport = transport(redispatch(Arc::clone(&message), to_async()), None);
    for envelope in transport.get(None).unwrap() {
        let envelope = envelope.with_stamp(ReceivedStamp::new("scheduler_default"));
        bus.dispatch(Arc::new(envelope), Vec::new()).unwrap();
    }

    let sent = sender.0.lock().unwrap();
    assert_eq!(1, sent.len());
    assert!(Arc::ptr_eq(&message, sent[0].get_message()));
    assert!(handled.lock().unwrap().is_empty());
}

#[test]
fn testRedispatchingARedispatchedMessageFromTheFailureTransportSendsItToItsTransports() {
    let envelope = envelope(redispatch(hello(), to_async()), None);

    // the failure transport keeps the sendable stamps only
    let serializer = PhpSerializer::new();
    let failed = serializer
        .decode(
            &serializer
                .encode(
                    &envelope
                        .with_stamp(ReceivedStamp::new("scheduler_default"))
                        .with_stamp(SentToFailureTransportStamp::new("scheduler_default")),
                )
                .unwrap(),
        )
        .unwrap();

    let sender = Arc::new(RecordingSender::default());
    let handled = Handled::default();
    create_bus(&sender, &handled)
        .dispatch(
            Arc::new(FailedMessageRepository::prepare_for_redispatch(&failed)),
            Vec::new(),
        )
        .unwrap();

    let sent = sender.0.lock().unwrap();
    assert_eq!(1, sent.len());
    assert_is_hello(sent[0].get_message());
    assert!(handled.lock().unwrap().is_empty());
}

#[rstest]
#[case::data_set_0(false)]
#[case::data_set_1(true)]
fn testEveryYieldedEnvelopeIsTrusted(#[case] use_messenger_routing: bool) {
    let untrusted: Stamp = Arc::new(TrustStamp::untrusted());
    for message in [
        std_class(),
        redispatch(std_class(), to_async()),
        redispatch(
            Arc::new(Envelope::new(std_class(), vec![untrusted])),
            to_async(),
        ),
    ] {
        assert_eq!(
            Some(true),
            is_trusted(&envelope(message, Some(use_messenger_routing)))
        );
    }
}

/// Runs a worker that reads one receiver.
fn run_worker(
    name: &str,
    receiver: Receiver,
    bus: &Arc<MessageBus>,
    dispatcher: &Arc<EventDispatcher>,
) {
    let worker = Worker::new(
        vec![(name.to_owned(), receiver)],
        Arc::clone(bus) as _,
        WorkerOptions {
            event_dispatcher: Some(Arc::clone(dispatcher) as _),
            ..WorkerOptions::default()
        },
    );
    worker.run(&RunOptions::default()).unwrap();
}

#[test]
fn testFailedScheduledMessageOfASignedTypeIsRetriedFromAFailureTransportThatSignsIt() {
    let (failure_serializer, _) = collect(|| {
        SigningSerializer::with_signed_message_types(
            Arc::new(PhpSerializer::new()),
            "signing-key",
            vec!["stdClass".to_owned()],
            None,
        )
        .unwrap()
    });
    let failure_serializer: Arc<dyn SerializerInterface> = Arc::new(failure_serializer);
    let failure_transport = Arc::new(InMemoryTransport::new(
        Some(Arc::clone(&failure_serializer)),
        None,
    ));

    let handled = Handled::default();
    let messages = Arc::clone(&handled);
    let mut serializers: ServiceMap<dyn SerializerInterface> = ServiceMap::default();
    serializers.set("failed", failure_serializer);
    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DecodeFailedMessageMiddleware::new(Arc::new(serializers))),
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                "stdClass".to_owned(),
                vec![HandlerDescriptor::closure(
                    move |arguments| {
                        let mut handled = messages.lock().unwrap();
                        handled.push(Arc::clone(arguments[0].as_object().unwrap()));
                        if handled.len() == 1 {
                            return Err(thrown("RuntimeException", "The first run fails."));
                        }
                        Ok(Value::Null)
                    },
                    PhpArray::new(),
                )],
            )])),
            false,
            None,
        )),
    ]));

    let mut senders: ServiceMap<dyn SenderInterface> = ServiceMap::default();
    senders.set("scheduler_default", Arc::clone(&failure_transport) as _);
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_subscriber(Arc::new(SendFailedMessageToFailureTransportListener::new(
            Arc::new(senders),
            None,
            Vec::new(),
        )))
        .unwrap();
    dispatcher
        .add_subscriber(Arc::new(
            StopWorkerOnMessageLimitListener::new(1, None).unwrap(),
        ))
        .unwrap();

    let scheduled = Arc::new(transport(hello(), Some(false)));
    run_worker("scheduler_default", scheduled, &bus, &dispatcher);

    assert_eq!(1, handled.lock().unwrap().len());
    let failed = failure_transport.all(None).unwrap();
    assert_eq!(1, failed.len());
    assert_is_hello(failed[0].get_message());
    assert_eq!(Some(true), is_trusted(&failed[0]));

    // messenger:failed:retry consumes the failure transport
    run_worker(
        "failed",
        Arc::clone(&failure_transport) as _,
        &bus,
        &dispatcher,
    );

    let handled = handled.lock().unwrap();
    assert_eq!(2, handled.len());
    assert_is_hello(&handled[1]);
    assert_eq!(0, failure_transport.get_message_count().unwrap());
}

#[test]
fn testMessageIsNotWrappedWhenUseMessengerRoutingIsDisabled() {
    let envelope = envelope(std_class(), Some(false));

    assert_eq!("stdClass", envelope.get_message().class());
    assert!(envelope.last(RedispatchStamp::CLASS).is_none());
}

#[test]
fn testMessageIsRedispatchedWhenUseMessengerRoutingIsEnabled() {
    let envelope = envelope(std_class(), Some(true));

    assert_eq!("stdClass", envelope.get_message().class());
    assert!(envelope.last(RedispatchStamp::CLASS).is_some());
    assert!(envelope.last(TransportNamesStamp::CLASS).is_none());
    assert!(envelope.last(ScheduledStamp::CLASS).is_some());
}

#[test]
fn testMessageTriggersDeprecationAndIsNotWrappedWhenUseMessengerRoutingIsNull() {
    let (envelope, deprecations) = collect(|| envelope(std_class(), None));

    let messages: Vec<_> = deprecations.into_iter().map(|d| d.message).collect();
    assert_eq!(
        vec![b"Since symfony/scheduler 8.2: Not setting the \"scheduler.use_messenger_routing\" configuration option is deprecated, it will default to \"true\" in version 9.0.".to_vec()],
        messages
    );
    assert_eq!("stdClass", envelope.get_message().class());
}

#[test]
fn testExplicitRedispatchMessageDoesNotTriggerDeprecationWhenUseMessengerRoutingIsNull() {
    let message = redispatch(std_class(), list(&["transport"]));
    let (envelope, deprecations) = collect(|| envelope(message, None));

    assert_eq!(0, deprecations.len());
    assert!(envelope.last(RedispatchStamp::CLASS).is_some());
    assert_eq!(
        Some(vec!["transport".to_owned()]),
        transport_names(&envelope)
    );
}

#[test]
fn testNoMessageMeansNoDeprecationWhenUseMessengerRoutingIsNull() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()), None);
    let (envelopes, deprecations) = collect(|| transport.get(None).unwrap());

    assert!(envelopes.is_empty());
    assert_eq!(0, deprecations.len());
}

#[test]
fn testAckIgnored() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()), None);

    transport
        .ack(&Envelope::new(std_class(), Vec::new()))
        .unwrap();
}

#[test]
fn testRejectException() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()), None);

    transport
        .reject(&Envelope::new(std_class(), Vec::new()))
        .unwrap();
}

#[test]
fn testSendException() {
    let transport = SchedulerTransport::new(Box::new(empty_generator()), None);

    let error = transport
        .send(Envelope::new(std_class(), Vec::new()))
        .unwrap_err();
    assert!(
        SchedulerThrowable::error_of(&error)
            .instance_of("Symfony\\Component\\Scheduler\\Exception\\LogicException")
    );
}
