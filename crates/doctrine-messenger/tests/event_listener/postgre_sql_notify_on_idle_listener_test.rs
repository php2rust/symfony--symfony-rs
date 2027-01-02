//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\EventListener\PostgreSqlNotifyOnIdleListenerTest.php.
//!
//! The driver's `getNativeConnection()->getNotify()` is the DBAL
//! connection's `get_notify()` here.
//!
//! Upstream: symfony/doctrine-messenger Tests/EventListener/PostgreSqlNotifyOnIdleListenerTest.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::clock::microtime;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::event_listener::PostgreSqlNotifyOnIdleListener;
use php2rs_rustfony_doctrine_messenger::transport::{DbalConnection, PostgreSqlConnection};
use php2rust_doctrine_dbal::Exception as DbalException;
use php2rust_doctrine_dbal::platforms::PostgreSQLPlatform;
use symfony_clock::{ClockInterface, MockClock, TimeZoneInput};
use symfony_event_dispatcher::{
    ContractsEventDispatcherInterface as _, EventDispatcher, EventDispatcherInterface as _,
    EventObject, EventSubscriber, Listener, Subscription,
};
use symfony_messenger::Envelope;
use symfony_messenger::cooldown::CooldownStatus;
use symfony_messenger::event::{
    WorkerMessageFailedEvent, WorkerMessageHandledEvent, WorkerMessageReceivedEvent,
    WorkerRunningEvent, WorkerStartedEvent, WorkerTransportCoolingDownEvent,
};
use symfony_messenger::exception::Throwable;

use crate::support::{
    Expect, MockDbal, MockResult, create_worker_with_transports, dbal_exception, lock, map,
    runtime_exception, std_class, string_of,
};

const LOGIC_EXCEPTION: &str = "LogicException";

fn pg_driver() -> Arc<MockDbal> {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeStatement", Expect::any().returns(1));
    driver
}

/// `createPostgreSqlConnection($additionalConfig)`.
fn create_postgre_sql_connection(
    additional_config: Vec<(&str, Value)>,
) -> Arc<PostgreSqlConnection> {
    let mut config = map(additional_config);
    if config.get(&Key::from("table_name")).is_none() {
        config.insert("table_name", Value::from("queue_table"));
    }
    Arc::new(PostgreSqlConnection::new(
        config,
        pg_driver() as Arc<dyn DbalConnection>,
    ))
}

fn postgre_sql_connection(
    config: Vec<(&str, Value)>,
    driver: &Arc<MockDbal>,
) -> Arc<PostgreSqlConnection> {
    Arc::new(PostgreSqlConnection::new(
        map(config),
        Arc::clone(driver) as Arc<dyn DbalConnection>,
    ))
}

fn started(transport_names: &[&str]) -> WorkerStartedEvent {
    WorkerStartedEvent::new(create_worker_with_transports(transport_names), None, 0)
}

fn running(transport_names: &[&str], is_idle: bool) -> WorkerRunningEvent {
    WorkerRunningEvent::new(create_worker_with_transports(transport_names), is_idle)
}

