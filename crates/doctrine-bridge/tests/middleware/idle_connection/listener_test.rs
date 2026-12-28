//! Port of `ListenerTest`. The connection mocks count their `close()`
//! calls.
//!
//! Upstream: symfony/doctrine-bridge Tests/Middleware/IdleConnection/ListenerTest.php

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{Handle, PhpArray, PhpObject, Thrown, Value};
use php2rs_rustfony_doctrine_bridge::middleware::idle_connection::{ConnectionExpiries, Listener};
use rstest::rstest;
use symfony_dependency_injection::{Container, ContainerInterface};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::event::RequestEvent;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;

/// `$this->createStub(HttpKernelInterface::class)`.
struct StubKernel;

impl HttpKernelInterface for StubKernel {
    fn handle(&self, _: &RequestHandle, _: i64, _: bool) -> Result<ResponseHandle, Throwable> {
        Err(Arc::new(Thrown::new("Exception", "not called", 0)))
    }
}

/// `$this->createMock(Doctrine\DBAL\Connection::class)`: counts `close()`.
#[derive(Debug, Default)]
struct ConnectionMock {
    closed: Arc<AtomicUsize>,
}

impl PhpObject for ConnectionMock {
    fn class(&self) -> &'static str {
        "Doctrine\\DBAL\\Connection"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        (name == "close").then(|| {
            self.closed.fetch_add(1, Ordering::SeqCst);
            Ok(Value::Null)
        })
    }
}

/// Registers a connection mock as `doctrine.dbal.{name}_connection` and
/// returns its `close()` counter.
fn connection(container: &Container, name: &str) -> Arc<AtomicUsize> {
    let mock = ConnectionMock::default();
    let closed = Arc::clone(&mock.closed);
    container
        .set(
            &format!("doctrine.dbal.{name}_connection"),
            Some(Value::new_object(mock)),
        )
        .unwrap();
    closed
}

fn event(request_type: i64) -> RequestEvent {
    RequestEvent::new(
        Arc::new(StubKernel),
        Handle::new(Request::default()),
        Some(request_type),
    )
}

fn names(expiries: &ConnectionExpiries) -> Vec<String> {
    expiries
        .get_array_copy()
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

#[rstest]
fn testOnKernelRequest() {
    let connection_expiries = ConnectionExpiries::new([
        ("connectionone".to_owned(), time() - 30),
        ("connectiontwo".to_owned(), time() + 40),
    ]);

    let container = Container::new(None);
    connection(&container, "connectionone");

    let listener = Listener::new(connection_expiries.clone(), container);

    listener
        .on_kernel_request(&event(<dyn HttpKernelInterface>::MAIN_REQUEST))
        .unwrap();

    assert_eq!(vec!["connectiontwo"], names(&connection_expiries));
}

#[rstest]
fn testOnKernelRequestClosesEveryExpiredConnection() {
    let connection_expiries = ConnectionExpiries::new([
        ("connectionone".to_owned(), time() - 30),
        ("connectiontwo".to_owned(), time() - 20),
        ("connectionthree".to_owned(), time() + 40),
    ]);

    let container = Container::new(None);
    let one = connection(&container, "connectionone");
    let two = connection(&container, "connectiontwo");
    let three = connection(&container, "connectionthree");

    let listener = Listener::new(connection_expiries.clone(), container);

    listener
        .on_kernel_request(&event(<dyn HttpKernelInterface>::MAIN_REQUEST))
        .unwrap();

    assert_eq!(
        (
            names(&connection_expiries),
            one.load(Ordering::SeqCst),
            two.load(Ordering::SeqCst),
            three.load(Ordering::SeqCst),
        ),
        (vec!["connectionthree".to_owned()], 1, 1, 0),
    );
}

/// Upstream's expiries stub throws from `getArrayCopy()`: a sub-request
/// must not read them. Here an expired entry whose connection is missing
/// stays, which it would not if the listener read the expiries.
#[rstest]
fn testOnKernelRequestShouldSkipSubrequests() {
    let connection_expiries = ConnectionExpiries::new([("connectionone".to_owned(), time() - 30)]);
    let listener = Listener::new(
        connection_expiries.clone(),
        Container::new(None) as Arc<dyn ContainerInterface>,
    );

    listener
        .on_kernel_request(&event(<dyn HttpKernelInterface>::SUB_REQUEST))
        .unwrap();

    assert_eq!(vec!["connectionone"], names(&connection_expiries));
}
