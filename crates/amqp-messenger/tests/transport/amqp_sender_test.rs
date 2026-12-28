//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpSenderTest.php.
//!
//! The mock connection keeps the arguments of each `publish()` call; the
//! tests check them after `send()`, where upstream checks them in
//! `with()` (and `$this->callback()`).
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpSenderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{AMQP_NOPARAM, AmqpEnvelope, AmqpExceptionClass};
use php2rs_rustfony_amqp_messenger::transport::{
    AmqpPriorityStamp, AmqpReceivedStamp, AmqpSender, AmqpStamp, BatchMessage,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, Result, downcast,
};
use symfony_messenger::stamp::{
    CausationStamp, CorrelationStamp, DelayStamp, MessageIdStamp, RedeliveryStamp,
    SentToFailureTransportStamp, Stamp, TransportMessageIdStamp, stamp,
};
use symfony_messenger::transport::sender::{KeyedEnvelopes, SenderInterface};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockSerializer, MockTransportConnection, Published, amqp_exception,
    dummy, lock, map,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// `['body' => '...', 'headers' => ['type' => DummyMessage::class]]`.
fn encoded() -> PhpArray {
    map(vec![
        ("body", Value::from("...")),
        ("headers", Value::Array(type_headers())),
    ])
}

fn type_headers() -> PhpArray {
    map(vec![("type", Value::from(DUMMY_MESSAGE))])
}

fn message() -> Envelope {
    Envelope::new(dummy("Oy"), Vec::new())
}

/// A serializer whose `encode()` is called once and gives `encoded`.
fn serializer(encoded: PhpArray) -> Arc<MockSerializer> {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(move |_| Ok(encoded.clone()));
    serializer.mock.on("encode", Expect::once());
    Arc::new(serializer)
}

fn send(
    envelope: Envelope,
    encoded: PhpArray,
    connection: &Arc<MockTransportConnection>,
) -> (Result<Envelope>, Published) {
    connection.on("publish", Expect::once());
    let sender = AmqpSender::new(connection.connection(), Some(serializer(encoded)));
    let result = sender.send(envelope);
    let published = lock(&connection.published)
        .first()
        .cloned()
        .expect("publish() was called");
    (result, published)
}

fn attribute(stamp: &AmqpStamp, key: &str) -> Option<Value> {
    stamp.get_attributes().get(&Key::from(key)).cloned()
}

/// A received message: `$amqpEnvelope`, received from `original_queue`.
fn received(amqp_envelope: AmqpEnvelope, stamps: Vec<Stamp>) -> Envelope {
    let mut all: Vec<Stamp> = vec![stamp(AmqpReceivedStamp::new(
        amqp_envelope,
        "original_queue",
    ))];
    all.extend(stamps);
    Envelope::new(dummy("Oy"), all)
}

fn routing_key_envelope() -> AmqpEnvelope {
    AmqpEnvelope {
        routing_key: "original_routing_key".to_owned(),
        ..AmqpEnvelope::default()
    }
}

fn redelivery(retry_count: i64) -> Stamp {
    stamp(RedeliveryStamp::new(retry_count, None))
}

fn sent_to_failure() -> Stamp {
    stamp(SentToFailureTransportStamp::new("async"))
}

#[test]
fn testItSendsTheEncodedMessage() {
    let connection = MockTransportConnection::new();
    let (result, (body, headers, _, _)) = send(message(), encoded(), &connection);
    result.unwrap();
    assert_eq!(PhpString::from("..."), body);
    assert_eq!(type_headers(), headers);
}