#[test]
fn testListenIsCalledOnWorkerStarted() {
    let connection = create_postgre_sql_connection(vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", Arc::clone(&connection));

    assert!(!connection.is_listening());

    listener.on_worker_started(&started(&["async"])).unwrap();

    assert!(connection.is_listening());
}

#[test]
fn testListenIsNotCalledForUnknownTransport() {
    let connection = create_postgre_sql_connection(vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", Arc::clone(&connection));

    listener.on_worker_started(&started(&["other"])).unwrap();

    assert!(!connection.is_listening());
}

#[test]
fn testNoWaitWhenWorkerIsNotIdle() {
    let connection = create_postgre_sql_connection(vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    listener.on_worker_started(&started(&["async"])).unwrap();

    // isIdle=false, should not try to wait
    listener
        .on_worker_running(&mut running(&["async"], false))
        .unwrap();
}

#[test]
fn testNoWaitWhenNoPostgreSqlConnection() {
    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);

    listener.on_worker_started(&started(&["other"])).unwrap();
    listener
        .on_worker_running(&mut running(&["other"], true))
        .unwrap();
}

#[test]
fn testNoWaitWhenTimeoutsAreZero() {
    let connection = create_postgre_sql_connection(vec![
        ("get_notify_timeout", Value::Int(0)),
        ("check_delayed_interval", Value::Int(0)),
    ]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    listener.on_worker_started(&started(&["async"])).unwrap();

    // Both timeouts are 0: should return immediately without blocking
    listener
        .on_worker_running(&mut running(&["async"], true))
        .unwrap();
}

#[test]
fn testMultipleTransportsOnlyFirstGetsDbListen() {
    let driver = pg_driver();

    let conn1 = postgre_sql_connection(vec![("table_name", Value::from("queue_table"))], &driver);
    let conn2 = postgre_sql_connection(vec![("table_name", Value::from("queue_table"))], &driver);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("high", Arc::clone(&conn1));
    listener.add_connection("low", Arc::clone(&conn2));

    listener
        .on_worker_started(&started(&["high", "low"]))
        .unwrap();

    // Only the active (first) connection should have LISTEN registered on DB
    assert!(conn1.is_listening());
    // The second connection should NOT have LISTEN registered on DB
    assert!(!conn2.is_listening());
}

#[test]
fn testMismatchedTableNamesThrows() {
    let driver = pg_driver();

    let conn1 = postgre_sql_connection(vec![("table_name", Value::from("table_a"))], &driver);
    let conn2 = postgre_sql_connection(vec![("table_name", Value::from("table_b"))], &driver);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("high", conn1);
    listener.add_connection("low", conn2);

    let Err(e) = listener.on_worker_started(&started(&["high", "low"])) else {
        panic!("onWorkerStarted() should throw");
    };
    assert!(e.is_a(LOGIC_EXCEPTION));
    assert!(e.message().to_string().contains("table_name"));
}

#[test]
fn testMismatchedDriverConnectionsThrows() {
    let conn1 = postgre_sql_connection(
        vec![("table_name", Value::from("queue_table"))],
        &pg_driver(),
    );
    let conn2 = postgre_sql_connection(
        vec![("table_name", Value::from("queue_table"))],
        &pg_driver(),
    );

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("high", conn1);
    listener.add_connection("low", conn2);

    let Err(e) = listener.on_worker_started(&started(&["high", "low"])) else {
        panic!("onWorkerStarted() should throw");
    };
    assert!(e.is_a(LOGIC_EXCEPTION));
    assert!(e.message().to_string().contains("DBAL connection"));
}

#[test]
fn testSingleTransportDoesNotThrowValidation() {
    let connection = create_postgre_sql_connection(vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", Arc::clone(&connection));

    listener.on_worker_started(&started(&["async"])).unwrap();

    assert!(connection.is_listening());
}

#[test]
fn testGetSubscribedEvents() {
    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    let events: Vec<(&str, &str, i64)> = listener
        .subscribed_events()
        .into_iter()
        .map(|(event, subscription)| match subscription {
            Subscription::Method(method) => (event, method, 0),
            Subscription::Prioritized(method, priority) => (event, method, priority),
            _ => (event, "", 0),
        })
        .collect();
    assert_eq!(
        vec![
            (WorkerStartedEvent::CLASS, "onWorkerStarted", 0),
            (
                WorkerMessageReceivedEvent::CLASS,
                "onMessageReceived",
                -1024
            ),
            (WorkerMessageHandledEvent::CLASS, "onMessageSettled", 0),
            (WorkerMessageFailedEvent::CLASS, "onMessageSettled", 0),
            (WorkerRunningEvent::CLASS, "onWorkerRunning", 1024),
            (
                WorkerTransportCoolingDownEvent::CLASS,
                "onTransportCoolingDown",
                0,
            ),
        ],
        events
    );
}

/// `['message' => 'queue_table', 'pid' => 42, 'payload' => $payload]`.
fn notification(payload: &str) -> PhpArray {
    map(vec![
        ("message", Value::from("queue_table")),
        ("pid", Value::Int(42)),
        ("payload", Value::from(payload)),
    ])
}

/// The `date` of a `DateTimeImmutable` object, as PostgreSQL's
/// `DateTimeImmutableType` sends it (`Y-m-d H:i:s`).
fn database_value(date: &Value) -> String {
    let Value::Object(object) = date else {
        panic!("not a date: {date:?}");
    };
    let date = string_of(
        &object
            .properties()
            .get(&Key::from("date"))
            .cloned()
            .unwrap(),
    );
    date[..19].to_owned()
}

/// `createConnectionWithGetNotifyCapture($config, $delayedAvailableAt,
/// $notifications)`.
fn create_connection_with_get_notify_capture(
    config: Vec<(&str, Value)>,
    delayed_available_at: Option<String>,
    notifications: Vec<PhpArray>,
) -> (
    Arc<PostgreSqlConnection>,
    Arc<Mutex<Vec<i64>>>,
    Arc<MockDbal>,
) {
    let result = MockResult::new();
    let driver =
        Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())).result(&result));
    driver.on("executeStatement", Expect::any().returns(1));

    // For getEarliestDelayedMessageTime(), applies "available_at > ?" to the values sent to the database
    driver.on(
        "executeQuery",
        Expect::any().callback(move |args| {
            let Value::Array(params) = &args[1] else {
                panic!("no parameters");
            };
            let now = database_value(&params.get(&Key::Int(1)).cloned().unwrap());
            let fetch_one = match &delayed_available_at {
                Some(available_at) if available_at.as_str() > now.as_str() => {
                    Value::from(available_at.as_str())
                }
                _ => Value::Bool(false),
            };
            result.on("fetchOne", Expect::any().returns(fetch_one));
            Ok(Value::Null)
        }),
    );

    let captured_timeouts = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&captured_timeouts);
    driver.on(
        "getNotify",
        Expect::any().callback(move |args| {
            lock(&captured).push(php2rs_compatibility_tools::value::ops::to_int(&args[0]));
            Ok(Value::Null)
        }),
    );
    lock(&driver.notifications).extend(notifications);

    let mut config = map(config);
    for (key, value) in [("table_name", "queue_table"), ("queue_name", "default")] {
        if config.get(&Key::from(key)).is_none() {
            config.insert(key, Value::from(value));
        }
    }
    let connection = Arc::new(PostgreSqlConnection::new(
        config,
        Arc::clone(&driver) as Arc<dyn DbalConnection>,
    ));

    (connection, captured_timeouts, driver)
}

