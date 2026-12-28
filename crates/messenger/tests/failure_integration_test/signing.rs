//! Upstream: symfony/messenger Tests/FailureIntegrationTest.php
//!
//! The failures of transports that sign their messages or check in their
//! claims.

use php2rs_compatibility_tools::value::serialize::serialize;
use php2rs_rustfony_messenger::failure::FailedMessageRepository;
use php2rs_rustfony_messenger::stamp::{CorrelationStamp, ReceivedStamp, TrustStamp};
use php2rs_rustfony_messenger::transport::serialization::{
    ClaimCheckSerializer, InteropSerializer,
};
use sha2::{Digest, Sha256};
use symfony_deprecation_contracts::collect;

use super::{
    AddBusNameStampMiddleware, Arc, AtomicI64, BusNameStamp, DECODING_FAILED, DUMMY_MESSAGE,
    DummyFailureTestSenderAndReceiver, DummyTestHandler, EncryptingFailureTestSerializer, Envelope,
    EventDispatcher, ExceptionClass, FailedMessageProcessingMiddleware, HandleMessageMiddleware,
    HandledStamp, INVALID_MESSAGE_SIGNATURE, MessageBus, MessageBusInterface, MessengerException,
    Middleware, Mutex, Ordering, PhpArray, Receiver, ReceiverInterface as _, RedeliveryStamp,
    RoutableMessageBus, SendFailedMessageForRetryListener,
    SendFailedMessageToFailureTransportListener, SendMessageMiddleware, SenderInterface,
    SendersLocator, SentToFailureTransportStamp, SerializerClass, SerializerInterface,
    SerializingFailureTestSenderAndReceiver, SigningSerializer, Stamp, UNRECOVERABLE, Value,
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, body_of, classes, closure_handler,
    decode_failed, failure_dispatcher, failure_of, handle_dummy_message, handlers, headers_of,
    json_serializer, listen, message, php_serializer, retry_strategy, run_while_waiting,
    run_worker, service_map, signing, stop_after_one_message, subscribe, thrown, with_headers,
};
use crate::claim_check_serializer_test::Pool;
use crate::support::hex;

const HANDLER_FAILED: &str = "Symfony\\Component\\Messenger\\Exception\\HandlerFailedException";

type Serial = Arc<dyn SerializerInterface>;

/// `provideInnerSerializers()`.
fn inner_serializers() -> [(&'static str, Serial); 2] {
    [("JSON", json_serializer()), ("PHP", php_serializer())]
}

/// `new SigningSerializer($inner, 'signing-key')`.
fn sign_all(inner: &Serial) -> Serial {
    Arc::new(SigningSerializer::new(Arc::clone(inner), "signing-key", None, false).unwrap())
}

/// `new SigningSerializer($inner, 'signing-key', 'sha256', true)`.
fn accepting_unverified(inner: &Serial) -> Serial {
    Arc::new(
        SigningSerializer::new(Arc::clone(inner), "signing-key", Some("sha256"), true).unwrap(),
    )
}

/// `$encoded['headers'][$name] ?? null`.
fn header(encoded: &PhpArray, name: &str) -> Option<String> {
    headers_of(encoded)
        .get(&name.into())
        .and_then(Value::to_php_string)
        .map(|value| value.to_string_lossy().into_owned())
}

fn assert_signed(encoded: &PhpArray, name: &str) {
    assert!(
        header(encoded, "Body-Sign").is_some_and(|signature| signature.starts_with("v2:")),
        "{name}"
    );
}

fn signed_as_unverified(encoded: &PhpArray) -> bool {
    header(encoded, "Sign-Trust").as_deref() == Some("unverified")
}

/// The bus of upstream's tests: a failed message is decoded again, then
/// handled by `handler`.
fn handling_bus(
    serializers: Vec<(&str, Serial)>,
    handler: &Arc<DummyTestHandler>,
) -> Arc<dyn MessageBusInterface> {
    bus_of(serializers, Vec::new(), handled_by(handler))
}

fn handled_by(handler: &Arc<DummyTestHandler>) -> Middleware {
    Arc::new(HandleMessageMiddleware::new(
        handlers(vec![(DUMMY_MESSAGE, vec![handler.descriptor(&[])])]),
        false,
        None,
    ))
}

fn bus_of(
    serializers: Vec<(&str, Serial)>,
    middleware: Vec<Middleware>,
    handle: Middleware,
) -> Arc<dyn MessageBusInterface> {
    let mut stack: Vec<Middleware> = vec![
        decode_failed(serializers),
        Arc::new(FailedMessageProcessingMiddleware::new(None)),
    ];
    stack.extend(middleware);
    stack.push(handle);
    Arc::new(MessageBus::new(stack))
}

/// `new SendMessageMiddleware(new SendersLocator([DummyMessage::class =>
/// [$name]], new ServiceLocator([$name => $sender])))`.
fn sending_to(name: &str, sender: Arc<dyn SenderInterface>) -> Middleware {
    Arc::new(SendMessageMiddleware::new(
        Arc::new(SendersLocator::new(
            vec![(DUMMY_MESSAGE.to_owned(), vec![name.to_owned()])],
            service_map(vec![(name, sender)]),
        )),
        None,
        true,
    ))
}

/// The listeners of a worker that retries through each of `retried`, as many
/// times as it says, and sends the failures of `failing` to
/// `failure_transport`.
fn dispatcher_of(
    retried: &[(&str, &Arc<SerializingFailureTestSenderAndReceiver>, i64)],
    failing: &[&str],
    failure_transport: &Arc<SerializingFailureTestSenderAndReceiver>,
) -> Arc<EventDispatcher> {
    let dispatcher = Arc::new(EventDispatcher::new());
    if !retried.is_empty() {
        subscribe(
            &dispatcher,
            SendFailedMessageForRetryListener::new(
                service_map(
                    retried
                        .iter()
                        .map(|(name, sender, _)| {
                            (*name, Arc::clone(sender) as Arc<dyn SenderInterface>)
                        })
                        .collect(),
                ),
                service_map(
                    retried
                        .iter()
                        .map(|(name, _, max_retries)| (*name, retry_strategy(*max_retries, 0)))
                        .collect(),
                ),
            ),
        );
    }
    subscribe(
        &dispatcher,
        SendFailedMessageToFailureTransportListener::new(
            service_map(
                failing
                    .iter()
                    .map(|name| {
                        (
                            *name,
                            Arc::clone(failure_transport) as Arc<dyn SenderInterface>,
                        )
                    })
                    .collect(),
            ),
            None,
            Vec::new(),
        ),
    );
    subscribe(&dispatcher, stop_after_one_message());
    dispatcher
}

/// `$throwables[] = $event->getThrowable()::class`.
fn thrown_classes(dispatcher: &EventDispatcher) -> Arc<Mutex<Vec<String>>> {
    let throwables: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&throwables);
    listen(
        dispatcher,
        WorkerMessageFailedEvent::CLASS,
        move |event: &mut WorkerMessageFailedEvent| {
            seen.lock().unwrap().push(event.get_throwable().class());
        },
    );
    throwables
}

