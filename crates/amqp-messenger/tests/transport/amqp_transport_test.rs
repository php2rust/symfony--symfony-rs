//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\AmqpTransportTest.php.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/AmqpTransportTest.php

use std::sync::{Arc, OnceLock, Weak};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::AmqpEnvelope;
use php2rs_rustfony_amqp_messenger::transport::{AmqpReceivedStamp, AmqpTransport, BatchMessage};
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::middleware::HandleMessageMiddleware;
use symfony_messenger::stamp::stamp;
use symfony_messenger::transport::TransportInterface;
use symfony_messenger::transport::receiver::{Receiver, ReceiverInterface};
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::worker::{RunOptions, WorkerOptions};
use symfony_messenger::{Envelope, MessageBus, Worker};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockSerializer, MockTransportConnection, dummy, lock, map, map_value,
};

fn get_transport(
    serializer: Option<Arc<MockSerializer>>,
    connection: Option<Arc<MockTransportConnection>>,
) -> AmqpTransport {
    let serializer = serializer.unwrap_or_else(|| Arc::new(MockSerializer::new()));
    let connection = connection.unwrap_or_else(MockTransportConnection::new);
    AmqpTransport::new(connection.connection(), Some(serializer))
}

fn is_transport(_: &dyn TransportInterface) -> bool {
    true
}

#[test]
fn testItIsATransport() {
    let transport = get_transport(None, None);

    assert!(is_transport(&transport));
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
            (
                "extra",
                map_value(vec![("routing_key", Value::from("routing_key"))]),
            ),
        ])]),
    );

    let amqp_envelope = AmqpEnvelope {
        body: PhpString::from("body"),
        routing_key: "routing_key".to_owned(),
        headers: map(vec![("my", Value::from("header"))]),
        ..AmqpEnvelope::default()
    };

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(amqp_envelope))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]));

    let transport = get_transport(Some(Arc::new(serializer)), Some(connection));

    let envelopes = transport.get(None).unwrap();
    assert!(Arc::ptr_eq(&decoded_message, envelopes[0].get_message()));
}

#[test]
fn testKeepalive() {
    let connection = MockTransportConnection::new().on("keepalive", Expect::once());
    let transport = get_transport(None, Some(connection));

    transport
        .as_keepalive_receiver()
        .expect("a KeepaliveReceiverInterface")
        .keepalive(
            &Envelope::new(
                dummy("foo"),
                vec![stamp(AmqpReceivedStamp::new(
                    AmqpEnvelope::default(),
                    "queueName",
                ))],
            ),
            None,
        )
        .unwrap();
}

#[test]
fn testWorkerGetsEachMessageWhenItIsReadyToHandleIt() {
    let mut serializer = MockSerializer::new();
    serializer.decode = Box::new(|_| Ok(Envelope::new(dummy("Decoded."), Vec::new())));

    let connection = MockTransportConnection::new()
        .with_queue_names(&["queueName"])
        .with_envelopes("queueName", vec![Ok(Some(AmqpEnvelope::default()))])
        .on("get", Expect::once().with(vec![Value::from("queueName")]))
        .on("keepalive", Expect::once());

    let running: Arc<OnceLock<Weak<Worker>>> = Arc::new(OnceLock::new());
    let worker = Arc::clone(&running);
    let handler = move |_: &[Value]| {
        let worker = worker
            .get()
            .and_then(Weak::upgrade)
            .expect("the running worker");
        worker.keepalive(Some(30))?;
        worker.stop();
        Ok(Value::Null)
    };
    let bus = MessageBus::new(vec![Arc::new(HandleMessageMiddleware::new(
        Arc::new(HandlersLocator::new(vec![(
            DUMMY_MESSAGE.to_owned(),
            vec![HandlerDescriptor::new(
                "Closure",
                Arc::new(handler),
                PhpArray::new(),
            )],
        )])),
        false,
        None,
    ))]);

    let transport: Receiver = Arc::new(get_transport(Some(Arc::new(serializer)), Some(connection)));
    let worker = Arc::new(Worker::new(
        vec![("0".to_owned(), transport)],
        Arc::new(bus),
        WorkerOptions::default(),
    ));
    running.set(Arc::downgrade(&worker)).unwrap();
    worker
        .run(&RunOptions {
            fetch_size: Some(2),
            ..RunOptions::default()
        })
        .unwrap();
}

#[test]
fn testSendBatch() {
    let mut serializer = MockSerializer::new();
    serializer.encode = Box::new(|_| Ok(map(vec![("body", Value::from("..."))])));

    let connection = MockTransportConnection::new().on("publishBatch", Expect::once());

    let envelopes: Vec<(Key, Envelope)> = [(0, "a"), (1, "b")]
        .map(|(key, text)| (Key::from(key), Envelope::new(dummy(text), Vec::new())))
        .into();
    let transport = get_transport(Some(Arc::new(serializer)), Some(Arc::clone(&connection)));
    let sent = transport
        .as_batch_sender()
        .expect("a BatchSenderInterface")
        .send_batch(envelopes.clone())
        .unwrap();

    assert_eq!(2, sent.len());
    for ((key, envelope), (sent_key, sent_envelope)) in envelopes.iter().zip(&sent) {
        assert_eq!(key, sent_key);
        assert!(Arc::ptr_eq(
            envelope.get_message(),
            sent_envelope.get_message()
        ));
    }
    let message = BatchMessage {
        body: PhpString::from("..."),
        headers: PhpArray::new(),
        delay_in_ms: 0,
        amqp_stamp: None,
    };
    assert_eq!(
        vec![vec![
            (Key::from(0), message.clone()),
            (Key::from(1), message)
        ]],
        *lock(&connection.published_batches)
    );
}
