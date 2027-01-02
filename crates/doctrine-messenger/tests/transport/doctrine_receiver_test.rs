//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineReceiverTest.php.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineReceiverTest.php

use std::sync::Arc;
use std::sync::atomic::Ordering;

use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, ConnectionInterface, DbalConnection, DoctrineReceivedStamp, DoctrineReceiver,
};
use php2rust_doctrine_dbal::Exception as DbalException;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{ExceptionClass, MessengerException, Throwable};
use symfony_messenger::stamp::{Stamp, TransportMessageIdStamp, stamp};
use symfony_messenger::transport::receiver::{
    KeepaliveReceiverInterface, ListableReceiverInterface, ReceiverInterface,
};
use symfony_messenger::transport::serialization::SerializerInterface;

use crate::support::{
    DUMMY_MESSAGE, Expect, MockConnection, MockDbal, MockSerializer, assert_object_equals,
    create_serializer, dbal_exception, dummy, list_of, lock, map, runtime_exception, std_class,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const DECODING_FAILED: &str =
    "Symfony\\Component\\Messenger\\Exception\\MessageDecodingFailedException";

fn receiver(
    connection: &Arc<MockConnection>,
    serializer: Arc<dyn SerializerInterface>,
) -> DoctrineReceiver {
    DoctrineReceiver::new(
        Arc::clone(connection) as Arc<dyn ConnectionInterface>,
        Some(serializer),
    )
}

/// `createDoctrineEnvelope()`.
fn create_doctrine_envelope() -> Value {
    Value::Array(map(vec![
        ("id", Value::Int(1)),
        ("body", Value::from("{\"message\": \"Hi\"}")),
        (
            "headers",
            Value::Array(map(vec![("type", Value::from(DUMMY_MESSAGE))])),
        ),
    ]))
}

/// `createRetriedDoctrineEnvelope()`.
fn create_retried_doctrine_envelope() -> Value {
    Value::Array(map(vec![
        ("id", Value::Int(3)),
        ("body", Value::from("{\"message\": \"Hi\"}")),
        (
            "headers",
            Value::Array(map(vec![
                ("type", Value::from(DUMMY_MESSAGE)),
                (
                    "X-Message-Stamp-Symfony\\Component\\Messenger\\Stamp\\BusNameStamp",
                    Value::from("[{\"busName\":\"messenger.bus.default\"}]"),
                ),
                (
                    "X-Message-Stamp-Symfony\\Component\\Messenger\\Stamp\\TransportMessageIdStamp",
                    Value::from("[{\"id\":1},{\"id\":2}]"),
                ),
                (
                    "X-Message-Stamp-Symfony\\Component\\Messenger\\Stamp\\ErrorDetailsStamp",
                    Value::from(
                        "[{\"exceptionClass\":\"Symfony\\\\Component\\\\Messenger\\\\Exception\\\\RecoverableMessageHandlingException\",\"exceptionCode\":0,\"exceptionMessage\":\"\",\"flattenException\":null}]",
                    ),
                ),
                (
                    "X-Message-Stamp-Symfony\\Component\\Messenger\\Stamp\\DelayStamp",
                    Value::from("[{\"delay\":1000},{\"delay\":1000}]"),
                ),
                (
                    "X-Message-Stamp-Symfony\\Component\\Messenger\\Stamp\\RedeliveryStamp",
                    Value::from(
                        "[{\"retryCount\":1,\"redeliveredAt\":\"2025-01-05T13:58:25+00:00\"},{\"retryCount\":2,\"redeliveredAt\":\"2025-01-05T13:59:26+00:00\"}]",
                    ),
                ),
                ("Content-Type", Value::from("application/json")),
            ])),
        ),
    ]))
}

/// `new DeadlockException(...)` of a `\PDOException('Deadlock', 40001)`.
fn create_deadlock_exception() -> Throwable {
    dbal_exception(DbalException::DEADLOCK_EXCEPTION, "Deadlock")
}

/// `new Envelope(new \stdClass(), [new DoctrineReceivedStamp('1')])`.
fn received_envelope() -> Envelope {
    let stamps: Vec<Stamp> = vec![stamp(DoctrineReceivedStamp::new("1"))];
    Envelope::new(std_class(), stamps)
}

fn transport_message_ids(envelope: &Envelope) -> usize {
    envelope.all_of(TransportMessageIdStamp::CLASS).len()
}

#[test]
fn testItReturnsTheDecodedMessageToTheHandler() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![create_doctrine_envelope()])),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();
    assert_eq!(1, actual_envelopes.len());
    let actual_envelope = &actual_envelopes[0];
    assert_object_equals(&dummy("Hi"), actual_envelope.get_message());

    let doctrine_received_stamp = actual_envelope
        .last_of::<DoctrineReceivedStamp>(DoctrineReceivedStamp::CLASS)
        .expect("a DoctrineReceivedStamp");
    assert_eq!("1", doctrine_received_stamp.get_id());

    let transport_message_id_stamp = actual_envelope
        .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
        .expect("a TransportMessageIdStamp");
    assert_eq!(&Value::Int(1), transport_message_id_stamp.get_id());
}