/// `$handled[] = $event->getEnvelope()`.
fn handled_envelopes(dispatcher: &EventDispatcher) -> Arc<Mutex<Vec<Envelope>>> {
    let handled: Arc<Mutex<Vec<Envelope>>> = Arc::default();
    let seen = Arc::clone(&handled);
    listen(
        dispatcher,
        WorkerMessageHandledEvent::CLASS,
        move |event: &mut WorkerMessageHandledEvent| {
            seen.lock().unwrap().push(event.get_envelope().clone());
        },
    );
    handled
}

fn bus_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<BusNameStamp>(BusNameStamp::CLASS)
        .map(|stamp| stamp.get_bus_name().to_owned())
}

/// `(new Worker([$name => $receiver], $bus, $dispatcher))->run()`.
fn work(
    name: &str,
    receiver: &Arc<SerializingFailureTestSenderAndReceiver>,
    bus: &Arc<dyn MessageBusInterface>,
    dispatcher: &Arc<EventDispatcher>,
) {
    run_worker(
        vec![(name, Arc::clone(receiver) as Receiver)],
        bus,
        dispatcher,
        None,
    );
}

fn claim_check(inner: Serial, pool: &Arc<Pool>, max_size: i64) -> Serial {
    Arc::new(ClaimCheckSerializer::new(inner, Arc::clone(pool) as _, max_size).unwrap())
}

/// `['body' => json_encode(['id' => $id, 'digest' => hash('sha256',
/// $data)]), 'headers' => [...]]`.
fn reference(id: &str, data: &[u8], r#type: &str, bus: Option<&str>) -> PhpArray {
    let digest = hex(&Sha256::digest(data));
    let mut headers = PhpArray::new();
    headers.insert("X-Symfony-Messenger-Claim-Check", Value::from("1"));
    headers.insert("X-Symfony-Messenger-Claim-Check-Type", Value::from(r#type));
    if let Some(bus) = bus {
        headers.insert("X-Symfony-Messenger-Claim-Check-Bus", Value::from(bus));
    }
    let mut encoded = PhpArray::new();
    encoded.insert(
        "body",
        Value::from(format!("{{\"id\":\"{id}\",\"digest\":\"{digest}\"}}")),
    );
    encoded.insert("headers", Value::Array(headers));
    encoded
}

/// The claim `claim` of `new DummyMessage('API')`, signed per message type:
/// its serializer without a claim check, its serializer, and its reference.
fn signed_claim(
    inner: &Serial,
    bus: &str,
    reference_bus: Option<&str>,
) -> (Serial, Serial, PhpArray) {
    let signing_serializer: Serial = signing(Arc::clone(inner), "signing-key");
    let encoded = signing_serializer
        .encode(&Envelope::new(
            message("API"),
            vec![Arc::new(BusNameStamp::new(bus))],
        ))
        .unwrap();
    let data = serialize(&Value::Array(encoded));
    let reference = reference("claim", data.as_bytes(), DUMMY_MESSAGE, reference_bus);
    let pool = Pool::new();
    pool.restore([("claim".to_owned(), Value::from(data))].into());
    let serializer = claim_check(Arc::clone(&signing_serializer), &pool, 1000);
    (signing_serializer, serializer, reference)
}

fn failure(message: &str, encoded: PhpArray, stamps: Vec<Stamp>) -> Envelope {
    Envelope::new(
        Arc::new(MessengerException::new(
            ExceptionClass::MessageDecodingFailed(encoded),
            message,
        )),
        stamps,
    )
}

#[test]
fn testUnverifiedFailureDoesNotPutItsStampsOnTheSignedMessageOfItsClaim() {
    // provideUnverifiedFailureSerializers()
    for (name, inner, failure_transport_has_claim_check) in [
        ("JSON", json_serializer() as Serial, false),
        ("PHP", php_serializer() as Serial, false),
        ("PHP with claim check", php_serializer() as Serial, true),
        ("JSON with claim check", json_serializer() as Serial, true),
    ] {
        let ((signing_serializer, serializer, claim), _) =
            collect(|| signed_claim(&inner, "the_bus", None));

        // a claim that could not be retrieved is sent again unsigned: this forged failure looks the same
        let forged_failure = inner
            .encode(&failure(
                "Forged.",
                claim,
                vec![
                    Arc::new(SentToFailureTransportStamp::new("transport")),
                    Arc::new(HandledStamp::new(
                        Value::Null,
                        "Symfony\\Component\\Messenger\\Tests\\DummyTestHandler::__invoke",
                    )),
                ],
            ))
            .unwrap();
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            if failure_transport_has_claim_check {
                Arc::clone(&serializer)
            } else {
                signing_serializer
            },
            vec![forged_failure],
        );

        let handler = DummyTestHandler::new(false);
        let bus = handling_bus(vec![("transport", serializer)], &handler);
        let dispatcher = Arc::new(EventDispatcher::new());
        subscribe(&dispatcher, stop_after_one_message());
        let outcomes = handled_envelopes(&dispatcher);

        collect(|| work("failed", &failure_transport, &bus, &dispatcher));

        assert_eq!(1, handler.get_times_called(), "{name}");
        assert_eq!(
            Some("the_bus".to_owned()),
            outcomes.lock().unwrap().last().and_then(bus_name),
            "{name}"
        );
    }
}

/// `provideUnverifiedFailuresOfSignedClaims()`: the inner serializer, the bus
/// that the failure names, the bus of the worker and the buses called.
type UnverifiedFailure = (
    &'static str,
    SerializerClass,
    Option<&'static str>,
    Option<&'static str>,
    &'static [&'static str],
);

