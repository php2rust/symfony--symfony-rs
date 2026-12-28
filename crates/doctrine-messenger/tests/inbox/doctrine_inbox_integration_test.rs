//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Inbox\DoctrineInboxIntegrationTest.php.
//!
//! On an in-memory SQLite database (`MESSENGER_DOCTRINE_DSN` names
//! another one).
//!
//! Upstream: symfony/doctrine-messenger Tests/Inbox/DoctrineInboxIntegrationTest.php

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, Weak};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::inbox::DoctrineInbox;
use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, DbalConnection, DoctrineTransport,
};
use php2rust_doctrine_dbal::ParameterTypes;
use symfony_messenger::container::ServiceMap;
use symfony_messenger::exception::{HandlerFailedException, Result, Throwable, downcast};
use symfony_messenger::handler::{HandlerDescriptor, HandlersLocator};
use symfony_messenger::inbox::InboxInterface;
use symfony_messenger::middleware::{
    DispatchAfterCurrentBusMiddleware, HandleMessageMiddleware, InboxMiddleware,
    MiddlewareInterface, SendMessageMiddleware, StackInterface,
};
use symfony_messenger::stamp::{
    DispatchAfterCurrentBusStamp, MessageIdStamp, ReceivedStamp, TransportNamesStamp, stamp,
};
use symfony_messenger::transport::SetupableTransportInterface as _;
use symfony_messenger::transport::in_memory::InMemoryTransport;
use symfony_messenger::transport::outbox_sender::OutboxSender;
use symfony_messenger::transport::sender::{SenderInterface, SendersLocator};
use symfony_messenger::transport::serialization::PhpSerializer;
use symfony_messenger::{Envelope, MessageBus, MessageBusInterface as _};

use crate::support::{
    DUMMY_MESSAGE, Plain, count_rows, driver_connection, dummy, execute, fetch_first_column, lock,
    map, runtime_exception,
};

const EVENT: &str = "Symfony\\Component\\Messenger\\Bridge\\Doctrine\\Tests\\Inbox\\DoctrineInboxIntegrationTestEvent";

type DbalConn = php2rust_doctrine_dbal::Connection;

/// `DoctrineInboxIntegrationTestSender`.
struct Sender {
    sender: DoctrineTransport,
    failures: AtomicI64,
}

impl SenderInterface for Sender {
    fn send(&self, envelope: Envelope) -> Result<Envelope> {
        if 0 < self.failures.fetch_sub(1, Ordering::SeqCst) {
            return Err(symfony_messenger::exception::MessengerException::new(
                symfony_messenger::exception::ExceptionClass::Transport,
                "Failure.",
            )
            .into_throwable());
        }

        self.sender.send(envelope)
    }

    fn class(&self) -> String {
        "DoctrineInboxIntegrationTestSender".to_owned()
    }
}

/// `DoctrineInboxIntegrationTestHandler`.
struct Handler {
    connection: Arc<DbalConn>,
    bus: OnceLock<Weak<MessageBus>>,
    dispatch: Mutex<Option<Envelope>>,
    failures: AtomicI64,
    calls: AtomicUsize,
}

impl Handler {
    fn invoke(&self, arguments: &[Value]) -> Result<Value> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let Some(Value::Object(message)) = arguments.first() else {
            panic!("the handler gets the message");
        };
        let name = message
            .properties()
            .values()
            .next()
            .cloned()
            .expect("the message's text");
        run(self
            .connection
            .insert("orders", &map(vec![("name", name)]), &ParameterTypes::new()))?;

        let dispatch = lock(&self.dispatch).clone();
        if let Some(envelope) = dispatch {
            let bus = self.bus.get().and_then(Weak::upgrade).expect("the bus");
            bus.dispatch(Arc::new(envelope), vec![])?;
        }

        if 0 < self.failures.fetch_sub(1, Ordering::SeqCst) {
            return Err(runtime_exception("Failure."));
        }
        Ok(Value::Null)
    }
}

/// `DoctrineInboxIntegrationTestTransactionMiddleware`.
struct TransactionMiddleware(Arc<DbalConn>);

impl MiddlewareInterface for TransactionMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        run(self.0.begin_transaction())?;

        let handled = stack
            .next()
            .handle(envelope, stack)
            .and_then(|envelope| run(self.0.commit()).map(|()| envelope));
        if handled.is_err() {
            run(self.0.roll_back())?;
        }
        handled
    }
}

struct Test {
    connection: Arc<DbalConn>,
    outbox: Arc<Sender>,
    invoices: Arc<InMemoryTransport>,
    handler: Arc<Handler>,
    bus: Arc<MessageBus>,
}