fn timeout(ms: i64) -> Vec<(&'static str, Value)> {
    vec![("get_notify_timeout", Value::Int(ms))]
}

/// `onWorkerStarted()` and one idle `onWorkerRunning()` of a listener
/// on `connection` as the `async` transport: whether the worker skips
/// its sleep.
fn run_idle_async(connection: Arc<PostgreSqlConnection>) -> bool {
    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    listener.on_worker_started(&started(&["async"])).unwrap();
    let mut event = running(&["async"], true);
    listener.on_worker_running(&mut event).unwrap();
    event.should_skip_sleep()
}

#[test]
fn testTheWorkerSleepsWhenNoNotificationArrivesBeforeTheTimeout() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let skip_sleep = run_idle_async(connection);

    assert_eq!(1, lock(&captured_timeouts).len());
    assert!(!skip_sleep);
}

/// A dispatcher with a listener on `connection` as the `async` transport.
fn subscribed_dispatcher(connection: Arc<PostgreSqlConnection>) -> EventDispatcher {
    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);
    let dispatcher = EventDispatcher::new();
    subscribe(&dispatcher, listener);
    dispatcher
}

fn subscribe(dispatcher: &EventDispatcher, listener: PostgreSqlNotifyOnIdleListener) {
    dispatcher
        .add_subscriber(Arc::new(listener) as Arc<dyn EventSubscriber>)
        .unwrap();
}

/// `$dispatcher->dispatch($event)`.
fn dispatch<E: EventObject>(dispatcher: &EventDispatcher, mut event: E) -> E {
    dispatcher.dispatch(&mut event, None).unwrap();
    event
}