const UNVERIFIED_FAILURES_OF_SIGNED_CLAIMS: [UnverifiedFailure; 8] = {
    use SerializerClass::{Json, Php};
    [
        (
            "JSON, on the bus of its message",
            Json,
            Some("command.bus"),
            None,
            &["command.bus"],
        ),
        (
            "JSON, naming another bus",
            Json,
            Some("event.bus"),
            None,
            &[],
        ),
        ("JSON, naming no bus", Json, None, None, &[]),
        (
            "PHP, on the bus of its message",
            Php,
            Some("command.bus"),
            None,
            &["command.bus"],
        ),
        ("PHP, naming another bus", Php, Some("event.bus"), None, &[]),
        ("PHP, naming no bus", Php, None, None, &[]),
        (
            "worker with a bus, on the bus of its message",
            Json,
            Some("command.bus"),
            Some("event.bus"),
            &["event.bus"],
        ),
        (
            "worker with a bus, naming another bus",
            Json,
            Some("event.bus"),
            Some("command.bus"),
            &[],
        ),
    ]
};

#[test]
fn testUnverifiedFailureIsHandledOnlyOnTheBusOfTheSignedMessageOfItsClaim() {
    for (name, inner, failure_bus_name, worker_bus_name, expected_calls) in
        UNVERIFIED_FAILURES_OF_SIGNED_CLAIMS
    {
        let inner = inner.create();
        let ((_, serializer, claim), _) =
            collect(|| signed_claim(&inner, "command.bus", Some("command.bus")));

        // a claim that could not be retrieved is sent again unsigned: anyone can write the same failure with another bus name
        let stamps: Vec<Stamp> = failure_bus_name
            .map(|bus| Arc::new(BusNameStamp::new(bus)) as Stamp)
            .into_iter()
            .collect();
        let forged = inner
            .encode(&failure(
                "Unable to retrieve the claim check.",
                claim,
                stamps,
            ))
            .unwrap();
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), vec![forged]);
        let failure_transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), Vec::new());

        let calls: Arc<Mutex<Vec<&str>>> = Arc::default();
        let bus_named = |bus_name: &'static str| -> Arc<dyn MessageBusInterface> {
            let calls = Arc::clone(&calls);
            Arc::new(MessageBus::new(vec![
                Arc::new(AddBusNameStampMiddleware::new(bus_name)),
                decode_failed(vec![("transport", Arc::clone(&serializer))]),
                handle_dummy_message(move |_| {
                    calls.lock().unwrap().push(bus_name);
                    Ok(Value::Null)
                }),
            ]))
        };
        let command_bus = bus_named("command.bus");
        let event_bus = bus_named("event.bus");
        let bus: Arc<dyn MessageBusInterface> = match worker_bus_name {
            Some("command.bus") => command_bus,
            Some(_) => event_bus,
            None => Arc::new(RoutableMessageBus::new(
                service_map(vec![
                    ("command.bus", command_bus),
                    ("event.bus", Arc::clone(&event_bus)),
                ]),
                Some(event_bus),
            )),
        };

        let dispatcher = dispatcher_of(
            &[("transport", &transport, 2)],
            &["transport"],
            &failure_transport,
        );
        let throwables = thrown_classes(&dispatcher);

        collect(|| work("transport", &transport, &bus, &dispatcher));

        assert_eq!(expected_calls, *calls.lock().unwrap(), "{name}");
        let expected_throwables: &[&str] = if expected_calls.is_empty() {
            &[INVALID_MESSAGE_SIGNATURE]
        } else {
            &[]
        };
        assert_eq!(expected_throwables, *throwables.lock().unwrap(), "{name}");
        assert_eq!(0, transport.waiting().len(), "{name}");
        assert_eq!(
            usize::from(expected_calls.is_empty()),
            failure_transport.waiting().len(),
            "{name}"
        );
    }
}

