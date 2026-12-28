//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\PostgreSqlConnectionTest.php.
//!
//! The driver's `getNativeConnection()->getNotify()` is the DBAL
//! connection's `get_notify()` here, and `__destruct()` is the drop of
//! the connection: the tests check the `UNLISTEN` it runs.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/PostgreSqlConnectionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::{
    ConnectionInterface, DbalConnection, DoctrineReceiver, PostgreSqlConnection,
};
use php2rust_doctrine_dbal::Exception as DbalException;
use php2rust_doctrine_dbal::platforms::PostgreSQLPlatform;
use rstest::rstest;
use symfony_clock::{ClockInterface, MockClock};
use symfony_messenger::Worker;
use symfony_messenger::transport::receiver::Receiver;
use symfony_messenger::worker::{RunOptions, WorkerOptions};

use crate::support::{
    EmptyReceiver, Expect, MockDbal, StubBus, dbal_exception, dbal_stub_exception, lock, map,
    string_of,
};

const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

fn connection(configuration: Vec<(&str, Value)>, driver: &Arc<MockDbal>) -> PostgreSqlConnection {
    PostgreSqlConnection::new(
        map(configuration),
        Arc::clone(driver) as Arc<dyn DbalConnection>,
    )
}

fn table(name: &str) -> Vec<(&'static str, Value)> {
    vec![("table_name", Value::from(name))]
}

/// The statements `executeStatement()` gets, and its return value.
fn capture_statements(driver: &MockDbal) -> Arc<Mutex<Vec<String>>> {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&statements);
    driver.on(
        "executeStatement",
        Expect::any().callback(move |args| {
            lock(&captured).push(string_of(&args[0]));
            Ok(Value::Int(1))
        }),
    );
    statements
}

/// The timeouts `getNotify()` gets.
fn capture_notify_timeouts(driver: &MockDbal) -> Arc<Mutex<Vec<i64>>> {
    let timeouts = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&timeouts);
    driver.on(
        "getNotify",
        Expect::any().callback(move |args| {
            lock(&captured).push(php2rs_compatibility_tools::value::ops::to_int(&args[0]));
            Ok(Value::Null)
        }),
    );
    timeouts
}

/// `['message' => $message, 'pid' => 42, 'payload' => $payload]`.
fn notification(message: &str, payload: &str) -> PhpArray {
    map(vec![
        ("message", Value::from(message)),
        ("pid", Value::Int(42)),
        ("payload", Value::from(payload)),
    ])
}

#[rstest]
#[case::check_delayed_interval(
    "check_delayed_interval=1m",
    "Option \"check_delayed_interval\" of the Doctrine Messenger transport must be an integer."
)]
#[case::get_notify_timeout(
    "get_notify_timeout=abc",
    "Option \"get_notify_timeout\" of the Doctrine Messenger transport must be an integer."
)]
fn testBuildConfigurationWithInvalidQueryOptions(#[case] query: &str, #[case] message: &str) {
    let Err(e) = PostgreSqlConnection::build_configuration(
        &format!("doctrine://default?{query}"),
        &PhpArray::new(),
    ) else {
        panic!("\"{query}\" should have been rejected.");
    };
    assert!(e.is_a(INVALID_ARGUMENT_EXCEPTION));
    assert_eq!(message, e.message().to_string());
}

#[test]
fn testListenOnConnection() {
    let driver = Arc::new(MockDbal::new());
    driver.on("isConnected", Expect::any().returns(true));
    let statements = capture_statements(&driver);

    let connection = connection(table("queue_table"), &driver);

    assert!(!connection.is_listening());

    connection.listen(true).unwrap();

    assert!(connection.is_listening());

    drop(connection);

    assert_eq!(
        vec!["LISTEN \"queue_table\"", "UNLISTEN \"queue_table\""],
        *lock(&statements)
    );
}

#[test]
fn testWaitForNotifyCallsListenAndGetNotify() {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeStatement", Expect::any().returns(1));
    let timeouts = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&timeouts);
    driver.on(
        "getNotify",
        Expect::once().callback(move |args| {
            lock(&captured).push(php2rs_compatibility_tools::value::ops::to_int(&args[0]));
            Ok(Value::Null)
        }),
    );

    let connection = connection(table("queue_table"), &driver);

    let result = connection.wait_for_notify(60000, None).unwrap();

    assert!(!result);
    assert!(connection.is_listening());
    assert_eq!(vec![60000], *lock(&timeouts));
}