fn empty_envelope() -> Envelope {
    Envelope::new(std_class(), vec![])
}

#[test]
fn testNoWaitWhileMessagesAreNotSettled() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);
    let dispatcher = subscribed_dispatcher(connection);
    let received = || WorkerMessageReceivedEvent::new(empty_envelope(), "async");

    dispatch(&dispatcher, started(&["async"]));
    dispatch(&dispatcher, received());
    dispatch(&dispatcher, received());

    let event = dispatch(&dispatcher, running(&["async"], true));
    assert!(lock(&captured_timeouts).is_empty());
    assert!(!event.should_skip_sleep());

    dispatch(
        &dispatcher,
        WorkerMessageHandledEvent::new(empty_envelope(), "async"),
    );
    dispatch(&dispatcher, running(&["async"], true));
    assert!(lock(&captured_timeouts).is_empty());

    dispatch(
        &dispatcher,
        WorkerMessageFailedEvent::new(empty_envelope(), "async", runtime_exception("")),
    );
    dispatch(&dispatcher, running(&["async"], true));
    assert_eq!(1, lock(&captured_timeouts).len());
}

#[test]
fn testSkippedMessagesDoNotPreventWaiting() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);
    let dispatcher = subscribed_dispatcher(connection);
    dispatcher
        .add_listener(
            WorkerMessageReceivedEvent::CLASS,
            Listener::closure(|event, _, _| {
                if let Some(event) = event.downcast_mut::<WorkerMessageReceivedEvent>() {
                    event.should_handle(Some(false));
                }
                Ok(())
            }),
            0,
        )
        .unwrap();

    dispatch(&dispatcher, started(&["async"]));
    dispatch(
        &dispatcher,
        WorkerMessageReceivedEvent::new(empty_envelope(), "async"),
    );
    dispatch(&dispatcher, running(&["async"], true));

    assert_eq!(1, lock(&captured_timeouts).len());
}

#[test]
fn testTheWorkerCanBeStoppedAfterTheWait() {
    let (connection, captured_timeouts, _driver) = create_connection_with_get_notify_capture(
        timeout(60000),
        None,
        vec![notification("default")],
    );

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    let waits = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&waits);
    let dispatcher = EventDispatcher::new();
    dispatcher
        .add_listener(
            WorkerRunningEvent::CLASS,
            Listener::closure(move |_, _, _| {
                lock(&seen).clone_from(&lock(&captured_timeouts));
                Ok(())
            }),
            0,
        )
        .unwrap();
    subscribe(&dispatcher, listener);

    dispatch(&dispatcher, started(&["async"]));
    dispatch(&dispatcher, running(&["async"], true));

    assert_eq!(vec![60000, 0], *lock(&waits));
}

#[test]
fn testTheWorkerPollsAgainRightAwayWhenANotificationArrives() {
    let (connection, captured_timeouts, _driver) = create_connection_with_get_notify_capture(
        timeout(60000),
        None,
        vec![notification("default")],
    );

    let skip_sleep = run_idle_async(connection);

    assert_eq!(vec![60000, 0], *lock(&captured_timeouts));
    assert!(skip_sleep);
}

#[test]
fn testTheWorkerSleepsWhenTheNotificationIsForAnotherQueue() {
    let (connection, captured_timeouts, _driver) = create_connection_with_get_notify_capture(
        timeout(60000),
        None,
        vec![notification("other")],
    );

    let skip_sleep = run_idle_async(connection);

    assert_eq!(vec![60000, 0], *lock(&captured_timeouts));
    assert!(!skip_sleep);
}