/// `hash_hmac('sha256', $data, 'signing-key')`.
fn body_signature(data: &[u8]) -> String {
    use hmac::{Hmac, KeyInit as _, Mac as _};

    let mut mac = Hmac::<Sha256>::new_from_slice(b"signing-key").unwrap();
    mac.update(data);
    hex(&mac.finalize().into_bytes())
}

/// `provideMessagesRefusedByATransportThatSignsEveryMessage()`.
fn refused_messages() -> Vec<(String, Serial, PhpArray)> {
    let envelope = Envelope::new(message("API"), Vec::new());
    let mut cases = Vec::new();
    for (format, inner) in inner_serializers() {
        let encoded = inner.encode(&envelope).unwrap();
        cases.push((
            format!("{format} without signature"),
            Arc::clone(&inner),
            encoded.clone(),
        ));
        cases.push((
            format!("{format} signed with another key"),
            Arc::clone(&inner),
            SigningSerializer::new(Arc::clone(&inner), "another-key", None, false)
                .unwrap()
                .encode(&envelope)
                .unwrap(),
        ));
        let Some(Value::String(body)) = body_of(&encoded) else {
            panic!("no body");
        };
        let mut headers = PhpArray::new();
        headers.insert("Body-Sign", Value::from(body_signature(body.as_bytes())));
        headers.insert("Sign-Algo", Value::from("sha256"));
        headers.union(&headers_of(&encoded));
        cases.push((
            format!("{format} with a body-only signature"),
            Arc::clone(&inner),
            with_headers(&encoded, headers),
        ));
        cases.push((
            format!("{format} signed as unverified"),
            Arc::clone(&inner),
            sign_all(&inner)
                .encode(&envelope.clone().with_stamp(ReceivedStamp::new("async")))
                .unwrap(),
        ));
    }
    cases
}

#[test]
fn testMessageRefusedByATransportThatSignsEveryMessageIsNeverHandled() {
    for (name, inner, encoded_envelope) in refused_messages() {
        let serializer = sign_all(&inner);
        let failure_serializer = accepting_unverified(&inner);
        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer),
            vec![encoded_envelope],
        );
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(false);
        let bus = handling_bus(
            vec![("transport", serializer), ("failed", failure_serializer)],
            &handler,
        );
        let dispatcher = dispatcher_of(
            &[
                ("transport", &transport, 2),
                ("failed", &failure_transport, 2),
            ],
            &["transport"],
            &failure_transport,
        );
        let throwables = thrown_classes(&dispatcher);

        work("transport", &transport, &bus, &dispatcher);

        assert_eq!(0, transport.waiting().len(), "{name}");
        let failed = failure_transport.waiting();
        assert_eq!(1, failed.len(), "{name}");
        assert_eq!(None, header(&failed[0], "Body-Sign"), "{name}");

        // messenger:failed:retry consumes the failure transport
        work("failed", &failure_transport, &bus, &dispatcher);

        assert_eq!(0, handler.get_times_called(), "{name}");
        assert_eq!(
            vec![INVALID_MESSAGE_SIGNATURE; 2],
            *throwables.lock().unwrap(),
            "{name}"
        );
    }
}

#[test]
fn testMessageSignedByTransportsThatSignEveryMessageIsRetriedThenRetriedFromTheFailureTransport() {
    for (name, inner) in inner_serializers() {
        let serializer = sign_all(&inner);
        let failure_serializer = accepting_unverified(&inner);
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), Vec::new());
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(true);
        let bus = bus_of(
            vec![
                ("transport", serializer),
                ("failed", Arc::clone(&failure_serializer)),
            ],
            vec![sending_to("transport", Arc::clone(&transport) as _)],
            handled_by(&handler),
        );
        let dispatcher = dispatcher_of(
            &[
                ("transport", &transport, 1),
                ("failed", &failure_transport, 1),
            ],
            &["transport"],
            &failure_transport,
        );

        bus.dispatch(message("API"), Vec::new()).unwrap();
        assert_signed(&transport.waiting()[0], name);

        work("transport", &transport, &bus, &dispatcher);
        assert_signed(&transport.waiting()[0], name);

        work("transport", &transport, &bus, &dispatcher);
        assert_eq!(0, transport.waiting().len(), "{name}");
        let failed = failure_transport.waiting();
        assert_signed(&failed[0], name);
        assert_eq!(None, header(&failed[0], "Sign-Trust"), "{name}");
        assert!(
            failure_serializer
                .decode(&failed[0])
                .unwrap()
                .last_of::<TrustStamp>(TrustStamp::CLASS)
                .is_some_and(|stamp| stamp.is_trusted()),
            "{name}"
        );

        // messenger:failed:retry consumes the failure transport
        work("failed", &failure_transport, &bus, &dispatcher);
        let failed = failure_transport.waiting();
        assert_signed(&failed[0], name);
        assert_eq!(None, header(&failed[0], "Sign-Trust"), "{name}");

        handler.set_should_throw(false);
        work("failed", &failure_transport, &bus, &dispatcher);

        assert_eq!(4, handler.get_times_called(), "{name}");
        assert_eq!(0, transport.waiting().len(), "{name}");
        assert_eq!(0, failure_transport.waiting().len(), "{name}");
    }
}

