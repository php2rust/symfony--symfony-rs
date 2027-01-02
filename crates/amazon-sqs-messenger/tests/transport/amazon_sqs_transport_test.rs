//! Port of Symfony\Component\Messenger\Bridge\AmazonSqs\Tests\Transport\AmazonSqsTransportTest.php.
//!
//! Upstream: symfony/amazon-sqs-messenger Tests/Transport/AmazonSqsTransportTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amazon_sqs_messenger::transport::{
    AmazonSqsReceivedStamp, AmazonSqsTransport, SqsEnvelope,
};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{
    BatchSendFailedException, ExceptionClass, MessengerException, Result, Throwable, downcast,
};
use symfony_messenger::stamp::{RedeliveryStamp, SentForRetryStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, MessageCountAwareInterface, ReceiverInterface,
};
use symfony_messenger::transport::sender::{BatchSenderInterface, KeyedEnvelopes, SenderInterface};
use symfony_messenger::transport::{SetupableTransportInterface, TransportInterface};

use crate::support::{
    Expect, MockConnection, MockSerializer, aws_thrown, dummy, http_exception, lock, map,
    map_value, network_exception, std_class,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// `$this->createMock(AmazonSqsReceiver::class)`.
struct MockReceiver {
    mock: crate::support::Mock,
    envelopes: Mutex<Vec<Envelope>>,
    message_count: i64,
}

impl MockReceiver {
    fn new() -> Self {
        Self {
            mock: crate::support::Mock::new("AmazonSqsReceiver", |_| Value::Null),
            envelopes: Mutex::new(Vec::new()),
            message_count: 0,
        }
    }
}

impl ReceiverInterface for MockReceiver {
    fn get(&self, _fetch_size: Option<i64>) -> Result<Vec<Envelope>> {
        self.mock.call("get", &[])?;
        Ok(lock(&self.envelopes).clone())
    }

    fn ack(&self, envelope: &Envelope) -> Result<()> {
        self.mock.call("ack", &[envelope_id(envelope)]).map(|_| ())
    }

    fn reject(&self, envelope: &Envelope) -> Result<()> {
        self.mock
            .call("reject", &[envelope_id(envelope)])
            .map(|_| ())
    }

    fn as_message_count_aware(&self) -> Option<&dyn MessageCountAwareInterface> {
        Some(self)
    }
}

impl MessageCountAwareInterface for MockReceiver {
    fn get_message_count(&self) -> Result<i64> {
        self.mock.call("getMessageCount", &[])?;
        Ok(self.message_count)
    }
}

/// `$this->createMock(SenderInterface::class)`: its `send()` gives the
/// envelope back.
struct MockSender {
    mock: crate::support::Mock,
    /// `AmazonSqsSender` is a `BatchSenderInterface`.
    batch: bool,
}

impl SenderInterface for MockSender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        self.mock.call("send", &[envelope_id(&envelope)])?;
        Ok(envelope)
    }

    fn class(&self) -> String {
        "SenderInterface".to_owned()
    }

    fn as_batch_sender(&self) -> Option<&dyn BatchSenderInterface> {
        self.batch.then_some(self)
    }
}

impl BatchSenderInterface for MockSender {
    fn send_batch(&self, envelopes: KeyedEnvelopes) -> Result<KeyedEnvelopes> {
        let ids = envelopes.iter().map(|(_, envelope)| envelope_id(envelope));
        self.mock
            .call("sendBatch", &[Value::Array(PhpArray::list(ids))])?;
        Ok(envelopes)
    }
}

/// An envelope as a mock argument: the address of its message, to check
/// `with($envelope)`.
fn envelope_id(envelope: &Envelope) -> Value {
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_wrap,
        reason = "the address identifies the object"
    )]
    Value::Int(Arc::as_ptr(envelope.get_message()).cast::<()>() as usize as i64)
}

