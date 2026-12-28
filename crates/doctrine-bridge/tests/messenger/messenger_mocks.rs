//! The mocks of the messenger tests: `MiddlewareTestCase`'s stacks, and
//! the `ManagerRegistry`, `EntityManagerInterface` and `Connection` mocks
//! of the test files.
//!
//! Upstream: symfony/messenger Test/Middleware/MiddlewareTestCase.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown};
use php2rs_rustfony_doctrine_bridge::messenger::{
    DbalConnections, EntityManagers, MessengerConnection, MessengerEntityManager,
    RegisteredConnection,
};
use php2rust_doctrine_dbal::Exception as DbalException;
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Result, Throwable, thrown};
use symfony_messenger::middleware::{
    Middleware, MiddlewareInterface, StackInterface, StackMiddleware,
};
use symfony_messenger::stamp::{ConsumedByWorkerStamp, Stamp};

/// `new \stdClass()`.
#[derive(Debug)]
struct StdClass;

impl PhpObject for StdClass {
    fn class(&self) -> &'static str {
        "stdClass"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `new Envelope(new \stdClass())`.
pub fn envelope() -> Envelope {
    Envelope::new(Arc::new(StdClass) as Object, Vec::new())
}

/// `new Envelope(new \stdClass(), [new ConsumedByWorkerStamp()])`.
pub fn consumed_envelope() -> Envelope {
    Envelope::new(
        Arc::new(StdClass) as Object,
        vec![Arc::new(ConsumedByWorkerStamp::new()) as Stamp],
    )
}

/// The next middleware of `getStackMock()`: returns the envelope and
/// counts its calls.
#[derive(Debug, Default)]
pub struct NextMiddleware {
    calls: AtomicUsize,
}

impl NextMiddleware {
    pub fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl MiddlewareInterface for NextMiddleware {
    fn handle(&self, envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok(envelope)
    }
}

/// `getStackMock()`: the stack, and its next middleware, which the test
/// checks was called once.
pub fn get_stack_mock() -> (StackMiddleware, Arc<NextMiddleware>) {
    let next = Arc::new(NextMiddleware::default());
    (StackMiddleware::of(Arc::clone(&next) as Middleware), next)
}

/// `getStackMock(false)`: a stack whose `next()` must not be called.
pub struct NeverStack;

impl StackInterface for NeverStack {
    fn next(&self) -> Middleware {
        panic!("StackInterface::next() must not be called");
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(Self)
    }
}

/// The next middleware of `getThrowingStackMock($throwable)`.
#[derive(Debug)]
struct ThrowingMiddleware(Throwable);

impl MiddlewareInterface for ThrowingMiddleware {
    fn handle(&self, _envelope: Envelope, _stack: &dyn StackInterface) -> Result<Envelope> {
        Err(Arc::clone(&self.0))
    }
}

/// `getThrowingStackMock()`.
pub fn get_throwing_stack_mock() -> StackMiddleware {
    get_throwing_stack_mock_of(thrown("RuntimeException", "Thrown from next middleware."))
}

/// `getThrowingStackMock($throwable)`.
pub fn get_throwing_stack_mock_of(throwable: Throwable) -> StackMiddleware {
    StackMiddleware::of(Arc::new(ThrowingMiddleware(throwable)) as Middleware)
}

/// `createMock(Connection::class)`: what each method returns, and the
/// calls.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag for each method the mock configures"
)]
pub struct MockConnection {
    /// `isConnected()`.
    pub connected: bool,
    /// The results of the `executeQuery()` calls, in order; once used up,
    /// a query succeeds.
    pub query_results: Mutex<VecDeque<bool>>,
    /// Every `executeQuery()` fails.
    pub query_always_fails: bool,
    /// `isTransactionActive()`.
    pub transaction_active: bool,
    /// What `rollBack()` throws: a `RuntimeException` with this message.
    pub roll_back_error: Option<&'static str>,
    /// What `getTransactionNestingLevel()` returns, call after call.
    pub nesting_levels: Mutex<VecDeque<i64>>,
    pub execute_query_calls: AtomicUsize,
    pub close_calls: AtomicUsize,
    pub begin_transaction_calls: AtomicUsize,
    pub commit_calls: AtomicUsize,
    pub roll_back_calls: AtomicUsize,
    pub is_transaction_active_calls: AtomicUsize,
    pub nesting_level_calls: AtomicUsize,
}

impl MockConnection {
    /// `isConnected()` gives `true`.
    pub fn connected() -> Self {
        Self {
            connected: true,
            ..Self::default()
        }
    }