/// `setUp()`.
fn set_up() -> Test {
    let connection = driver_connection(None);
    for table in ["messenger_inbox", "messenger_messages", "orders"] {
        execute(&connection, &format!("DROP TABLE IF EXISTS {table}"));
    }
    execute(
        &connection,
        "CREATE TABLE orders (name VARCHAR(255) NOT NULL)",
    );

    let inbox = DoctrineInbox::on(Arc::clone(&connection) as Arc<dyn DbalConnection>);
    inbox.setup().unwrap();
    let transport = DoctrineTransport::new(
        Arc::new(Connection::new(
            PhpArray::new(),
            Arc::clone(&connection) as Arc<dyn DbalConnection>,
        )),
        Arc::new(PhpSerializer::new()),
    );
    transport.setup().unwrap();
    let outbox = Arc::new(Sender {
        sender: transport,
        failures: AtomicI64::new(0),
    });
    let invoices = Arc::new(InMemoryTransport::new(None, None));

    let mut senders = ServiceMap::<dyn SenderInterface>::default();
    senders.set(
        "orders",
        Arc::new(OutboxSender::new(
            Arc::new(InMemoryTransport::new(None, None)),
            Arc::clone(&outbox) as Arc<dyn SenderInterface>,
            "orders",
            "outbox",
            None,
        )),
    );
    senders.set(
        "invoices",
        Arc::clone(&invoices) as Arc<dyn SenderInterface>,
    );
    let senders_locator = Arc::new(SendersLocator::new(
        vec![(EVENT.to_owned(), vec!["orders".to_owned()])],
        Arc::new(senders),
    ));
    let mut inboxes = ServiceMap::<dyn InboxInterface>::default();
    inboxes.set("orders", Arc::new(inbox));
    let inbox_middleware = Arc::new(InboxMiddleware::new(Arc::new(inboxes), vec![], None));

    let handler = Arc::new(Handler {
        connection: Arc::clone(&connection),
        bus: OnceLock::new(),
        dispatch: Mutex::new(None),
        failures: AtomicI64::new(0),
        calls: AtomicUsize::new(0),
    });
    let invoked = Arc::clone(&handler);
    let descriptor = HandlerDescriptor::new(
        "DoctrineInboxIntegrationTestHandler::__invoke",
        Arc::new(move |arguments: &[Value]| invoked.invoke(arguments)),
        PhpArray::new(),
    );

    let bus = Arc::new(MessageBus::new(vec![
        Arc::new(DispatchAfterCurrentBusMiddleware::with_inbox(
            Some(Arc::clone(&senders_locator) as _),
            Some(Arc::clone(&inbox_middleware)),
        )),
        Arc::new(TransactionMiddleware(Arc::clone(&connection))),
        Arc::new(SendMessageMiddleware::new(senders_locator, None, true)),
        inbox_middleware,
        Arc::new(HandleMessageMiddleware::new(
            Arc::new(HandlersLocator::new(vec![(
                DUMMY_MESSAGE.to_owned(),
                vec![descriptor],
            )])),
            false,
            None,
        )),
    ]));
    let _ = handler.bus.set(Arc::downgrade(&bus));

    Test {
        connection,
        outbox,
        invoices,
        handler,
        bus,
    }
}

impl Test {
    /// `$this->bus->dispatch($this->createReceivedEnvelope())`.
    fn dispatch(&self) -> Result<Envelope> {
        self.bus.dispatch(
            dummy("Hey"),
            vec![
                stamp(ReceivedStamp::new("orders".to_owned())),
                stamp(MessageIdStamp::new("id-1")),
            ],
        )
    }

    /// The `HandlerFailedException` of [`Self::dispatch`].
    fn fail(&self, message: &str) -> Throwable {
        let Err(e) = self.dispatch() else {
            panic!("{message}");
        };
        assert!(downcast::<HandlerFailedException>(&e).is_some());
        e
    }

    fn rows(&self, table: &str) -> usize {
        count_rows(&self.connection, table)
    }

    fn orders(&self) -> Vec<String> {
        fetch_first_column(&self.connection, "SELECT name FROM orders")
    }

    fn calls(&self) -> usize {
        self.handler.calls.load(Ordering::SeqCst)
    }
}

/// `new DoctrineInboxIntegrationTestEvent()`.
fn event() -> php2rs_compatibility_tools::value::Object {
    Arc::new(Plain(EVENT))
}

#[test]
fn testARedeliveredMessageIsNotHandledAgain() {
    let test = set_up();
    test.dispatch().unwrap();
    test.dispatch().unwrap();

    assert_eq!(1, test.calls());
    assert_eq!(vec!["Hey"], test.orders());
}

#[test]
fn testAFailedMessageIsHandledAgainWhenItIsRetried() {
    let test = set_up();
    test.handler.failures.store(1, Ordering::SeqCst);

    test.fail("The handler should have failed.");

    assert_eq!(0, test.rows("orders"));
    assert_eq!(0, test.rows("messenger_inbox"));

    test.dispatch().unwrap();

    assert_eq!(2, test.calls());
    assert_eq!(vec!["Hey"], test.orders());
}

#[test]
fn testAMessageDispatchedAfterTheCurrentOneIsNotLostWhenStoringItFails() {
    let test = set_up();
    *lock(&test.handler.dispatch) = Some(Envelope::new(
        event(),
        vec![stamp(DispatchAfterCurrentBusStamp::new())],
    ));
    test.outbox.failures.store(1, Ordering::SeqCst);

    test.fail("Storing the message should have failed.");

    // the changes of the handler were rolled back with the inbox record
    assert_eq!(0, test.rows("orders"));

    test.dispatch().unwrap();
    test.dispatch().unwrap();

    assert_eq!(1, test.rows("orders"));
    assert_eq!(1, test.rows("messenger_messages"));
}

#[test]
fn testAMessageDispatchedAfterTheCurrentOneToATransportWithoutOutboxIsRefused() {
    let test = set_up();
    *lock(&test.handler.dispatch) = Some(Envelope::new(
        event(),
        vec![
            stamp(DispatchAfterCurrentBusStamp::new()),
            stamp(TransportNamesStamp::new(["invoices"])),
        ],
    ));

    let e = test.fail("The handler should have failed.");
    assert!(
        e.previous()
            .unwrap()
            .is_a("Symfony\\Component\\Messenger\\Exception\\LogicException")
    );

    assert_eq!(0, test.rows("orders"));
    assert_eq!(0, test.rows("messenger_inbox"));
    assert!(test.invoices.get_sent().unwrap().is_empty());
}