fn get_transport(
    serializer: Option<Arc<MockSerializer>>,
    connection: Option<Arc<MockConnection>>,
    receiver: Option<Arc<MockReceiver>>,
    sender: Option<Arc<MockSender>>,
    handle_retries: bool,
) -> AmazonSqsTransport {
    let serializer = serializer.unwrap_or_else(|| Arc::new(MockSerializer::new()));
    let connection = connection.unwrap_or_else(MockConnection::new);

    AmazonSqsTransport::new(
        connection.connection(),
        Some(serializer),
        receiver.map(|receiver| receiver as Arc<dyn ReceiverInterface>),
        sender.map(|sender| sender as Arc<dyn SenderInterface>),
        handle_retries,
    )
}

fn transport_with_connection(connection: &Arc<MockConnection>) -> AmazonSqsTransport {
    get_transport(None, Some(Arc::clone(connection)), None, None, true)
}

fn is_transport(_: &dyn TransportInterface) -> bool {
    true
}

fn is_message_count_aware(_: &dyn MessageCountAwareInterface) -> bool {
    true
}

#[test]
fn testItIsATransport() {
    let transport = get_transport(None, None, None, None, true);

    assert!(is_transport(&transport));
}

#[test]
fn testWorkerAcknowledgementKeepsTheOriginalWhenSqsHandlesRetries() {
    let receiver = Arc::new(MockReceiver::new());
    let transport = get_transport(None, None, Some(Arc::clone(&receiver)), None, false);
    let envelope = Envelope::new(std_class(), vec![stamp(SentForRetryStamp::new(true))]);

    receiver.mock.on("ack", Expect::never());
    receiver
        .mock
        .on("reject", Expect::once().with(vec![envelope_id(&envelope)]));

    transport.ack(&envelope).unwrap();
}

#[test]
fn testReceivesMessages() {
    let decoded_message = dummy("Decoded.");
    let message = Arc::clone(&decoded_message);
    let mut serializer = MockSerializer::new();
    serializer.decode = Box::new(move |_| Ok(Envelope::new(Arc::clone(&message), Vec::new())));
    serializer.mock.on(
        "decode",
        Expect::once().with(vec![map_value(vec![
            ("body", Value::from("body")),
            ("headers", map_value(vec![("my", Value::from("header"))])),
        ])]),
    );

    let connection = MockConnection::new().with_envelopes(vec![SqsEnvelope {
        id: "5".to_owned(),
        body: PhpString::from("body"),
        headers: map(vec![("my", Value::from("header"))]),
        system_attributes: PhpArray::new(),
    }]);

    let transport = get_transport(
        Some(Arc::new(serializer)),
        Some(connection),
        None,
        None,
        true,
    );

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
}

#[test]
fn testTransportIsAMessageCountAware() {
    let transport = get_transport(None, None, None, None, true);

    assert!(is_message_count_aware(&transport));
}

#[test]
fn testItCanGetMessagesViaTheReceiver() {
    let receiver = Arc::new(MockReceiver::new());
    receiver.mock.on("get", Expect::once());
    let envelopes = vec![
        Envelope::new(std_class(), Vec::new()),
        Envelope::new(std_class(), Vec::new()),
    ];
    lock(&receiver.envelopes).clone_from(&envelopes);
    let transport = get_transport(None, None, Some(receiver), None, true);
    let actual = transport.get(None).unwrap();
    assert_eq!(envelopes.len(), actual.len());
    for (expected, actual) in envelopes.iter().zip(&actual) {
        assert!(Arc::ptr_eq(expected.get_message(), actual.get_message()));
    }
}

#[test]
fn testItCanAcknowledgeAMessageViaTheReceiver() {
    let receiver = Arc::new(MockReceiver::new());
    let envelope = Envelope::new(std_class(), Vec::new());
    receiver
        .mock
        .on("ack", Expect::once().with(vec![envelope_id(&envelope)]));
    let transport = get_transport(None, None, Some(receiver), None, true);
    transport.ack(&envelope).unwrap();
}

#[test]
fn testItCanRejectAMessageViaTheReceiver() {
    let receiver = Arc::new(MockReceiver::new());
    let envelope = Envelope::new(std_class(), Vec::new());
    receiver
        .mock
        .on("reject", Expect::once().with(vec![envelope_id(&envelope)]));
    let transport = get_transport(None, None, Some(receiver), None, true);
    transport.reject(&envelope).unwrap();
}