#[test]
fn testItReturnsSerializedEnvelopeWhenDecodingFails() {
    let serializer = MockSerializer {
        decode: Box::new(|_| {
            Err(
                MessengerException::new(ExceptionClass::MessageDecodingFailed(PhpArray::new()), "")
                    .into_throwable(),
            )
        }),
        ..MockSerializer::new()
    };

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![create_doctrine_envelope()])),
    );

    let receiver = receiver(&connection, Arc::new(serializer));
    let envelopes = receiver.get(None).unwrap();

    assert_eq!(1, envelopes.len());
    assert!(envelopes[0].get_message().instance_of(DECODING_FAILED));
}

#[test]
fn testOccursRetryableExceptionFromConnection() {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());
    connection.on("get", Expect::any().throws(create_deadlock_exception()));

    let receiver = receiver(&connection, serializer);
    assert!(receiver.get(None).unwrap().is_empty());
    assert!(receiver.get(None).unwrap().is_empty());
    if let Err(exception) = receiver.get(None) {
        // skip, and retry
        assert!(exception.is_a(TRANSPORT_EXCEPTION));
    }
    assert!(receiver.get(None).unwrap().is_empty());
    assert!(receiver.get(None).unwrap().is_empty());
    let Err(e) = receiver.get(None) else {
        panic!("get() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testGetReplacesExistingTransportMessageIdStamps() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::any().returns(list_of(vec![create_retried_doctrine_envelope()])),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(None).unwrap();

    assert_eq!(1, transport_message_ids(&actual_envelopes[0]));
}

#[test]
fn testGetUsesFetchSizeWhenProvided() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "get",
        Expect::once()
            .with(vec![Value::Int(7)])
            .returns(list_of(vec![create_doctrine_envelope()])),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.get(Some(7)).unwrap();

    assert_eq!(1, actual_envelopes.len());
}

#[test]
fn testInspectingAnUndecodableMessageDoesNotRejectIt() {
    let serializer = MockSerializer {
        decode: Box::new(|_| {
            Err(MessengerException::new(
                ExceptionClass::MessageDecodingFailed(PhpArray::new()),
                "Unknown message",
            )
            .into_throwable())
        }),
        ..MockSerializer::new()
    };
    let connection = Arc::new(MockConnection::new());
    connection.on("find", Expect::any().returns(create_doctrine_envelope()));
    connection.on(
        "findAllInBatches",
        Expect::any().returns(list_of(vec![create_doctrine_envelope()])),
    );
    connection.on("reject", Expect::never());
    let receiver = receiver(&connection, Arc::new(serializer));

    let mut envelopes = vec![receiver.find(&Value::Int(1)).unwrap().unwrap()];
    envelopes.extend(receiver.all(None).unwrap());
    let actual: Vec<(bool, Option<Value>, Value)> = envelopes
        .iter()
        .map(|envelope| {
            (
                envelope.get_message().instance_of(DECODING_FAILED),
                message_of(envelope.get_message()),
                envelope
                    .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
                    .unwrap()
                    .get_id()
                    .clone(),
            )
        })
        .collect();

    let expected = (true, Some(Value::from("Unknown message")), Value::Int(1));
    assert_eq!(vec![expected.clone(), expected], actual);
}

/// `$exception->getMessage()` of an exception object.
fn message_of(exception: &Object) -> Option<Value> {
    exception.properties().get(&Key::from("message")).cloned()
}