#[test]
fn testVerifiedMessageWhoseSerializerThrowsIsSentToTheFailureTransportWithoutRetryAndReplayedWithItsSignedHeadersOnly()
 {
    let encrypting_serializer = Arc::new(EncryptingFailureTestSerializer {
        decoding_exception: Mutex::new(None),
        serializer: json_serializer(),
    });
    let interop = |inner: Serial| -> Serial { Arc::new(InteropSerializer::new(inner, None)) };
    let serializer = sign_all(&interop(Arc::clone(&encrypting_serializer) as _));
    let failure_serializer = accepting_unverified(&interop(json_serializer()));

    let encoded_envelope = serializer
        .encode(&Envelope::new(message("API"), Vec::new()))
        .unwrap();
    let mut headers = headers_of(&encoded_envelope);
    headers.insert("correlation_id", Value::from("added on the way"));
    let transport = SerializingFailureTestSenderAndReceiver::new(
        Arc::clone(&serializer),
        vec![with_headers(&encoded_envelope, headers)],
    );
    let failure_transport =
        SerializingFailureTestSenderAndReceiver::new(Arc::clone(&failure_serializer), Vec::new());
    *encrypting_serializer.decoding_exception.lock().unwrap() =
        Some(thrown("RuntimeException", "Unknown encryption key."));

    let bus = bus_of(
        vec![("transport", serializer), ("failed", failure_serializer)],
        Vec::new(),
        handle_dummy_message(|_| Ok(Value::Null)),
    );

    let failures: Arc<Mutex<Vec<(i64, String, String)>>> = Arc::default();
    let dispatcher = failure_dispatcher(
        Arc::clone(&transport) as _,
        retry_strategy(3, 0),
        Arc::clone(&failure_transport) as _,
        1,
    );
    let seen = Arc::clone(&failures);
    listen(
        &dispatcher,
        WorkerMessageFailedEvent::CLASS,
        move |event: &mut WorkerMessageFailedEvent| {
            let throwable = event.get_throwable();
            seen.lock().unwrap().push((
                RedeliveryStamp::get_retry_count_from_envelope(event.get_envelope()),
                throwable.class(),
                throwable.message().to_string_lossy().into_owned(),
            ));
        },
    );
    let handled = handled_envelopes(&dispatcher);

    run_while_waiting(&transport, &bus, &dispatcher);

    assert_eq!(
        vec![(
            0,
            UNRECOVERABLE.to_owned(),
            "Unknown encryption key.".to_owned()
        )],
        *failures.lock().unwrap()
    );
    assert_eq!(0, handled.lock().unwrap().len());
    assert_eq!(1, failure_transport.waiting().len());
    assert_eq!(None, header(&failure_transport.waiting()[0], "Sign-Trust"));

    *encrypting_serializer.decoding_exception.lock().unwrap() = None;
    work("failed", &failure_transport, &bus, &dispatcher);

    let handled = handled.lock().unwrap();
    assert_eq!(1, handled.len());
    assert!(TrustStamp::is_envelope_trusted(&handled[0]));
    assert!(handled[0].last(CorrelationStamp::CLASS).is_none());
    assert_eq!(0, failure_transport.waiting().len());
}

#[test]
fn testFailureOfATransportThatDoesNotSignIsSignedAsUnverifiedByAFailureTransportThatSignsEveryMessage()
 {
    for (name, serializer) in inner_serializers() {
        let failure_serializer = accepting_unverified(&serializer);
        let encoded = serializer
            .encode(&Envelope::new(message("API"), Vec::new()))
            .unwrap();
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), vec![encoded]);
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(true);
        let bus = handling_bus(
            vec![("transport", serializer), ("failed", failure_serializer)],
            &handler,
        );
        let dispatcher = dispatcher_of(
            &[
                ("transport", &transport, 0),
                ("failed", &failure_transport, 1),
            ],
            &["transport"],
            &failure_transport,
        );

        work("transport", &transport, &bus, &dispatcher);

        assert_eq!(0, transport.waiting().len(), "{name}");
        let failed = failure_transport.waiting();
        assert_eq!(1, failed.len(), "{name}");
        assert_signed(&failed[0], name);
        assert!(signed_as_unverified(&failed[0]), "{name}");

        // messenger:failed:retry consumes the failure transport
        work("failed", &failure_transport, &bus, &dispatcher);

        let failed = failure_transport.waiting();
        assert_eq!(1, failed.len(), "{name}");
        assert!(signed_as_unverified(&failed[0]), "{name}");

        handler.set_should_throw(false);
        work("failed", &failure_transport, &bus, &dispatcher);

        assert_eq!(3, handler.get_times_called(), "{name}");
        assert_eq!(0, failure_transport.waiting().len(), "{name}");
    }
}