    /// `connectionExpectingOnePing()`.
    pub fn expecting_one_ping() -> Arc<Self> {
        Arc::new(Self::connected())
    }
}

fn count(counter: &AtomicUsize) {
    counter.fetch_add(1, Ordering::SeqCst);
}

/// `$this->createStub(DBALException::class)`.
fn dbal_exception() -> DbalException {
    DbalException::new("Doctrine\\DBAL\\Exception", "")
}

impl MessengerConnection for MockConnection {
    fn is_connected(&self) -> bool {
        self.connected
    }

    fn execute_dummy_sql(&self) -> std::result::Result<(), DbalException> {
        count(&self.execute_query_calls);
        let ok = !self.query_always_fails
            && self
                .query_results
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(true);
        if ok { Ok(()) } else { Err(dbal_exception()) }
    }

    fn close(&self) {
        count(&self.close_calls);
    }

    fn begin_transaction(&self) -> std::result::Result<(), Thrown> {
        count(&self.begin_transaction_calls);
        Ok(())
    }

    fn commit(&self) -> std::result::Result<(), Thrown> {
        count(&self.commit_calls);
        Ok(())
    }

    fn roll_back(&self) -> std::result::Result<(), Thrown> {
        count(&self.roll_back_calls);
        match self.roll_back_error {
            Some(message) => Err(Thrown::new("RuntimeException", message, 0)),
            None => Ok(()),
        }
    }

    fn is_transaction_active(&self) -> bool {
        count(&self.is_transaction_active_calls);
        self.transaction_active
    }

    fn get_transaction_nesting_level(&self) -> i64 {
        count(&self.nesting_level_calls);
        self.nesting_levels
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_default()
    }
}

/// `createMock(EntityManagerInterface::class)`: `getConnection()` gives
/// `connection`; `isOpen()` gives `open`.
pub struct MockEntityManager {
    pub connection: Arc<MockConnection>,
    pub open: bool,
    pub is_open_calls: AtomicUsize,
    pub flush_calls: AtomicUsize,
}

impl MockEntityManager {
    /// `createManagerWithConnection($connection)`.
    pub fn with_connection(connection: Arc<MockConnection>) -> Arc<Self> {
        Self::with_connection_open(connection, true)
    }

    /// `createManagerWithConnection($connection, $isOpen)`.
    pub fn with_connection_open(connection: Arc<MockConnection>, open: bool) -> Arc<Self> {
        Arc::new(Self {
            connection,
            open,
            is_open_calls: AtomicUsize::new(0),
            flush_calls: AtomicUsize::new(0),
        })
    }
}

impl MessengerEntityManager for MockEntityManager {
    fn get_connection(&self) -> Arc<dyn MessengerConnection> {
        Arc::clone(&self.connection) as Arc<dyn MessengerConnection>
    }

    fn is_open(&self) -> bool {
        count(&self.is_open_calls);
        self.open
    }

    fn flush(&self) -> std::result::Result<(), Thrown> {
        count(&self.flush_calls);
        Ok(())
    }
}

/// `createMock(ManagerRegistry::class)`.
#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag for each method the mock configures"
)]
pub struct MockRegistry {
    /// The managers by name; `getManager(null)` gives the first one.
    pub managers: Vec<(String, Arc<MockEntityManager>)>,
    /// `getManager()` gives the first manager whatever the name
    /// (`$registry->method('getManager')->willReturn($entityManager)`).
    pub any_name: bool,
    /// `getManagerNames()` gives the names of `managers`, else nothing.
    pub with_names: bool,
    /// `getManager()` throws `new \InvalidArgumentException()`.
    pub get_manager_throws: bool,
    pub get_manager_calls: Mutex<Vec<Option<String>>>,
    pub reset_manager_calls: Mutex<Vec<Option<String>>>,
}

impl MockRegistry {
    /// `getManager()` gives `entity_manager` for any name.
    pub fn of(entity_manager: Arc<MockEntityManager>) -> Arc<Self> {
        Arc::new(Self {
            managers: vec![("default".to_owned(), entity_manager)],
            any_name: true,
            ..Self::default()
        })
    }

    /// `createRegistryForManagers($managers)`.
    pub fn for_managers(managers: Vec<(&str, Arc<MockEntityManager>)>) -> Arc<Self> {
        Arc::new(Self {
            managers: managers
                .into_iter()
                .map(|(name, manager)| (name.to_owned(), manager))
                .collect(),
            with_names: true,
            ..Self::default()
        })
    }