#[test]
fn testAll() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAll",
        Expect::once()
            .with(vec![Value::Int(50)])
            .returns(list_of(vec![
                create_doctrine_envelope(),
                create_doctrine_envelope(),
            ])),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelopes = receiver.all(Some(50)).unwrap();
    assert_eq!(2, actual_envelopes.len());
    assert_object_equals(&dummy("Hi"), actual_envelopes[0].get_message());
}

#[test]
fn testAllReplacesExistingTransportMessageIdStamps() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAllInBatches",
        Expect::once().returns(list_of(vec![
            create_retried_doctrine_envelope(),
            create_retried_doctrine_envelope(),
        ])),
    );

    let receiver = receiver(&connection, serializer);
    for actual_envelope in receiver.all(None).unwrap() {
        assert_eq!(1, transport_message_ids(&actual_envelope));
    }
}

#[test]
fn testFind() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "find",
        Expect::once()
            .with(vec![Value::Int(10)])
            .returns(create_doctrine_envelope()),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelope = receiver.find(&Value::Int(10)).unwrap().unwrap();
    assert_object_equals(&dummy("Hi"), actual_envelope.get_message());
}

#[test]
fn testFindReplacesExistingTransportMessageIdStamps() {
    let serializer = create_serializer();

    let connection = Arc::new(MockConnection::new());
    connection.on(
        "find",
        Expect::once()
            .with(vec![Value::Int(3)])
            .returns(create_retried_doctrine_envelope()),
    );

    let receiver = receiver(&connection, serializer);
    let actual_envelope = receiver.find(&Value::Int(3)).unwrap().unwrap();

    assert_eq!(1, transport_message_ids(&actual_envelope));
}

/// `ack()` or `reject()` of the receiver.
fn settle(receiver: &DoctrineReceiver, method: &str, envelope: &Envelope) -> Result<(), Throwable> {
    if method == "ack" {
        receiver.ack(envelope)
    } else {
        receiver.reject(envelope)
    }
}

#[rstest::rstest]
#[case::testAck("ack")]
#[case::testReject("reject")]
fn testAck(#[case] method: &str) {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());

    let envelope = received_envelope();
    let receiver = receiver(&connection, serializer);

    connection.on(
        method,
        Expect::once().with(vec![Value::from("1")]).returns(true),
    );

    settle(&receiver, method, &envelope).unwrap();
}

#[rstest::rstest]
#[case::testAckThrowsRetryableException("ack")]
#[case::testRejectThrowsRetryableException("reject")]
fn testAckThrowsRetryableException(#[case] method: &str) {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());

    let envelope = received_envelope();
    let receiver = receiver(&connection, serializer);

    let deadlock_exception = create_deadlock_exception();
    let mut calls = 0;
    connection.on(
        method,
        Expect::exactly(2)
            .with(vec![Value::from("1")])
            .callback(move |_| {
                calls += 1;
                if calls == 1 {
                    Err(Arc::clone(&deadlock_exception))
                } else {
                    Ok(Value::Bool(true))
                }
            }),
    );

    settle(&receiver, method, &envelope).unwrap();
}