#[test]
fn testTheWorkerPollsAgainRightAwayWhenANotificationArrivesForAnyOfItsQueues() {
    let (high, _, driver) = create_connection_with_get_notify_capture(
        vec![
            ("get_notify_timeout", Value::Int(60000)),
            ("queue_name", Value::from("high")),
        ],
        None,
        vec![notification("low")],
    );
    let low = postgre_sql_connection(
        vec![
            ("table_name", Value::from("queue_table")),
            ("queue_name", Value::from("low")),
            ("get_notify_timeout", Value::Int(60000)),
        ],
        &driver,
    );

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("high", high);
    listener.add_connection("low", low);

    listener
        .on_worker_started(&started(&["high", "low"]))
        .unwrap();
    let mut event = running(&["high", "low"], true);
    listener.on_worker_running(&mut event).unwrap();

    assert!(event.should_skip_sleep());
}

#[test]
fn testABacklogOfNotificationsCostsASinglePoll() {
    // one NOTIFY per message inserted while the worker was busy handling other messages
    let (connection, captured_timeouts, _driver) = create_connection_with_get_notify_capture(
        timeout(60000),
        None,
        vec![
            notification("default"),
            notification("default"),
            notification("default"),
        ],
    );

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    listener.on_worker_started(&started(&["async"])).unwrap();
    let mut event = running(&["async"], true);
    listener.on_worker_running(&mut event).unwrap();

    assert_eq!(vec![60000, 0, 0, 0], *lock(&captured_timeouts));
    assert!(event.should_skip_sleep());

    let mut event = running(&["async"], true);
    listener.on_worker_running(&mut event).unwrap();

    assert_eq!(vec![60000, 0, 0, 0, 60000], *lock(&captured_timeouts));
    assert!(!event.should_skip_sleep());
}

/// `onWorkerStarted()` with `$deadline` and `$idleTimeout`, then one idle
/// `onWorkerRunning()`.
fn run_idle(
    listener: &PostgreSqlNotifyOnIdleListener,
    transport_names: &[&str],
    deadline: Option<f64>,
    idle_timeout: i64,
) {
    let worker = create_worker_with_transports(transport_names);
    listener
        .on_worker_started(&WorkerStartedEvent::new(
            worker.clone(),
            deadline,
            idle_timeout,
        ))
        .unwrap();
    listener
        .on_worker_running(&mut WorkerRunningEvent::new(worker, true))
        .unwrap();
}

#[test]
fn testTimeoutCappedByDeadline() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    run_idle(&listener, &["async"], Some(microtime() + 2.0), 0);

    let captured_timeouts = lock(&captured_timeouts);
    assert_eq!(1, captured_timeouts.len());
    assert!(captured_timeouts[0] > 0);
    assert!(captured_timeouts[0] <= 2500);
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC").unwrap()
}

/// `(new \DateTimeImmutable("+$seconds seconds", new \DateTimeZone('UTC')))->format('Y-m-d H:i:s.u')`.
fn in_seconds(seconds: i64) -> String {
    let now = DateTimeImmutable::now(utc());
    DateTimeImmutable::from_timestamp(now.timestamp() + seconds, now.microsecond(), utc())
        .format("Y-m-d H:i:s.u")
}

#[test]
fn testTimeoutCappedByDelayedMessage() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), Some(in_seconds(3)), vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    run_idle(&listener, &["async"], None, 0);

    let captured_timeouts = lock(&captured_timeouts);
    assert_eq!(1, captured_timeouts.len());
    assert!(captured_timeouts[0] > 0);
    assert!(captured_timeouts[0] <= 4000);
}

#[test]
fn testTimeoutCappedByDelayedMessageWhenTheClockIsNotInUtc() {
    let (connection, captured_timeouts, _driver) = create_connection_with_get_notify_capture(
        timeout(60000),
        Some("2024-05-02 10:00:30".to_owned()),
        vec![],
    );

    let clock = MockClock::new(
        "2024-05-02 12:00:00",
        Some(TimeZoneInput::Name("Europe/Paris")),
    )
    .unwrap();
    let listener =
        PostgreSqlNotifyOnIdleListener::new(None, Some(Arc::new(clock) as Arc<dyn ClockInterface>));
    listener.add_connection("async", connection);

    run_idle(&listener, &["async"], None, 0);

    assert_eq!(vec![30000], *lock(&captured_timeouts));
}