#[test]
fn testItSendsTheEncodedMessageUsingARoutingKey() {
    let amqp_stamp = AmqpStamp::new(Some("rk".to_owned()), AMQP_NOPARAM, PhpArray::new());
    let envelope = message().with([stamp(amqp_stamp.clone())]);

    let connection = MockTransportConnection::new();
    let (result, (body, headers, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(PhpString::from("..."), body);
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    assert_eq!(Some(amqp_stamp), published);
}

#[test]
fn testItSendsTheEncodedMessageWithoutHeaders() {
    let connection = MockTransportConnection::new();
    let (result, (body, headers, _, _)) = send(
        message(),
        map(vec![("body", Value::from("..."))]),
        &connection,
    );
    result.unwrap();
    assert_eq!(PhpString::from("..."), body);
    assert_eq!(PhpArray::new(), headers);
}

#[test]
fn testItSendsWithDelay() {
    let envelope = message().with([stamp(DelayStamp::new(1000))]);

    let connection = MockTransportConnection::new();
    let (result, (_, headers, delay, _)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(type_headers(), headers);
    assert_eq!(1000, delay);
}

#[test]
fn testItSendsWithPriority() {
    let envelope = message().with([stamp(AmqpPriorityStamp::new(255))]);

    let connection = MockTransportConnection::new();
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    assert_eq!(
        Some(Value::Int(255)),
        attribute(&published.unwrap(), "priority")
    );
}

#[test]
fn testContentTypeHeaderIsMovedToAttribute() {
    let mut encoded = encoded();
    encoded.insert(
        "headers",
        Value::Array(map(vec![
            ("type", Value::from(DUMMY_MESSAGE)),
            ("Content-Type", Value::from("application/json")),
        ])),
    );

    let connection = MockTransportConnection::new();
    let (result, (_, headers, delay, published)) = send(message(), encoded, &connection);
    result.unwrap();
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    assert_eq!(
        Some(AmqpStamp::new(
            None,
            AMQP_NOPARAM,
            map(vec![("content_type", Value::from("application/json"))])
        )),
        published
    );
}

#[test]
fn testContentTypeHeaderDoesNotOverwriteAttribute() {
    let amqp_stamp = AmqpStamp::new(
        Some("rk".to_owned()),
        AMQP_NOPARAM,
        map(vec![("content_type", Value::from("custom"))]),
    );
    let envelope = message().with([stamp(amqp_stamp.clone())]);
    let mut encoded = encoded();
    encoded.insert(
        "headers",
        Value::Array(map(vec![
            ("type", Value::from(DUMMY_MESSAGE)),
            ("Content-Type", Value::from("application/json")),
        ])),
    );

    let connection = MockTransportConnection::new();
    let (result, (_, headers, delay, published)) = send(envelope, encoded, &connection);
    result.unwrap();
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    assert_eq!(Some(amqp_stamp), published);
}

#[test]
fn testItThrowsATransportExceptionIfItCannotSendTheMessage() {
    let connection = MockTransportConnection::new();
    connection.on(
        "publish",
        Expect::once().throws(amqp_exception(AmqpExceptionClass::Exception, "")),
    );
    let sender = AmqpSender::new(connection.connection(), Some(serializer(encoded())));

    let e = sender.send(message()).unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    let (body, headers, _, _) = lock(&connection.published)[0].clone();
    assert_eq!(PhpString::from("..."), body);
    assert_eq!(type_headers(), headers);
}

#[test]
fn testTransportMessageIdStampIsCreatedIfMessageIdIsSet() {
    let id = "01946fcb-4bcb-7aa7-9727-dac1c0374443";
    let amqp_stamp = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("message_id", Value::from(id))]),
    );
    let envelope = message().with([stamp(amqp_stamp.clone())]);

    let connection = MockTransportConnection::new();
    let (result, (_, headers, delay, published)) = send(envelope, encoded(), &connection);
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    assert_eq!(Some(amqp_stamp), published);

    let returned_envelope = result.unwrap();
    let transport_message_id_stamp = returned_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::from(id), transport_message_id_stamp.get_id());
}

#[test]
fn testTransportMessageIdStampIsNotCreatedIfMessageIdIsNotSet() {
    let amqp_stamp = AmqpStamp::new(None, AMQP_NOPARAM, PhpArray::new());
    let envelope = message().with([stamp(amqp_stamp.clone())]);

    let connection = MockTransportConnection::new();
    let (result, (_, _, _, published)) = send(envelope, encoded(), &connection);
    assert_eq!(Some(amqp_stamp), published);

    let returned_envelope = result.unwrap();
    assert!(
        returned_envelope
            .last(TransportMessageIdStamp::CLASS)
            .is_none()
    );
}