#[rstest::rstest]
#[case::testAckThrowsRetryableExceptionAndRetriesFail("ack")]
#[case::testRejectThrowsRetryableExceptionAndRetriesFail("reject")]
fn testAckThrowsRetryableExceptionAndRetriesFail(#[case] method: &str) {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());

    let envelope = received_envelope();
    let receiver = receiver(&connection, serializer);

    connection.on(
        method,
        Expect::exactly(4)
            .with(vec![Value::from("1")])
            .throws(create_deadlock_exception()),
    );

    let Err(e) = settle(&receiver, method, &envelope) else {
        panic!("{method}() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

#[rstest::rstest]
#[case::testAckThrowsException("ack")]
#[case::testRejectThrowsException("reject")]
fn testAckThrowsException(#[case] method: &str) {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());

    let envelope = received_envelope();
    let receiver = receiver(&connection, serializer);

    let exception = runtime_exception("");

    connection.on(
        method,
        Expect::once()
            .with(vec![Value::from("1")])
            .throws(Arc::clone(&exception)),
    );

    let Err(e) = settle(&receiver, method, &envelope) else {
        panic!("{method}() should throw");
    };
    assert_eq!(exception.class(), e.class());
}

#[test]
fn testKeepalive() {
    let serializer = create_serializer();
    let connection = Arc::new(MockConnection::new());

    let envelope = received_envelope();
    let receiver = receiver(&connection, serializer);

    connection.on("keepalive", Expect::once().with(vec![Value::from("1")]));

    receiver.keepalive(&envelope, None).unwrap();
}

/// A receiver on a real `Connection` whose DBAL connection's `delete()`
/// is configured by `expect`.
fn receiver_on_dbal(expect: Expect) -> (DoctrineReceiver, Arc<MockDbal>) {
    let driver = Arc::new(MockDbal::new());
    driver.on("delete", expect);
    let connection = Connection::new(
        PhpArray::new(),
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    );
    (
        DoctrineReceiver::new(Arc::new(connection), Some(create_serializer())),
        driver,
    )
}

/// `->with('messenger_messages', ['id' => '1'])`.
fn delete_args() -> Vec<Value> {
    vec![
        Value::from("messenger_messages"),
        Value::Array(map(vec![("id", Value::from("1"))])),
    ]
}

#[rstest::rstest]
#[case::testAckRetriesADeadlockReportedByTheConnection("ack")]
#[case::testRejectRetriesADeadlockReportedByTheConnection("reject")]
fn testAckRetriesADeadlockReportedByTheConnection(#[case] method: &str) {
    let mut calls = 0;
    let (receiver, _driver) =
        receiver_on_dbal(Expect::exactly(2).with(delete_args()).callback(move |_| {
            calls += 1;
            if calls == 1 {
                Err(create_deadlock_exception())
            } else {
                Ok(Value::Int(1))
            }
        }));

    settle(&receiver, method, &received_envelope()).unwrap();
}

#[test]
fn testAckThrowsWhenTheConnectionKeepsDeadlocking() {
    let deadlock_exception = create_deadlock_exception();
    let (receiver, _driver) =
        receiver_on_dbal(Expect::exactly(4).throws(Arc::clone(&deadlock_exception)));

    let Err(e) = receiver.ack(&received_envelope()) else {
        panic!("A TransportException should have been thrown.");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(Arc::ptr_eq(&deadlock_exception, &e.previous().unwrap()));
}

#[test]
fn testAllWithoutLimitReadsTheMessagesInBatches() {
    let Value::Array(doctrine_envelope) = create_doctrine_envelope() else {
        unreachable!()
    };
    let rows = [1, 2, 3].map(|id| {
        let mut row = doctrine_envelope.clone();
        row.insert("id", Value::Int(id));
        Value::Array(row)
    });
    let connection = Arc::new(MockConnection::new());
    connection.on("findAll", Expect::never());
    connection.on(
        "findAllInBatches",
        Expect::once().returns(list_of(rows.to_vec())),
    );

    let envelope = receiver(&connection, create_serializer())
        .all_lazily(None)
        .next()
        .unwrap()
        .unwrap();

    assert_eq!(
        &Value::Int(1),
        envelope
            .last_of::<TransportMessageIdStamp>(TransportMessageIdStamp::CLASS)
            .unwrap()
            .get_id()
    );
    assert_eq!(1, connection.batch_reads.load(Ordering::Relaxed));
}

#[test]
fn testAllThrowsATransportExceptionWhenABatchCannotBeRead() {
    let exception = create_access_denied();
    let connection = Arc::new(MockConnection::new());
    connection.on(
        "findAllInBatches",
        Expect::once().returns(list_of(vec![create_doctrine_envelope()])),
    );
    *lock(&connection.batch_error) = Some(Arc::clone(&exception));

    let Err(e) = receiver(&connection, create_serializer()).all(None) else {
        panic!("A TransportException should have been thrown.");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(Arc::ptr_eq(&exception, &e.previous().unwrap()));
}

/// `createConnectionLoss()`.
fn create_connection_loss() -> Throwable {
    dbal_exception(
        DbalException::CONNECTION_EXCEPTION_DRIVER,
        "SQLSTATE[08006] [7] connection to server failed: Connection refused",
    )
}

/// `createDbalClosedConnectionLoss()`.
fn create_dbal_closed_connection_loss() -> Throwable {
    dbal_exception(
        DbalException::CONNECTION_LOST,
        "SQLSTATE[HY000]: General error: 7 FATAL:  terminating connection due to administrator command",
    )
}

/// `createAccessDenied()`.
fn create_access_denied() -> Throwable {
    dbal_exception(
        DbalException::CONNECTION_EXCEPTION_DRIVER,
        "SQLSTATE[42000]: Syntax error or access violation: 1142 SELECT command denied to user 'app'@'localhost' for table 'messenger_messages'",
    )
}

/// `new TransportException($message, 0, $previous)`.
fn transport_exception(message: &str, previous: Throwable) -> Throwable {
    MessengerException::new(ExceptionClass::Transport, message)
        .with_previous(previous)
        .into_throwable()
}

#[test]
fn testGetClosesALostConnectionBeforeThrowing() {
    let exception = create_connection_loss();
    let connection = Arc::new(MockConnection::new());
    connection.on("get", Expect::any().throws(Arc::clone(&exception)));
    connection.on("closeIfDisconnected", Expect::once().returns(true));

    let Err(e) = receiver(&connection, create_serializer()).get(None) else {
        panic!("The lost connection must be reported.");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(Arc::ptr_eq(&exception, &e.previous().unwrap()));
}

/// A connection whose `method` throws `exception`, then works, and whose
/// `closeIfDisconnected()` gives `closed` in turn.
fn lost_connection(
    method: &str,
    exception: Throwable,
    closed: &'static [bool],
) -> Arc<MockConnection> {
    let connection = Arc::new(MockConnection::new());
    let mut exception = Some(exception);
    connection.on(
        method,
        Expect::exactly(2)
            .with(vec![Value::from("1")])
            .callback(move |_| exception.take().map_or(Ok(Value::Bool(true)), Err)),
    );
    let mut answers = closed.iter();
    connection.on(
        "closeIfDisconnected",
        Expect::exactly(closed.len()).callback(move |_| Ok(Value::Bool(*answers.next().unwrap()))),
    );
    connection
}

#[test]
fn testAckIsReplayedOnceTheDatabaseIsBack() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_000_000_000.0);
    // Lost, still down after one second, back after two.
    let connection = lost_connection(
        "ack",
        transport_exception("Connection lost", create_connection_loss()),
        &[true, true, false],
    );

    receiver(&connection, create_serializer())
        .ack(&received_envelope())
        .unwrap();

    assert_eq!(
        1_000_000_002,
        php2rs_compatibility_tools::value::clock::time()
    );
}

#[test]
fn testAckIsReplayedWhenDbalAlreadyReopenedTheLostConnection() {
    let connection = lost_connection(
        "ack",
        transport_exception("Connection lost", create_dbal_closed_connection_loss()),
        &[false],
    );

    receiver(&connection, create_serializer())
        .ack(&received_envelope())
        .unwrap();
}

/// `ack()` throws `exception`, which the only call of the connection threw.
fn assert_ack_throws(exception: &Throwable, closed: bool) {
    let connection = Arc::new(MockConnection::new());
    connection.on("ack", Expect::once().throws(Arc::clone(exception)));
    connection.on("closeIfDisconnected", Expect::any().returns(closed));

    let Err(e) = receiver(&connection, create_serializer()).ack(&received_envelope()) else {
        panic!("The acknowledgement failure must be surfaced.");
    };
    assert!(Arc::ptr_eq(exception, &e));
}

#[test]
fn testAckIsNotReplayedOnAConnectionErrorWhenTheDatabaseStillAnswers() {
    assert_ack_throws(
        &transport_exception("Access denied", create_access_denied()),
        false,
    );
}

#[test]
fn testAckThrowsWhenTheDatabaseDoesNotComeBack() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_000_000_000.0);
    assert_ack_throws(
        &transport_exception("Connection lost", create_connection_loss()),
        true,
    );

    assert_eq!(
        1_000_000_005,
        php2rs_compatibility_tools::value::clock::time()
    );
}

#[test]
fn testRejectIsReplayedOnceTheDatabaseIsBack() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_000_000_000.0);
    let connection = lost_connection(
        "reject",
        transport_exception("Connection lost", create_connection_loss()),
        &[true, false],
    );

    receiver(&connection, create_serializer())
        .reject(&received_envelope())
        .unwrap();
}