#[test]
fn testTimeoutCappedByCooldown() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let clock = Arc::new(MockClock::new("2026-12-24 10:00:00 UTC", None).unwrap());
    let listener = PostgreSqlNotifyOnIdleListener::new(
        None,
        Some(Arc::clone(&clock) as Arc<dyn ClockInterface>),
    );
    listener.add_connection("async", connection);
    let run = || {
        listener
            .on_worker_running(&mut running(&["async"], true))
            .unwrap();
        lock(&captured_timeouts).clone()
    };

    listener.on_worker_started(&started(&["async"])).unwrap();
    let end = clock.now().modify("+3 seconds").unwrap().into();
    listener.on_transport_cooling_down(&WorkerTransportCoolingDownEvent::new(
        "async",
        CooldownStatus::until(end),
    ));
    assert_eq!(vec![3000], run());

    // the worker polls the transport before the next wait
    clock.sleep(3.0).unwrap();
    assert_eq!(vec![3000], run());

    assert_eq!(vec![3000, 60000], run());
}

#[test]
fn testNoWaitWhenTheEndOfACooldownIsNotKnown() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    listener.on_worker_started(&started(&["async"])).unwrap();
    listener.on_transport_cooling_down(&WorkerTransportCoolingDownEvent::new(
        "async",
        CooldownStatus::indefinite(),
    ));
    listener
        .on_worker_running(&mut running(&["async"], true))
        .unwrap();

    assert!(lock(&captured_timeouts).is_empty());

    listener.on_message_received(&mut WorkerMessageReceivedEvent::new(
        empty_envelope(),
        "async",
    ));
    listener.on_message_settled();
    listener
        .on_worker_running(&mut running(&["async"], true))
        .unwrap();
    assert_eq!(vec![60000], *lock(&captured_timeouts));
}

#[test]
fn testTimeoutUsesMinOfAllConstraints() {
    // Delayed message in 10 seconds, deadline in 5 seconds, config 60s
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), Some(in_seconds(10)), vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    run_idle(&listener, &["async"], Some(microtime() + 5.0), 0);

    // Should pick deadline (5s) as minimum over delayed (10s) and config (60s)
    let captured_timeouts = lock(&captured_timeouts);
    assert_eq!(1, captured_timeouts.len());
    assert!(captured_timeouts[0] > 0);
    assert!(captured_timeouts[0] <= 5500);
}

#[test]
fn testNoWaitWhenDeadlineAlreadyPassed() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("async", connection);

    // Use a deadline already in the past
    run_idle(&listener, &["async"], Some(microtime() - 1.0), 0);

    // Should not call waitForNotify when deadline has passed
    assert!(lock(&captured_timeouts).is_empty());
}

#[test]
fn testTimeoutCappedBySleepWhenNonPgTransportsPresent() {
    let (connection, captured_timeouts, _driver) =
        create_connection_with_get_notify_capture(timeout(60000), None, vec![]);

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("pg_transport", connection);

    // Worker consumes from both a PG and a non-PG transport
    // sleep = 2_000_000 microseconds = 2s → cap should be 2000ms
    run_idle(
        &listener,
        &["pg_transport", "redis_transport"],
        None,
        2_000_000,
    );

    let captured_timeouts = lock(&captured_timeouts);
    assert_eq!(1, captured_timeouts.len());
    assert!(captured_timeouts[0] <= 2000);
    assert!(captured_timeouts[0] > 0);
}

#[test]
fn testTimeoutNotCappedBySleepWhenAllTransportsArePg() {
    let (conn1, captured_timeouts, driver) = create_connection_with_get_notify_capture(
        vec![
            ("queue_name", Value::from("default")),
            ("get_notify_timeout", Value::Int(60000)),
        ],
        None,
        vec![],
    );
    let conn2 = postgre_sql_connection(
        vec![
            ("table_name", Value::from("queue_table")),
            ("queue_name", Value::from("other")),
            ("get_notify_timeout", Value::Int(60000)),
        ],
        &driver,
    );

    let listener = PostgreSqlNotifyOnIdleListener::new(None, None);
    listener.add_connection("high", conn1);
    listener.add_connection("low", conn2);

    // All transports are PG, idleTimeout = 1s → should NOT cap to 1000ms
    run_idle(&listener, &["high", "low"], None, 1_000_000);

    // Without sleep cap, the full 60000ms config timeout should be used
    assert_eq!(vec![60000], *lock(&captured_timeouts));
}