#[test]
fn testWaitForNotifyDrainsTheNotificationsThatQueuedUp() {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeStatement", Expect::any().returns(1));
    let timeouts = capture_notify_timeouts(&driver);
    lock(&driver.notifications).extend((0..3).map(|_| notification("queue_table", "default")));

    let connection = connection(table("queue_table"), &driver);

    assert!(connection.wait_for_notify(60000, None).unwrap());
    assert_eq!(vec![60000, 0, 0, 0], *lock(&timeouts));
    assert!(lock(&driver.notifications).is_empty());

    assert!(!connection.wait_for_notify(60000, None).unwrap());
    assert_eq!(vec![60000, 0, 0, 0, 60000], *lock(&timeouts));
}

#[test]
fn testWaitForNotifyIgnoresTheNotificationsOfOtherQueues() {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeStatement", Expect::any().returns(1));
    let timeouts = capture_notify_timeouts(&driver);

    let connection = connection(
        vec![
            ("table_name", Value::from("queue_table")),
            ("queue_name", Value::from("high")),
        ],
        &driver,
    );

    lock(&driver.notifications).extend([
        notification("queue_table", "low"),
        notification("other_channel", "high"),
    ]);
    assert!(!connection.wait_for_notify(60000, None).unwrap());
    assert_eq!(vec![60000, 0, 0], *lock(&timeouts));

    lock(&driver.notifications).extend([
        notification("queue_table", "low"),
        notification("queue_table", "high"),
    ]);
    assert!(connection.wait_for_notify(60000, None).unwrap());
    assert!(lock(&driver.notifications).is_empty());

    lock(&driver.notifications).push_back(notification("queue_table", "low"));
    assert!(
        connection
            .wait_for_notify(60000, Some(&["high".to_owned(), "low".to_owned()]))
            .unwrap()
    );
}

/// `createConnectionWithNotifyTimeoutCapture($configuration)`.
fn create_connection_with_notify_timeout_capture(
    configuration: Vec<(&str, Value)>,
) -> (PostgreSqlConnection, Arc<MockDbal>, Arc<Mutex<Vec<i64>>>) {
    let driver = Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())));
    driver.on("executeStatement", Expect::any().returns(1));
    let timeouts = capture_notify_timeouts(&driver);
    (connection(configuration, &driver), driver, timeouts)
}

#[test]
fn testWorkerKeepsPollingItsOtherReceiversWhileThePostgreSqlQueueIsEmpty() {
    let clock = Arc::new(MockClock::new("now", None).unwrap());
    let started_at = clock.now().get_timestamp();

    // a blocking getNotify() would move the clock forward
    let driver = Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())));
    driver.on("executeStatement", Expect::any().returns(1));
    let sleeping_clock = Arc::clone(&clock);
    driver.on(
        "getNotify",
        Expect::any().callback(move |args| {
            #[expect(clippy::cast_precision_loss, reason = "a timeout in milliseconds")]
            let seconds = php2rs_compatibility_tools::value::ops::to_int(&args[0]) as f64 / 1000.0;
            sleeping_clock.sleep(seconds).unwrap();
            Ok(Value::Null)
        }),
    );
    let connection = connection(table("queue_table"), &driver);

    let other_receiver = Arc::new(EmptyReceiver::default());

    let worker = Worker::new(
        vec![
            (
                "pgsql".to_owned(),
                Arc::new(DoctrineReceiver::new(Arc::new(connection), None)) as Receiver,
            ),
            ("other".to_owned(), Arc::clone(&other_receiver) as Receiver),
        ],
        Arc::new(StubBus),
        WorkerOptions {
            clock: Some(Arc::clone(&clock) as Arc<dyn ClockInterface>),
            ..WorkerOptions::default()
        },
    );

    worker
        .run(&RunOptions {
            sleep: 1_000_000,
            time_limit: Some(5.0),
            ..RunOptions::default()
        })
        .unwrap();

    assert_eq!(5, *lock(&other_receiver.calls));
    assert_eq!(5, clock.now().get_timestamp() - started_at);
}

#[test]
fn testGetCollectsNotificationsWithoutWaitingWhenNoExternalListenerIsActive() {
    let (connection, _driver, timeouts) =
        create_connection_with_notify_timeout_capture(table("queue_table"));

    // first get(): queueEmptiedAt === null -> parent::get(), sets queueEmptiedAt
    connection.get(1).unwrap();
    // second/third get(): queueEmptiedAt !== null -> collects pending notifications
    connection.get(1).unwrap();
    connection.get(1).unwrap();

    assert!(connection.is_listening());
    assert_eq!(vec![0, 0], *lock(&timeouts));
}