#[test]
fn testItCanGetMessageCountViaTheReceiver() {
    let mut receiver = MockReceiver::new();
    let message_count = 15;
    receiver.message_count = message_count;
    receiver.mock.on("getMessageCount", Expect::once());
    let transport = get_transport(None, None, Some(Arc::new(receiver)), None, true);
    assert_eq!(message_count, transport.get_message_count().unwrap());
}

fn sender() -> Arc<MockSender> {
    Arc::new(MockSender {
        mock: crate::support::Mock::new("SenderInterface", |_| Value::Null),
        batch: false,
    })
}

fn batch_sender() -> Arc<MockSender> {
    Arc::new(MockSender {
        mock: crate::support::Mock::new("AmazonSqsSender", |_| Value::Null),
        batch: true,
    })
}

/// The keys and the messages of a batch, to compare two with `===`.
fn batch_ids(envelopes: &[(Key, Envelope)]) -> Vec<(Key, Value)> {
    envelopes
        .iter()
        .map(|(key, envelope)| (key.clone(), envelope_id(envelope)))
        .collect()
}

#[test]
fn testItCanSendABatchViaTheSender() {
    let sender = batch_sender();
    let envelopes: KeyedEnvelopes = (0..2)
        .map(|key| (Key::Int(key), Envelope::new(std_class(), Vec::new())))
        .collect();
    let ids = envelopes.iter().map(|(_, envelope)| envelope_id(envelope));
    sender.mock.on(
        "sendBatch",
        Expect::once().with(vec![Value::Array(PhpArray::list(ids))]),
    );
    let transport = get_transport(None, None, None, Some(sender), true);
    assert_eq!(
        batch_ids(&envelopes),
        batch_ids(&transport.send_batch(envelopes.clone()).unwrap())
    );
}

#[test]
fn testItSendsABatchOneByOneWhenTheSenderCannotSendBatches() {
    let sender = sender();
    let envelopes: KeyedEnvelopes = ["a", "b", "c"]
        .into_iter()
        .map(|key| (Key::from(key), Envelope::new(std_class(), Vec::new())))
        .collect();
    let exception = MessengerException::new(ExceptionClass::Transport, "Down.").into_throwable();
    let thrown = Arc::clone(&exception);
    let mut calls = 0;
    sender.mock.on(
        "send",
        Expect::exactly(2).callback(move |_| {
            calls += 1;
            if calls == 1 {
                Ok(Value::Null)
            } else {
                Err(Arc::clone(&thrown))
            }
        }),
    );
    let transport = get_transport(None, None, None, Some(sender), true);

    let e = transport.send_batch(envelopes.clone()).unwrap_err();
    let e = downcast::<BatchSendFailedException>(&e).expect("a BatchSendFailedException");
    assert_eq!(batch_ids(&envelopes[..1]), batch_ids(e.get_envelopes()));
    let failed: Vec<&Key> = e.get_exceptions().iter().map(|(key, _)| key).collect();
    assert_eq!(vec![&Key::from("b"), &Key::from("c")], failed);
    assert!(
        e.get_exceptions()
            .iter()
            .all(|(_, e)| Arc::ptr_eq(e, &exception))
    );
}

#[test]
fn testItDoesNotSendRedeliveredMessagesOfABatchWhenNotHandlingRetries() {
    let sender = batch_sender();
    let envelopes: KeyedEnvelopes = vec![
        (Key::Int(0), Envelope::new(std_class(), Vec::new())),
        (
            Key::Int(1),
            Envelope::new(std_class(), vec![stamp(RedeliveryStamp::new(1, None))]),
        ),
    ];
    sender.mock.on("sendBatch", Expect::never());
    sender.mock.on(
        "send",
        Expect::once().with(vec![envelope_id(&envelopes[0].1)]),
    );
    let transport = get_transport(None, None, None, Some(sender), false);
    assert_eq!(
        batch_ids(&envelopes),
        batch_ids(&transport.send_batch(envelopes.clone()).unwrap())
    );
}

#[test]
fn testItCanSendAMessageViaTheSender() {
    let sender = sender();
    let envelope = Envelope::new(std_class(), Vec::new());
    sender
        .mock
        .on("send", Expect::once().with(vec![envelope_id(&envelope)]));
    let transport = get_transport(None, None, None, Some(sender), true);
    let sent = transport.send(envelope.clone()).unwrap();
    assert!(Arc::ptr_eq(envelope.get_message(), sent.get_message()));
}