/// `new ConnectionException(...)`: the server refuses the connection.
fn connection_refused() -> Throwable {
    dbal_exception(
        DbalException::CONNECTION_EXCEPTION_DRIVER,
        "SQLSTATE[08006] [7] connection to server failed: Connection refused",
    )
}

/// A logger that keeps the level of each record but `debug`.
#[derive(Default)]
struct LevelLogger(Mutex<Vec<String>>);

impl psr_log::LoggerInterface for LevelLogger {
    fn log(&self, level: psr_log::LogLevel, _message: &str, _context: psr_log::Context) {
        let level = level.to_string();
        if level != "debug" {
            lock(&self.0).push(level);
        }
    }
}

/// A listener on `driver`, whose worker started.
fn started_listener(
    driver: &Arc<MockDbal>,
    logger: Option<&Arc<LevelLogger>>,
) -> PostgreSqlNotifyOnIdleListener {
    let logger = logger.map(|logger| Arc::clone(logger) as Arc<dyn psr_log::LoggerInterface>);
    let listener = PostgreSqlNotifyOnIdleListener::new(logger, None);
    listener.add_connection(
        "async",
        postgre_sql_connection(vec![("table_name", Value::from("queue_table"))], driver),
    );
    listener.on_worker_started(&started(&["async"])).unwrap();
    listener
}

fn postgre_sql_driver() -> Arc<MockDbal> {
    let driver = Arc::new(MockDbal::with_platform(Arc::new(PostgreSQLPlatform::new())));
    driver.on("executeStatement", Expect::any().returns(1));
    driver
}

#[test]
fn testNoWaitWhenTheDatabaseIsUnreachable() {
    let driver = postgre_sql_driver();
    driver.on("executeQuery", Expect::any().throws(connection_refused()));
    driver.on("close", Expect::once());
    driver.on("getNotify", Expect::never());

    let logger = Arc::new(LevelLogger::default());
    let listener = started_listener(&driver, Some(&logger));

    listener
        .on_worker_running(&mut running(&["async"], true))
        .unwrap();

    assert_eq!(vec!["warning"], *lock(&logger.0));
}

#[test]
fn testTheLostConnectionIsLoggedOncePerOutage() {
    let down = Arc::new(AtomicBool::new(true));
    let driver = postgre_sql_driver();
    let is_down = Arc::clone(&down);
    driver.on(
        "executeQuery",
        Expect::any().callback(move |_| {
            if is_down.load(Ordering::SeqCst) {
                return Err(connection_refused());
            }
            Ok(Value::Null)
        }),
    );

    let logger = Arc::new(LevelLogger::default());
    let listener = started_listener(&driver, Some(&logger));

    let mut idle = running(&["async"], true);
    for is_down in [true, true, true, false, false, true, true] {
        down.store(is_down, Ordering::SeqCst);
        listener.on_worker_running(&mut idle).unwrap();
    }

    assert_eq!(vec!["warning", "info", "warning"], *lock(&logger.0));
}

#[test]
fn testErrorsOtherThanALostConnectionAreThrown() {
    let driver = postgre_sql_driver();
    driver.on(
        "executeQuery",
        Expect::any().callback(|args| {
            if string_of(&args[0]) != "SELECT 1" {
                return Err(dbal_exception(
                    DbalException::DRIVER_EXCEPTION,
                    "SQLSTATE[42703]: Undefined column: 7 ERROR:  column \"available_at\" does not exist",
                ));
            }
            Ok(Value::Null)
        }),
    );

    let listener = started_listener(&driver, None);

    let Err(e) = listener.on_worker_running(&mut running(&["async"], true)) else {
        panic!("the error should be thrown");
    };
    assert!(e.is_a(DbalException::DRIVER_EXCEPTION));
}