#[test]
fn testDoNotUseRetryRoutingKeyWhenSendingToFailureTransport() {
    let envelope = received(
        routing_key_envelope(),
        vec![redelivery(0), sent_to_failure()],
    );

    let connection = MockTransportConnection::new();
    let (result, (_, headers, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    let published = published.unwrap();
    // The routing key must NOT be the original queue name
    assert_ne!(Some("original_queue"), published.get_routing_key());
    assert!(!published.is_retry_attempt());
}

#[test]
fn testItRetriesToTheOriginalQueueOfTheTransportTheMessageWasReceivedFrom() {
    let envelope = received(
        routing_key_envelope(),
        vec![redelivery(1), stamp(DelayStamp::new(1000))],
    );

    let connection =
        MockTransportConnection::new().with_queue_names(&["other_queue", "original_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(1000, delay);
    let published = published.unwrap();
    assert_eq!(Some("original_queue"), published.get_routing_key());
    assert!(published.is_retry_attempt());
}

#[test]
fn testItDoesNotResendTheStampHeadersOfTheReceivedMessage() {
    let amqp_envelope = AmqpEnvelope {
        headers: map(vec![
            ("type", Value::from("OldType")),
            ("X-Message-Stamp-Foo", Value::from("[{}]")),
            ("x-custom", Value::from("bar")),
        ]),
        ..AmqpEnvelope::default()
    };
    let envelope = received(amqp_envelope, vec![redelivery(1)]);

    let connection = MockTransportConnection::new().with_queue_names(&["original_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    let Some(Value::Array(stamp_headers)) = attribute(&published.unwrap(), "headers") else {
        panic!("no headers attribute");
    };
    let mut headers = stamp_headers;
    for (k, v) in type_headers().iter() {
        headers.insert(k.clone(), v.clone());
    }

    assert!(headers.get(&Key::from("X-Message-Stamp-Foo")).is_none());
    assert_eq!(
        Some(&Value::from("bar")),
        headers.get(&Key::from("x-custom"))
    );
    assert_eq!(
        Some(&Value::from(DUMMY_MESSAGE)),
        headers.get(&Key::from("type"))
    );
}

#[test]
fn testItKeepsTheReceivedRoutingKeyWhenSendingToTheTransportTheMessageWasReceivedFrom() {
    let envelope = received(routing_key_envelope(), vec![]);

    let connection = MockTransportConnection::new().with_queue_names(&["original_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    let published = published.unwrap();
    assert_eq!(Some("original_routing_key"), published.get_routing_key());
    assert!(!published.is_retry_attempt());
}

/// `assertRoutingKeyWhenSendingToAnotherTransport($expectedRoutingKey, $stamps)`.
fn assert_routing_key_when_sending_to_another_transport(
    expected_routing_key: Option<&str>,
    stamps: Vec<Stamp>,
) {
    let amqp_envelope = AmqpEnvelope {
        routing_key: "original_routing_key".to_owned(),
        content_type: Some("application/x-original".to_owned()),
        ..AmqpEnvelope::default()
    };
    let envelope = received(amqp_envelope, stamps);

    let connection = MockTransportConnection::new().with_queue_names(&["other_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    let published = published.unwrap();
    assert_eq!(expected_routing_key, published.get_routing_key());
    assert!(!published.is_retry_attempt());
    assert_eq!(
        Some(Value::from("application/x-original")),
        attribute(&published, "content_type")
    );
}

fn routing_key_stamp() -> Stamp {
    stamp(AmqpStamp::new(
        Some("explicit_routing_key".to_owned()),
        AMQP_NOPARAM,
        PhpArray::new(),
    ))
}

#[test]
fn testItDoesNotReuseTheReceivedRoutingKeyWhenSendingToAnotherTransport() {
    assert_routing_key_when_sending_to_another_transport(None, vec![]);
    assert_routing_key_when_sending_to_another_transport(None, vec![redelivery(1)]);
    assert_routing_key_when_sending_to_another_transport(
        None,
        vec![redelivery(0), sent_to_failure()],
    );
}

#[test]
fn testAnExplicitRoutingKeyIsUsedWhenSendingAReceivedMessageToAnotherTransport() {
    assert_routing_key_when_sending_to_another_transport(
        Some("explicit_routing_key"),
        vec![routing_key_stamp()],
    );
    assert_routing_key_when_sending_to_another_transport(
        Some("explicit_routing_key"),
        vec![routing_key_stamp(), redelivery(1)],
    );
    assert_routing_key_when_sending_to_another_transport(
        Some("explicit_routing_key"),
        vec![routing_key_stamp(), redelivery(0), sent_to_failure()],
    );
}

/// `assertExpirationWhenSending($expectedExpiration, $queueNames, $stamps)`.
fn assert_expiration_when_sending(
    expected_expiration: Option<&str>,
    queue_names: &[&str],
    stamps: Vec<Stamp>,
) {
    let amqp_envelope = AmqpEnvelope {
        expiration: Some("60000".to_owned()),
        ..AmqpEnvelope::default()
    };
    let envelope = received(amqp_envelope, stamps);

    let connection = MockTransportConnection::new().with_queue_names(queue_names);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    assert_eq!(
        expected_expiration.map_or(Value::Null, Value::from),
        attribute(&published.unwrap(), "expiration").unwrap_or(Value::Null)
    );
}

#[test]
fn testItDoesNotReuseTheReceivedExpirationWhenSendingToAnotherTransport() {
    assert_expiration_when_sending(None, &["other_queue"], vec![]);
    assert_expiration_when_sending(None, &["other_queue"], vec![redelivery(1)]);
    assert_expiration_when_sending(
        None,
        &["other_queue"],
        vec![redelivery(0), sent_to_failure()],
    );
}

#[test]
fn testAnExplicitExpirationIsUsedWhenSendingAReceivedMessageToAnotherTransport() {
    let amqp_stamp = || {
        stamp(AmqpStamp::new(
            None,
            AMQP_NOPARAM,
            map(vec![("expiration", Value::from("300000"))]),
        ))
    };

    assert_expiration_when_sending(Some("300000"), &["other_queue"], vec![amqp_stamp()]);
    assert_expiration_when_sending(
        Some("300000"),
        &["other_queue"],
        vec![amqp_stamp(), redelivery(0), sent_to_failure()],
    );
}

#[test]
fn testItKeepsTheReceivedExpirationWhenSendingToTheTransportTheMessageWasReceivedFrom() {
    assert_expiration_when_sending(Some("60000"), &["original_queue"], vec![]);
    assert_expiration_when_sending(Some("60000"), &["original_queue"], vec![redelivery(1)]);
}

#[test]
fn testItDoesNotRepublishAReceivedZeroPriorityOnRetry() {
    let envelope = received(AmqpEnvelope::default(), vec![redelivery(0)]);

    let connection = MockTransportConnection::new().with_queue_names(&["original_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    let published = published.unwrap();
    assert_eq!(Some("original_queue"), published.get_routing_key());
    assert!(published.is_retry_attempt());
    assert_eq!(None, attribute(&published, "priority"));
}

#[test]
fn testItRepublishesAnExplicitZeroPriorityOnRetry() {
    let amqp_envelope = AmqpEnvelope {
        priority: 5,
        ..AmqpEnvelope::default()
    };
    let envelope = Envelope::new(
        dummy("Oy"),
        vec![
            stamp(AmqpPriorityStamp::new(0)),
            stamp(AmqpReceivedStamp::new(amqp_envelope, "original_queue")),
            redelivery(0),
        ],
    );

    let connection = MockTransportConnection::new().with_queue_names(&["original_queue"]);
    let (result, (_, _, delay, published)) = send(envelope, encoded(), &connection);
    result.unwrap();
    assert_eq!(0, delay);
    let published = published.unwrap();
    assert!(published.is_retry_attempt());
    assert_eq!(Some(Value::Int(0)), attribute(&published, "priority"));
}

fn message_id(id: &str) -> Stamp {
    stamp(MessageIdStamp::new(id))
}

fn correlation_id(id: &str) -> Stamp {
    stamp(CorrelationStamp::new(id))
}

/// `$envelope->last(TransportMessageIdStamp::class)?->getId()`.
fn transport_message_id(envelope: &Envelope) -> Option<Value> {
    envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .map(|stamp| stamp.get_id().clone())
}

#[test]
fn testIdentityStampsSetTheNativeProperties() {
    let envelope = message().with([
        message_id("message-id"),
        correlation_id("correlation-id"),
        stamp(CausationStamp::new("causation-id")),
    ]);

    let connection = MockTransportConnection::new();
    let (sent, (body, headers, delay, amqp_stamp)) = send(envelope, encoded(), &connection);

    assert_eq!(PhpString::from("..."), body);
    assert_eq!(type_headers(), headers);
    assert_eq!(0, delay);
    assert_eq!(
        Some(AmqpStamp::new(
            None,
            AMQP_NOPARAM,
            map(vec![
                ("message_id", Value::from("message-id")),
                ("correlation_id", Value::from("correlation-id")),
            ])
        )),
        amqp_stamp
    );
    assert_eq!(
        Some(Value::from("message-id")),
        transport_message_id(&sent.unwrap())
    );
}

#[test]
fn testAmqpStampAttributesWinOverIdentityStamps() {
    let amqp_stamp = AmqpStamp::new(
        Some("rk".to_owned()),
        AMQP_NOPARAM,
        map(vec![
            ("message_id", Value::from("amqp-message-id")),
            ("correlation_id", Value::from("amqp-correlation-id")),
        ]),
    );
    let envelope = message().with([
        stamp(amqp_stamp.clone()),
        message_id("message-id"),
        correlation_id("correlation-id"),
    ]);

    let connection = MockTransportConnection::new();
    let (sent, (_, _, _, published)) = send(envelope, encoded(), &connection);

    assert_eq!(Some(amqp_stamp), published);
    assert_eq!(
        Some(Value::from("amqp-message-id")),
        transport_message_id(&sent.unwrap())
    );
}

#[test]
fn testIdentityStampsLongerThanAmqpAllowsDoNotSetTheNativeProperties() {
    let id = "m".repeat(255);
    let envelope = message().with([message_id(&id), correlation_id(&"c".repeat(256))]);

    let connection = MockTransportConnection::new();
    let (sent, (_, _, _, published)) = send(envelope, encoded(), &connection);
    sent.unwrap();

    assert_eq!(
        Some(AmqpStamp::new(
            None,
            AMQP_NOPARAM,
            map(vec![("message_id", Value::from(id.as_str()))])
        )),
        published
    );
}

#[test]
fn testRetryKeepsTheIdentityOfTheMessage() {
    let amqp_envelope = AmqpEnvelope {
        correlation_id: Some("correlation-id".to_owned()),
        ..AmqpEnvelope::default()
    };
    let envelope = received(
        amqp_envelope,
        vec![
            redelivery(1),
            message_id("message-id"),
            correlation_id("correlation-id"),
        ],
    );

    let connection = MockTransportConnection::new().with_queue_names(&["original_queue"]);
    let (sent, (_, _, _, published)) = send(envelope, encoded(), &connection);

    let published = published.expect("an AmqpStamp");
    assert!(published.is_retry_attempt());
    assert_eq!(
        Some(Value::from("message-id")),
        attribute(&published, "message_id")
    );
    assert_eq!(
        Some(Value::from("correlation-id")),
        attribute(&published, "correlation_id")
    );
    assert_eq!(
        Some(Value::from("message-id")),
        transport_message_id(&sent.unwrap())
    );
}

/// `sendBatch($envelopes)` with a serializer that gives `encoded`.
fn send_batch(
    envelopes: KeyedEnvelopes,
    serializer: MockSerializer,
    connection: &Arc<MockTransportConnection>,
) -> Result<KeyedEnvelopes> {
    AmqpSender::new(connection.connection(), Some(Arc::new(serializer)))
        .as_batch_sender()
        .expect("a BatchSenderInterface")
        .send_batch(envelopes)
}

#[test]
fn testSendBatch() {
    let amqp_stamp = AmqpStamp::new(
        Some("rk".to_owned()),
        AMQP_NOPARAM,
        map(vec![("message_id", Value::from("id-b"))]),
    );
    let envelopes = vec![
        (
            Key::from("a"),
            Envelope::new(dummy("a"), vec![stamp(DelayStamp::new(500))]),
        ),
        (
            Key::from("b"),
            Envelope::new(dummy("b"), vec![stamp(amqp_stamp.clone())]),
        ),
    ];

    let connection = MockTransportConnection::new()
        .on("publish", Expect::never())
        .on("publishBatch", Expect::once());

    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|envelope| {
        let text = envelope
            .get_message()
            .properties()
            .values()
            .next()
            .map(|v| {
                php2rs_compatibility_tools::value::ops::to_string(v)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .expect("the message's text");
        Ok(map(vec![
            ("body", Value::from(format!("body {text}"))),
            ("headers", Value::Array(type_headers())),
        ]))
    });

    let sent = send_batch(envelopes.clone(), serializer, &connection).unwrap();

    let expected = |body: &str, delay_in_ms, amqp_stamp| BatchMessage {
        body: PhpString::from(body),
        headers: type_headers(),
        delay_in_ms,
        amqp_stamp,
    };
    assert_eq!(
        vec![vec![
            (Key::from("a"), expected("body a", 500, None)),
            (Key::from("b"), expected("body b", 0, Some(amqp_stamp))),
        ]],
        *lock(&connection.published_batches)
    );
    assert_eq!(2, sent.len());
    assert_eq!(Key::from("a"), sent[0].0);
    assert_eq!(Key::from("b"), sent[1].0);
    assert!(Arc::ptr_eq(
        envelopes[0].1.get_message(),
        sent[0].1.get_message()
    ));
    assert_eq!(Some(Value::from("id-b")), transport_message_id(&sent[1].1));
}

fn plain_serializer() -> MockSerializer {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|_| Ok(map(vec![("body", Value::from("..."))])));
    serializer
}

#[test]
fn testSendBatchTellsWhichMessagesWereSent() {
    let envelopes = vec![
        (Key::from("a"), Envelope::new(dummy("a"), Vec::new())),
        (Key::from("b"), Envelope::new(dummy("b"), Vec::new())),
    ];

    let connection = MockTransportConnection::new();
    let exception = MessengerException::new(ExceptionClass::Transport, "Nacked.").into_throwable();
    *lock(&connection.batch_exceptions) = vec![(Key::from("b"), Arc::clone(&exception))];

    let Err(e) = send_batch(envelopes.clone(), plain_serializer(), &connection) else {
        panic!("An exception should have been thrown.");
    };
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");

    let sent = e.get_envelopes();
    assert_eq!(1, sent.len());
    assert_eq!(Key::from("a"), sent[0].0);
    assert!(Arc::ptr_eq(
        envelopes[0].1.get_message(),
        sent[0].1.get_message()
    ));
    let exceptions = e.get_exceptions();
    assert_eq!(1, exceptions.len());
    assert_eq!(Key::from("b"), exceptions[0].0);
    assert!(Arc::ptr_eq(&exception, &exceptions[0].1));
}

#[test]
fn testItConvertsAmqpExceptionDuringSendBatchIntoTransportException() {
    let connection = MockTransportConnection::new().on(
        "publishBatch",
        Expect::any().throws(amqp_exception(
            AmqpExceptionClass::Exception,
            "Could not connect to the AMQP server.",
        )),
    );

    let envelopes = vec![(Key::from(0), Envelope::new(dummy("a"), Vec::new()))];
    let Err(e) = send_batch(envelopes, plain_serializer(), &connection) else {
        panic!("An exception should have been thrown.");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        "Could not connect to the AMQP server.",
        e.message().to_string_lossy()
    );
}