#[test]
fn testFailureOfATransportThatDoesNotSignIsRefusedByATransportThatSignsEveryMessageWhenRedispatched()
 {
    for (name, serializer) in inner_serializers() {
        let signing_serializer = sign_all(&serializer);
        let failure_serializer = accepting_unverified(&serializer);
        let encoded = serializer
            .encode(&Envelope::new(message("API"), Vec::new()))
            .unwrap();
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), vec![encoded]);
        let signing_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&signing_serializer),
            Vec::new(),
        );
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(true);
        let bus = bus_of(
            vec![
                ("transport", serializer),
                ("signing", signing_serializer),
                ("failed", failure_serializer),
            ],
            vec![sending_to("signing", Arc::clone(&signing_transport) as _)],
            handled_by(&handler),
        );
        let dispatcher = dispatcher_of(
            &[
                ("transport", &transport, 0),
                ("signing", &signing_transport, 0),
            ],
            &["transport", "signing"],
            &failure_transport,
        );
        let throwables = thrown_classes(&dispatcher);

        work("transport", &transport, &bus, &dispatcher);

        assert!(
            signed_as_unverified(&failure_transport.waiting()[0]),
            "{name}"
        );

        // messenger:failed:retry --redispatch
        let failed = failure_transport.get(None).unwrap();
        FailedMessageRepository::new(
            service_map(vec![("failed", Arc::clone(&failure_transport) as Receiver)]),
            Some("failed".to_owned()),
            None,
            Some(Arc::clone(&bus)),
        )
        .redispatch(&failed[0], None)
        .unwrap();

        let redispatched = signing_transport.waiting();
        assert_eq!(1, redispatched.len(), "{name}");
        assert!(signed_as_unverified(&redispatched[0]), "{name}");

        work("signing", &signing_transport, &bus, &dispatcher);

        assert_eq!(1, handler.get_times_called(), "{name}");
        assert_eq!(
            vec![HANDLER_FAILED, INVALID_MESSAGE_SIGNATURE],
            *throwables.lock().unwrap(),
            "{name}"
        );
        assert_eq!(0, signing_transport.waiting().len(), "{name}");
        let refused = failure_transport.waiting();
        assert_eq!(1, refused.len(), "{name}");
        assert_eq!(None, header(&refused[0], "Body-Sign"), "{name}");

        work("failed", &failure_transport, &bus, &dispatcher);

        assert_eq!(1, handler.get_times_called(), "{name}");
        assert_eq!(
            vec![
                HANDLER_FAILED,
                INVALID_MESSAGE_SIGNATURE,
                INVALID_MESSAGE_SIGNATURE
            ],
            *throwables.lock().unwrap(),
            "{name}"
        );
    }
}

/// `serialize(['body' => '{"message":"forged"}', 'headers' => [...]])`.
fn forged_claim() -> php2rs_compatibility_tools::value::PhpString {
    let mut headers = PhpArray::new();
    headers.insert("type", Value::from("Unknown\\Missing\\MessageClass"));
    headers.insert(
        "X-Message-Stamp-Unknown\\Missing\\StampClass",
        Value::from("[{}]"),
    );
    let mut forged = PhpArray::new();
    forged.insert("body", Value::from("{\"message\":\"forged\"}"));
    forged.insert("headers", Value::Array(headers));
    serialize(&Value::Array(forged))
}

#[test]
fn testClaimCheckOverATransportThatSignsEveryMessage() {
    for (name, inner) in inner_serializers() {
        let pool = Pool::new();
        let serializer = claim_check(sign_all(&inner), &pool, 300);

        let forged_data = forged_claim();
        let forged = reference(
            "forged",
            forged_data.as_bytes(),
            "Unknown\\Missing\\MessageClass",
            None,
        );
        pool.restore([("forged".to_owned(), Value::from(forged_data))].into());
        let large = serializer
            .encode(&Envelope::new(message(&"a".repeat(1000)), Vec::new()))
            .unwrap();
        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer),
            vec![forged, large],
        );
        let failure_transport = DummyFailureTestSenderAndReceiver::new();
        assert_eq!(None, header(&transport.waiting()[1], "Body-Sign"), "{name}");

        let handler = DummyTestHandler::new(true);
        let bus = handling_bus(vec![("transport", serializer)], &handler);
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(1, 0),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let throwables = thrown_classes(&dispatcher);

        let requested: Arc<Mutex<Vec<String>>> = Arc::default();
        let recorder = Arc::clone(&requested);
        let autoloader = classes::spl_autoload_register(
            move |class| {
                recorder.lock().unwrap().push(class.to_owned());
                Ok(())
            },
            true,
        );
        work("transport", &transport, &bus, &dispatcher);
        classes::spl_autoload_unregister(autoloader);

        // the autoloader sees the classes of the tests that run at the same time too
        assert!(
            !requested.lock().unwrap().iter().any(|class| matches!(
                class.as_str(),
                "Unknown\\Missing\\MessageClass" | "Unknown\\Missing\\StampClass"
            )),
            "{name}"
        );
        assert_eq!(
            vec![INVALID_MESSAGE_SIGNATURE],
            *throwables.lock().unwrap(),
            "{name}"
        );
        assert_eq!(1, failure_transport.waiting().len(), "{name}");

        work("transport", &transport, &bus, &dispatcher);
        handler.set_should_throw(false);
        work("transport", &transport, &bus, &dispatcher);

        assert_eq!(2, handler.get_times_called(), "{name}");
        assert_eq!(
            vec![INVALID_MESSAGE_SIGNATURE, HANDLER_FAILED],
            *throwables.lock().unwrap(),
            "{name}"
        );
        assert_eq!(0, transport.waiting().len(), "{name}");
        assert_eq!(1, failure_transport.waiting().len(), "{name}");
    }
}