#[test]
fn testGetDoesNotWaitForNotifyWhenTimeoutIsSetToZero() {
    let (connection, _driver, timeouts) = create_connection_with_notify_timeout_capture(vec![
        ("table_name", Value::from("queue_table")),
        ("get_notify_timeout", Value::Int(0)),
    ]);

    connection.get(1).unwrap();
    connection.get(1).unwrap();

    assert_eq!(vec![0], *lock(&timeouts));
}

#[rstest]
#[case::testGetSkipsBlockingWhenListenCalledExternally(true)]
#[case::testGetSkipsBlockingWhenListenCalledWithoutDatabaseRegistration(false)]
fn testGetSkipsBlockingWhenListenCalledExternally(#[case] register_on_database: bool) {
    let driver = Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())));
    driver.on("executeStatement", Expect::any().returns(1));

    // getNativeConnection should never be called since blocking is skipped
    driver.on("getNotify", Expect::never());

    let connection = connection(table("queue_table"), &driver);

    // External listener calls listen()
    connection.listen(register_on_database).unwrap();

    // get() should always delegate to parent without blocking
    connection.get(1).unwrap();
    connection.get(1).unwrap();
    if register_on_database {
        connection.get(1).unwrap();
    }
}

#[test]
fn testDestructDoesNotThrowWhenTheConnectionIsLost() {
    let driver = Arc::new(MockDbal::new());
    driver.on("isConnected", Expect::any().returns(true));
    let statements = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&statements);
    driver.on(
        "executeStatement",
        Expect::any().callback(move |args| {
            let sql = string_of(&args[0]);
            lock(&captured).push(sql.clone());
            if sql.starts_with("UNLISTEN") {
                return Err(dbal_stub_exception());
            }
            Ok(Value::Int(0))
        }),
    );

    let connection = connection(table("queue_table"), &driver);
    connection.listen(true).unwrap();
    drop(connection);

    assert_eq!(
        vec!["LISTEN \"queue_table\"", "UNLISTEN \"queue_table\""],
        *lock(&statements)
    );
}

#[test]
fn testResetDoesNotReconnectToUnlistenWhenTheConnectionIsClosed() {
    let driver = Arc::new(MockDbal::new());
    driver.on("isConnected", Expect::any().returns(false));
    let statements = capture_statements(&driver);

    let connection = connection(table("queue_table"), &driver);
    connection.listen(true).unwrap();
    connection.reset();

    assert!(!connection.is_listening());
    assert_eq!(vec!["LISTEN \"queue_table\""], *lock(&statements));
}

#[test]
fn testIsListeningReturnsFalseWhenGetHasNotBeenCalled() {
    let driver = Arc::new(MockDbal::new());
    let connection = connection(table("queue_table"), &driver);

    assert!(!connection.is_listening());
}

#[test]
fn testListenWithoutDatabaseRegistration() {
    let driver = Arc::new(MockDbal::new());
    // executeStatement should NOT be called when registerOnDatabase is false
    driver.on("executeStatement", Expect::never());

    let connection = connection(table("queue_table"), &driver);

    connection.listen(false).unwrap();

    // notifyHandledExternally should still be set (get() skips blocking)
    assert!(!connection.is_listening());
}

#[test]
fn testListenWithDatabaseRegistrationIsDefault() {
    let driver = Arc::new(MockDbal::new());
    driver.on("isConnected", Expect::any().returns(true));
    // executeStatement will be called for LISTEN and then UNLISTEN in __destruct
    driver.on("executeStatement", Expect::exactly(2).returns(1));

    let connection = connection(table("queue_table"), &driver);

    connection.listen(true).unwrap();

    assert!(connection.is_listening());
}

#[test]
fn testListenIsForgottenWhenTheConnectionIsLost() {
    let driver = Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())));
    let statements = capture_statements(&driver);
    driver.on(
        "executeQuery",
        Expect::any().throws(dbal_exception(
            DbalException::CONNECTION_EXCEPTION_DRIVER,
            "server closed the connection unexpectedly",
        )),
    );
    driver.on("close", Expect::once());

    let connection = connection(table("queue_table"), &driver);
    connection.listen(true).unwrap();

    assert!(connection.close_if_disconnected().unwrap());
    assert!(!connection.is_listening());

    lock(&statements).clear();
    connection.destruct();
    assert!(lock(&statements).is_empty());
}