    /// `getManager()` throws `new \InvalidArgumentException()`.
    pub fn throwing() -> Arc<Self> {
        Arc::new(Self {
            get_manager_throws: true,
            ..Self::default()
        })
    }

    pub fn get_manager_calls(&self) -> Vec<Option<String>> {
        self.get_manager_calls.lock().unwrap().clone()
    }

    pub fn reset_manager_calls(&self) -> Vec<Option<String>> {
        self.reset_manager_calls.lock().unwrap().clone()
    }
}

impl EntityManagers for MockRegistry {
    fn get_manager(
        &self,
        name: Option<&str>,
    ) -> std::result::Result<Option<Arc<dyn MessengerEntityManager>>, Thrown> {
        self.get_manager_calls
            .lock()
            .unwrap()
            .push(name.map(str::to_owned));
        if self.get_manager_throws {
            return Err(Thrown::new("InvalidArgumentException", "", 0));
        }
        let manager = match name {
            Some(name) if !self.any_name => self.managers.iter().find(|(n, _)| n == name),
            _ => self.managers.first(),
        };
        Ok(manager.map(|(_, manager)| Arc::clone(manager) as Arc<dyn MessengerEntityManager>))
    }

    fn get_manager_names(&self) -> Vec<(String, String)> {
        if !self.with_names {
            return Vec::new();
        }
        self.managers
            .iter()
            .map(|(name, _)| (name.clone(), name.clone()))
            .collect()
    }

    fn reset_manager(&self, name: Option<&str>) -> std::result::Result<(), Thrown> {
        self.reset_manager_calls
            .lock()
            .unwrap()
            .push(name.map(str::to_owned));
        Ok(())
    }
}

/// A connection of a [`MockConnections`]; `None` is `new \stdClass()`.
pub type MockedConnection = Option<Arc<MockConnection>>;

/// `createMock(ConnectionRegistry::class)`.
#[derive(Default)]
pub struct MockConnections {
    /// `willReturnMap()`: the connections by name.
    pub connections: Vec<(String, MockedConnection)>,
    /// `willReturn($connection)`: the connection for any name.
    pub any: Option<MockedConnection>,
    /// `getConnectionNames()` gives the names of `connections`.
    pub with_names: bool,
    /// `getConnection()` throws an `\InvalidArgumentException` with this
    /// message.
    pub throws: Option<&'static str>,
    pub calls: Mutex<Vec<Option<String>>>,
}

impl MockConnections {
    /// `getConnection()` gives `connection` for any name.
    pub fn of(connection: &Arc<MockConnection>) -> Arc<Self> {
        Arc::new(Self {
            any: Some(Some(Arc::clone(connection))),
            ..Self::default()
        })
    }

    /// `getConnection()` gives the connection of the name.
    pub fn map(connections: &[(&str, MockedConnection)], with_names: bool) -> Arc<Self> {
        Arc::new(Self {
            connections: connections
                .iter()
                .map(|(name, connection)| ((*name).to_owned(), connection.clone()))
                .collect(),
            with_names,
            ..Self::default()
        })
    }

    /// `getConnection()` throws `new \InvalidArgumentException($message)`.
    pub fn throwing(message: &'static str) -> Arc<Self> {
        Arc::new(Self {
            throws: Some(message),
            ..Self::default()
        })
    }

    pub fn calls(&self) -> Vec<Option<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl DbalConnections for MockConnections {
    fn get_default_connection_name(&self) -> String {
        "default".to_owned()
    }

    fn get_connection(
        &self,
        name: Option<&str>,
    ) -> std::result::Result<RegisteredConnection, Thrown> {
        self.calls.lock().unwrap().push(name.map(str::to_owned));
        if let Some(message) = self.throws {
            return Err(Thrown::new("InvalidArgumentException", message, 0));
        }
        let connection = self.any.clone().unwrap_or_else(|| {
            self.connections
                .iter()
                .find(|(known, _)| Some(known.as_str()) == name)
                .map(|(_, connection)| connection.clone())
                .expect("a mocked connection")
        });
        Ok(connection.map_or_else(
            || RegisteredConnection::Other("stdClass".to_owned()),
            |connection| RegisteredConnection::Dbal(connection),
        ))
    }

    fn get_connection_names(&self) -> Vec<(String, String)> {
        if !self.with_names {
            return Vec::new();
        }
        self.connections
            .iter()
            .map(|(name, _)| (name.clone(), format!("doctrine.dbal.{name}_connection")))
            .collect()
    }
}