#[test]
fn testClaimThatCouldNotBeRetrievedIsRetriedFromAFailureTransportThatSignsEveryMessage() {
    for (name, inner) in inner_serializers() {
        let pool = Pool::new();
        let serializer = claim_check(sign_all(&inner), &pool, 300);
        let failure_serializer = accepting_unverified(&inner);

        let encoded = serializer
            .encode(&Envelope::new(message(&"a".repeat(1000)), Vec::new()))
            .unwrap();
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), vec![encoded]);
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(false);
        let bus = handling_bus(
            vec![("transport", serializer), ("failed", failure_serializer)],
            &handler,
        );
        let dispatcher = dispatcher_of(
            &[("transport", &transport, 0)],
            &["transport"],
            &failure_transport,
        );

        let claims = pool.take();
        work("transport", &transport, &bus, &dispatcher);

        assert_eq!(0, handler.get_times_called(), "{name}");
        let failed = failure_transport.waiting();
        assert_eq!(1, failed.len(), "{name}");
        assert!(signed_as_unverified(&failed[0]), "{name}");

        // messenger:failed:retry consumes the failure transport
        pool.restore(claims);
        work("failed", &failure_transport, &bus, &dispatcher);

        assert_eq!(1, handler.get_times_called(), "{name}");
        assert_eq!(0, failure_transport.waiting().len(), "{name}");
    }
}

#[test]
fn testMessageOfASignedTypeFromATransportThatDoesNotSerializeIsRetriedFromAFailureTransportThatSignsIt()
 {
    for (name, inner) in inner_serializers() {
        let transport = Arc::new(super::InMemoryTransport::new(None, None));
        let (failure_serializer, _) =
            collect(|| -> Serial { signing(Arc::clone(&inner), "signing-key") });
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );
        let handler = DummyTestHandler::new(true);
        let bus = bus_of(
            vec![("failed", failure_serializer)],
            vec![sending_to("transport", Arc::clone(&transport) as _)],
            handled_by(&handler),
        );
        let dispatcher = dispatcher_of(&[], &["transport"], &failure_transport);

        collect(|| {
            bus.dispatch(message("API"), Vec::new()).unwrap();
            run_worker(
                vec![("transport", Arc::clone(&transport) as Receiver)],
                &bus,
                &dispatcher,
                None,
            );
        });

        assert_eq!(1, handler.get_times_called(), "{name}");
        let failed = failure_transport.waiting();
        assert_eq!(1, failed.len(), "{name}");
        assert_signed(&failed[0], name);
        assert_eq!(None, header(&failed[0], "Sign-Trust"), "{name}");

        // messenger:failed:retry consumes the failure transport
        handler.set_should_throw(false);
        collect(|| work("failed", &failure_transport, &bus, &dispatcher));

        assert_eq!(2, handler.get_times_called(), "{name}");
        assert_eq!(0, failure_transport.waiting().len(), "{name}");
    }
}

#[test]
fn testClaimThatCannotBeRetrievedIsRetriedThenSentToTheFailureTransport() {
    // provideFailureTransportSerializersForClaims()
    for (name, failure_serializer) in [
        ("claim check", None),
        ("JSON", Some(json_serializer() as Serial)),
        ("PHP", Some(php_serializer() as Serial)),
    ] {
        let serializer = claim_check(json_serializer(), &Pool::new(), 100);
        let failure_serializer = failure_serializer.unwrap_or_else(|| Arc::clone(&serializer));
        let claim = reference("missing", b"", DUMMY_MESSAGE, None);

        let transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&serializer),
            vec![claim.clone()],
        );
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            Vec::new(),
        );

        let bus: Arc<dyn MessageBusInterface> = Arc::new(MessageBus::new(vec![decode_failed(
            vec![("transport", serializer)],
        )]));

        let errors: Arc<Mutex<Vec<(i64, String)>>> = Arc::default();
        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(2, 1000),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = Arc::clone(&errors);
        listen(
            &dispatcher,
            WorkerMessageFailedEvent::CLASS,
            move |event: &mut WorkerMessageFailedEvent| {
                seen.lock().unwrap().push((
                    RedeliveryStamp::get_retry_count_from_envelope(event.get_envelope()),
                    event
                        .get_throwable()
                        .message()
                        .to_string_lossy()
                        .into_owned(),
                ));
            },
        );

        run_while_waiting(&transport, &bus, &dispatcher);

        let expected: Vec<(i64, String)> = (0..3)
            .map(|count| (count, "Claim check \"missing\" was not found.".to_owned()))
            .collect();
        assert_eq!(expected, *errors.lock().unwrap(), "{name}");
        assert_eq!(0, transport.waiting().len(), "{name}");
        let failed_envelopes = failure_transport.waiting();
        assert_eq!(1, failed_envelopes.len(), "{name}");

        let decoded = failure_serializer.decode(&failed_envelopes[0]).unwrap();
        assert!(decoded.get_message().instance_of(DECODING_FAILED), "{name}");
        let encoded = failure_of(&decoded).encoded_envelope().unwrap();
        assert_eq!(body_of(&claim), body_of(encoded), "{name}");
        for (header_name, value) in headers_of(&claim).iter() {
            assert_eq!(
                Some(value),
                headers_of(encoded).get(header_name),
                "{name}: {header_name:?}"
            );
        }
    }
}

