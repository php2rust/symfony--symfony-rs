//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineOutboxIntegrationTest.php.
//!
//! On an in-memory SQLite database (`MESSENGER_DOCTRINE_DSN` names
//! another one).
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineOutboxIntegrationTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, DbalConnection, DoctrineTransport,
};
use symfony_messenger::container::ServiceMap;
use symfony_messenger::middleware::SendMessageMiddleware;
use symfony_messenger::stamp::OutboxStamp;
use symfony_messenger::transport::SetupableTransportInterface as _;
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::outbox_sender::OutboxSender;
use symfony_messenger::transport::receiver::{
    ListableReceiverInterface as _, ReceiverInterface as _,
};
use symfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use symfony_messenger::transport::serialization::PhpSerializer;
use symfony_messenger::{BatchDispatcher, Envelope, MessageBus, MessageBusInterface as _};

use crate::support::{
    DUMMY_MESSAGE, count_inserts, count_rows, driver_connection, dummy, register_dummy,
};

struct Test {
    driver_connection: Arc<php2rust_doctrine_dbal::Connection>,
    outbox: Arc<DoctrineTransport>,
    target: Arc<InMemoryTransport>,
    bus: Arc<MessageBus>,
    statements: Arc<Mutex<Vec<String>>>,
}

/// `setUp()`.
fn set_up() -> Test {
    register_dummy();
    let statements = Arc::new(Mutex::new(Vec::new()));
    let driver_connection = driver_connection(Some(&statements));
    let outbox = Arc::new(DoctrineTransport::new(
        Arc::new(Connection::new(
            PhpArray::new(),
            Arc::clone(&driver_connection) as Arc<dyn DbalConnection>,
        )),
        Arc::new(PhpSerializer::new()),
    ));
    outbox.setup().unwrap();
    let target = Arc::new(InMemoryTransport::new(None, None));

    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    senders.set(
        "orders",
        Arc::new(OutboxSender::new(
            Arc::clone(&target) as Arc<dyn SenderInterface>,
            Arc::clone(&outbox) as Arc<dyn SenderInterface>,
            "orders",
            "outbox",
            None,
        )),
    );

    let bus = Arc::new(MessageBus::new(vec![Arc::new(SendMessageMiddleware::new(
        Arc::new(SendersLocator::new(
            vec![(DUMMY_MESSAGE.to_owned(), vec!["orders".to_owned()])],
            Arc::new(senders),
        )),
        None,
        true,
    ))]));

    Test {
        driver_connection,
        outbox,
        target,
        bus,
        statements,
    }
}

/// `$envelope->last(OutboxStamp::class)?->getTransportName()`.
fn outbox_transport_name(envelope: &Envelope) -> Option<String> {
    envelope
        .last_of::<OutboxStamp>(OutboxStamp::CLASS)
        .map(|stamp| stamp.get_transport_name().clone())
}

#[test]
fn testTheStoredMessageIsRolledBackWithTheBusinessTransaction() {
    let test = set_up();
    run(test.driver_connection.begin_transaction()).unwrap();
    test.bus.dispatch(dummy("Hey"), vec![]).unwrap();
    run(test.driver_connection.roll_back()).unwrap();

    assert_eq!(0, count_rows(&test.driver_connection, "messenger_messages"));
    assert!(test.target.get_sent().unwrap().is_empty());
}

#[test]
fn testTheStoredMessageIsCommittedWithTheBusinessTransaction() {
    let test = set_up();
    run(test.driver_connection.begin_transaction()).unwrap();
    test.bus.dispatch(dummy("Hey"), vec![]).unwrap();
    run(test.driver_connection.commit()).unwrap();

    assert_eq!(1, count_rows(&test.driver_connection, "messenger_messages"));
    // the target gets the message when the outbox is consumed, not when it is stored
    assert!(test.target.get_sent().unwrap().is_empty());

    let stored = test.outbox.get(None).unwrap();

    assert_eq!(1, stored.len());
    assert_eq!(Some("orders".to_owned()), outbox_transport_name(&stored[0]));
}

#[test]
fn testABatchIsStoredWithOneInsert() {
    let test = set_up();
    BatchDispatcher::new(Arc::clone(&test.bus) as _)
        .dispatch([dummy("a"), dummy("b"), dummy("c")], &[])
        .unwrap();

    assert_eq!(1, count_inserts(&test.statements));
    assert_eq!(3, count_rows(&test.driver_connection, "messenger_messages"));
    assert_eq!(
        vec![Some("orders".to_owned()); 3],
        test.outbox
            .all(None)
            .unwrap()
            .iter()
            .map(outbox_transport_name)
            .collect::<Vec<_>>()
    );
    assert!(test.target.get_sent().unwrap().is_empty());
}