#[test]
fn testItSendsAMessageViaTheSenderWithRedeliveryStamp() {
    let sender = sender();
    let envelope = Envelope::new(std_class(), vec![stamp(RedeliveryStamp::new(1, None))]);
    sender
        .mock
        .on("send", Expect::once().with(vec![envelope_id(&envelope)]));
    let transport = get_transport(None, None, None, Some(sender), true);
    let sent = transport.send(envelope.clone()).unwrap();
    assert!(Arc::ptr_eq(envelope.get_message(), sent.get_message()));
}

#[test]
fn testItDoesNotSendRedeliveredMessageWhenNotHandlingRetries() {
    let sender = sender();
    let envelope = Envelope::new(std_class(), vec![stamp(RedeliveryStamp::new(1, None))]);
    sender
        .mock
        .on("send", Expect::never().with(vec![envelope_id(&envelope)]));
    let transport = get_transport(None, None, None, Some(sender), false);
    let sent = transport.send(envelope.clone()).unwrap();
    assert!(Arc::ptr_eq(envelope.get_message(), sent.get_message()));
}

#[test]
fn testItCanSetUpTheConnection() {
    let connection = MockConnection::new().on("setup", Expect::once());
    let transport = transport_with_connection(&connection);
    transport.setup().unwrap();
}

fn assert_transport_exception(e: &Throwable) {
    assert!(e.is_a(TRANSPORT_EXCEPTION), "{}", e.class());
}

#[test]
fn testItConvertsHttpExceptionDuringSetupIntoTransportException() {
    let connection =
        MockConnection::new().on("setup", Expect::once().throws(aws_thrown(http_exception())));
    let transport = transport_with_connection(&connection);

    assert_transport_exception(&transport.setup().unwrap_err());
}

#[test]
fn testItCanResetTheConnection() {
    let connection = MockConnection::new().on("reset", Expect::once());
    let transport = transport_with_connection(&connection);
    transport.reset().unwrap();
}

#[test]
fn testItConvertsHttpExceptionDuringResetIntoTransportException() {
    let connection =
        MockConnection::new().on("reset", Expect::once().throws(aws_thrown(http_exception())));
    let transport = transport_with_connection(&connection);

    assert_transport_exception(&transport.reset().unwrap_err());
}

#[test]
fn testKeepalive() {
    let connection = MockConnection::new().on(
        "keepalive",
        Expect::once().with(vec![Value::from("123"), Value::Int(10)]),
    );
    let transport = transport_with_connection(&connection);
    transport
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(AmazonSqsReceivedStamp::new("123"))],
            ),
            Some(10),
        )
        .unwrap();
}

#[test]
fn testKeepaliveWhenASqsExceptionOccurs() {
    let exception = aws_thrown(http_exception());
    let connection = MockConnection::new().on(
        "keepalive",
        Expect::once()
            .with(vec![Value::from("123")])
            .throws(Arc::clone(&exception)),
    );
    let transport = transport_with_connection(&connection);

    // expectExceptionObject(new TransportException($exception->getMessage(), 0, $exception))
    let e = transport
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(AmazonSqsReceivedStamp::new("123"))],
            ),
            None,
        )
        .unwrap_err();
    assert_transport_exception(&e);
    assert_eq!(exception.message(), e.message());
    assert_eq!(Value::Int(0), e.code());
}

#[test]
fn testItConvertsNetworkExceptionDuringSetupIntoTransportException() {
    let connection = MockConnection::new().on(
        "setup",
        Expect::once().throws(aws_thrown(network_exception())),
    );
    let transport = transport_with_connection(&connection);

    assert_transport_exception(&transport.setup().unwrap_err());
}

#[test]
fn testItConvertsNetworkExceptionDuringResetIntoTransportException() {
    let connection = MockConnection::new().on(
        "reset",
        Expect::once().throws(aws_thrown(network_exception())),
    );
    let transport = transport_with_connection(&connection);

    assert_transport_exception(&transport.reset().unwrap_err());
}