/// `assertClaimThatCouldNotBeRetrievedIsHandledOnItsOwnBus()`.
#[expect(
    clippy::too_many_lines,
    reason = "upstream's test, with its runWorkers closure"
)]
fn assert_claim_that_could_not_be_retrieved_is_handled_on_its_own_bus(
    name: &str,
    inner: SerializerClass,
    signed: bool,
    failure_serializer_class: Option<SerializerClass>,
    max_retries: i64,
) {
    let pool = Pool::new();
    let create_serializer = || {
        let inner = inner.create();
        claim_check(
            if signed {
                signing(inner, "signing-key")
            } else {
                inner
            },
            &pool,
            300,
        )
    };

    let encoded = create_serializer()
        .encode(&Envelope::new(
            message(&"a".repeat(1000)),
            vec![Arc::new(BusNameStamp::new("command.bus"))],
        ))
        .unwrap();
    let mut queues = (vec![encoded], Vec::new());
    let calls = Arc::new(AtomicI64::new(0));
    let handled: Arc<Mutex<Vec<Envelope>>> = Arc::default();

    let mut run_workers = |message_limit: usize| {
        let serializer = create_serializer();
        let failure_serializer = failure_serializer_class
            .map_or_else(|| Arc::clone(&serializer), SerializerClass::create);
        let transport =
            SerializingFailureTestSenderAndReceiver::new(Arc::clone(&serializer), queues.0.clone());
        let failure_transport = SerializingFailureTestSenderAndReceiver::new(
            Arc::clone(&failure_serializer),
            queues.1.clone(),
        );
        let bus_named = |bus_name: &str, handle: Middleware| -> Arc<dyn MessageBusInterface> {
            Arc::new(MessageBus::new(vec![
                Arc::new(AddBusNameStampMiddleware::new(bus_name)),
                decode_failed(vec![
                    ("transport", Arc::clone(&serializer)),
                    ("failed", Arc::clone(&failure_serializer)),
                ]),
                Arc::new(FailedMessageProcessingMiddleware::new(None)),
                handle,
            ]))
        };
        let counter = Arc::clone(&calls);
        let command_bus = bus_named(
            "command.bus",
            Arc::new(HandleMessageMiddleware::new(
                handlers(vec![(
                    DUMMY_MESSAGE,
                    vec![closure_handler(move |_| {
                        counter.fetch_add(1, Ordering::SeqCst);
                        Ok(Value::Null)
                    })],
                )]),
                false,
                None,
            )),
        );
        let event_bus = bus_named(
            "event.bus",
            Arc::new(HandleMessageMiddleware::new(
                handlers(Vec::new()),
                true,
                None,
            )),
        );
        let bus: Arc<dyn MessageBusInterface> = Arc::new(RoutableMessageBus::new(
            service_map(vec![
                ("command.bus", command_bus),
                ("event.bus", Arc::clone(&event_bus)),
            ]),
            Some(event_bus),
        ));

        let dispatcher = failure_dispatcher(
            Arc::clone(&transport) as _,
            retry_strategy(max_retries, 0),
            Arc::clone(&failure_transport) as _,
            1,
        );
        let seen = handled_envelopes(&dispatcher);

        for _ in 0..message_limit {
            let receivers: Vec<(&str, Receiver)> =
                [("transport", &transport), ("failed", &failure_transport)]
                    .into_iter()
                    .filter(|(_, receiver)| !receiver.waiting().is_empty())
                    .map(|(name, receiver)| (name, Arc::clone(receiver) as Receiver))
                    .collect();
            if receivers.is_empty() {
                break;
            }
            run_worker(receivers, &bus, &dispatcher, None);
        }

        handled.lock().unwrap().append(&mut seen.lock().unwrap());
        queues = (transport.waiting(), failure_transport.waiting());
    };

    let claims = pool.take();
    run_workers(1);

    assert_eq!(0, handled.lock().unwrap().len(), "{name}");

    pool.restore(claims);
    run_workers(10);

    assert_eq!(1, calls.load(Ordering::SeqCst), "{name}");
    let handled = handled.lock().unwrap();
    assert_eq!(1, handled.len(), "{name}");
    assert_eq!(
        Some("command.bus".to_owned()),
        bus_name(&handled[0]),
        "{name}"
    );
    assert_eq!((0, 0), (queues.0.len(), queues.1.len()), "{name}");
}

#[test]
fn testClaimThatCouldNotBeRetrievedIsHandledOnItsOwnBus() {
    // provideClaimsThatCannotBeRetrievedUntilThePoolIsBack()
    for (name, inner) in [
        ("JSON, retried", SerializerClass::Json),
        ("PHP, retried", SerializerClass::Php),
    ] {
        assert_claim_that_could_not_be_retrieved_is_handled_on_its_own_bus(
            name, inner, false, None, 1,
        );
    }
}

#[test]
fn testClaimSignedPerMessageTypeThatCouldNotBeRetrievedIsHandledOnItsOwnBus() {
    use SerializerClass::{Json, Php};
    // provideClaimsSignedPerMessageTypeThatCannotBeRetrievedUntilThePoolIsBack()
    for (name, inner, failure_serializer_class, max_retries) in [
        ("JSON, retried", Json, None, 1),
        ("JSON, from the failure transport", Json, None, 0),
        ("PHP, retried", Php, None, 1),
        ("PHP, from the failure transport", Php, None, 0),
        ("JSON, from a PHP failure transport", Json, Some(Php), 0),
        ("PHP, from a JSON failure transport", Php, Some(Json), 0),
    ] {
        collect(|| {
            assert_claim_that_could_not_be_retrieved_is_handled_on_its_own_bus(
                name,
                inner,
                true,
                failure_serializer_class,
                max_retries,
            );
        });
    }
}
