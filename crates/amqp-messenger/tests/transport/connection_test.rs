//! Port of Symfony\Component\Messenger\Bridge\Amqp\Tests\Transport\ConnectionTest.php.
//!
//! The clock is mocked where a test compares the `timestamp` attribute
//! with `time()`, so the second cannot change between the two.
//! `ini_set('amqp.cacert', ...)` has no port: the connection reads no
//! php.ini. `testCredentialsAreNotExposedInTrace` checks the exception's
//! message and debug output: Rust errors have no trace of call arguments.
//!
//! Upstream: symfony/amqp-messenger Tests/Transport/ConnectionTest.php

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::clock::MockClock;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_amqp_messenger::ext_amqp::{
    AMQP_EX_TYPE_DIRECT, AMQP_IMMEDIATE, AMQP_JUST_CONSUME, AMQP_NOPARAM, AmqpChannel,
    AmqpConnection, AmqpEnvelope, AmqpExceptionClass, AmqpExchange, AmqpQueue,
};
use php2rs_rustfony_amqp_messenger::lapin_client::LapinConnection;
use php2rs_rustfony_amqp_messenger::transport::{AmqpStamp, BatchMessage, Connection};
use rstest::rstest;
use symfony_console::pcntl::{self, SignalDisposition};
use symfony_messenger::exception::{Result, Throwable};

use crate::support::{
    DUMMY_MESSAGE, Expect, MockChannel, MockConnection, MockExchange, MockQueue, TestAmqpFactory,
    amqp_exception, empty, list_of, lock, map, map_value, stub_factory, weak,
};

const DEFAULT_EXCHANGE_NAME: &str = "messages";
const INVALID_ARGUMENT: &str = "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";
const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";

/// `\SIGUSR1`.
const SIGUSR1: i64 = 10;

const NOW: i64 = 1_766_000_000;

fn clock() -> MockClock {
    php2rs_compatibility_tools::value::clock::mock(NOW)
}

/// `new Connection($connectionOptions, $exchangeOptions, $queuesOptions)`.
fn connection(
    connection_options: Vec<(&str, Value)>,
    exchange_options: Vec<(&str, Value)>,
    queues_options: Vec<(&str, Value)>,
) -> Connection {
    Connection::new(
        &map(connection_options),
        map(exchange_options),
        map(queues_options),
        None,
    )
    .unwrap()
}

/// The connection options of a DSN without parameters.
fn localhost(port: i64) -> Vec<(&'static str, Value)> {
    vec![
        ("host", Value::from("localhost")),
        ("port", Value::Int(port)),
        ("vhost", Value::from("/")),
    ]
}

fn default_connection() -> Connection {
    connection(
        localhost(5672),
        vec![("name", Value::from(DEFAULT_EXCHANGE_NAME))],
        vec![(DEFAULT_EXCHANGE_NAME, empty())],
    )
}

fn from_dsn(dsn: &str) -> Result<Connection> {
    Connection::from_dsn(dsn, &PhpArray::new(), None)
}

fn from_dsn_with(
    dsn: &str,
    options: Vec<(&str, Value)>,
    factory: &Arc<TestAmqpFactory>,
) -> Connection {
    Connection::from_dsn(dsn, &map(options), factory.factory()).unwrap()
}

fn message(e: &Throwable) -> String {
    e.message().to_string_lossy().into_owned()
}

/// `$connection->publish($body)`.
fn publish(connection: &Connection, body: &str) -> Result<()> {
    connection.publish(&PhpString::from(body), &PhpArray::new(), 0, None)
}

/// `$connection->publish($body, $headers, $delayInMs, $amqpStamp)`.
fn publish_with(
    connection: &Connection,
    body: &str,
    headers: Vec<(&str, Value)>,
    delay_in_ms: i64,
    amqp_stamp: Option<&AmqpStamp>,
) -> Result<()> {
    connection.publish(
        &PhpString::from(body),
        &map(headers),
        delay_in_ms,
        amqp_stamp,
    )
}

/// `['headers' => $headers, 'delivery_mode' => 2, 'timestamp' => time()]`.
fn attributes(headers: Vec<(&str, Value)>) -> Value {
    map_value(vec![
        ("headers", map_value(headers)),
        ("delivery_mode", Value::Int(2)),
        ("timestamp", Value::Int(NOW)),
    ])
}

/// A `willReturnCallback()` that checks each call's arguments with
/// `assertSame()` against the next entry of `series`.
fn series(series: Vec<Vec<Value>>) -> impl FnMut(&[Value]) -> Result<Value> + Send + 'static {
    let mut series: VecDeque<Vec<Value>> = series.into();
    move |args| {
        let expected = series.pop_front().expect("an expected call");
        assert_eq!(expected.as_slice(), args);
        Ok(Value::Null)
    }
}

fn s(value: &str) -> Value {
    Value::from(value)
}

#[test]
fn testItCannotBeConstructedWithAWrongDsn() {
    let e = from_dsn("amqp://:").unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
    assert_eq!("The given AMQP DSN is invalid.", message(&e));
}

#[test]
fn testUserOptionIsAliasedToLogin() {
    let connection = connection(
        vec![("host", s("localhost")), ("user", s("alice"))],
        vec![("name", s(DEFAULT_EXCHANGE_NAME))],
        vec![(DEFAULT_EXCHANGE_NAME, empty())],
    );
    let options = connection.connection_options();
    assert_eq!(Some(&s("alice")), options.get(&Key::from("login")));
    assert!(options.get(&Key::from("user")).is_none());

    let connection = self::connection(
        vec![
            ("host", s("localhost")),
            ("user", s("alice")),
            ("login", s("bob")),
        ],
        vec![("name", s(DEFAULT_EXCHANGE_NAME))],
        vec![(DEFAULT_EXCHANGE_NAME, empty())],
    );
    let options = connection.connection_options();
    assert_eq!(Some(&s("bob")), options.get(&Key::from("login")));
    assert!(options.get(&Key::from("user")).is_none());
}

#[test]
fn testItCanBeConstructedWithDefaults() {
    assert_eq!(default_connection(), from_dsn("amqp://").unwrap());
}

#[test]
fn testItCanBeConstructedWithAnAmqpsDsn() {
    let mut options = localhost(5671);
    options.push(("cacert", s("/etc/ssl/certs")));
    assert_eq!(
        connection(
            options,
            vec![("name", s(DEFAULT_EXCHANGE_NAME))],
            vec![(DEFAULT_EXCHANGE_NAME, empty())],
        ),
        from_dsn("amqps://localhost?cacert=/etc/ssl/certs").unwrap()
    );
}

#[test]
fn testItGetsParametersFromTheDsn() {
    assert_eq!(
        connection(
            vec![
                ("host", s("host")),
                ("port", Value::Int(5672)),
                ("vhost", s("/")),
            ],
            vec![("name", s("custom"))],
            vec![("custom", empty())],
        ),
        from_dsn("amqp://host/%2f/custom").unwrap()
    );
}

#[test]
fn testItKeepsPlusSignsInTheVhost() {
    assert_eq!(
        connection(
            vec![
                ("host", s("host")),
                ("port", Value::Int(5672)),
                ("vhost", s("a+b c")),
            ],
            vec![("name", s(DEFAULT_EXCHANGE_NAME))],
            vec![(DEFAULT_EXCHANGE_NAME, empty())],
        ),
        from_dsn("amqp://host/a+b%20c").unwrap()
    );
}

#[test]
fn testOverrideOptionsViaQueryParameters() {
    assert_eq!(
        connection(
            vec![
                ("host", s("localhost")),
                ("port", Value::Int(1234)),
                ("vhost", s("vhost")),
                ("login", s("guest")),
                ("password", s("password")),
            ],
            vec![("name", s("exchangeName"))],
            vec![("queueName", empty())],
        ),
        from_dsn(
            "amqp://guest:password@localhost:1234/vhost/queue?exchange[name]=exchangeName&queues[queueName]"
        )
        .unwrap()
    );
}

#[test]
fn testOptionsAreTakenIntoAccountAndOverwrittenByDsn() {
    let mut options = localhost(5672);
    options.push(("persistent", s("true")));
    assert_eq!(
        connection(
            options,
            vec![("name", s("exchangeName"))],
            vec![("queueName", empty())],
        ),
        Connection::from_dsn(
            "amqp://localhost/%2f/queue?exchange[name]=exchangeName&queues[queueName]",
            &map(vec![
                ("persistent", s("true")),
                ("exchange", map_value(vec![("name", s("toBeOverwritten"))])),
            ]),
            None,
        )
        .unwrap()
    );
}

#[test]
fn testExceptionIfInvalidOptionIsPassedWithDsn() {
    let e = from_dsn("amqp://host?foo=bar").unwrap_err();
    assert_eq!(
        "Invalid option(s) \"foo\" passed to the AMQP Messenger transport.",
        message(&e)
    );
}

#[test]
fn testExceptionIfInvalidOptionIsPassedAsArgument() {
    let e = Connection::from_dsn("amqp://host", &map(vec![("foo", s("bar"))]), None).unwrap_err();
    assert_eq!(
        "Invalid option(s) \"foo\" passed to the AMQP Messenger transport.",
        message(&e)
    );
}

#[test]
fn testExceptionIfInvalidQueueOptionIsPassed() {
    let e = Connection::from_dsn(
        "amqp://host",
        &map(vec![(
            "queues",
            map_value(vec![("queueName", map_value(vec![("foo", s("bar"))]))]),
        )]),
        None,
    )
    .unwrap_err();
    assert_eq!(
        "Invalid queue option(s) \"foo\" passed to the AMQP Messenger transport.",
        message(&e)
    );
}

#[test]
fn testExceptionIfInvalidQueueBindingOptionIsPassed() {
    let Err(e) = Connection::from_dsn(
        "amqp://host",
        &map(vec![(
            "queues",
            map_value(vec![(
                "queueName",
                map_value(vec![(
                    "bindings",
                    map_value(vec![(
                        "exchange1",
                        map_value(vec![("binding_key", list_of(vec![s("key")]))]),
                    )]),
                )]),
            )]),
        )]),
        None,
    ) else {
        panic!("An exception should have been thrown.");
    };
    assert!(message(&e).contains(
        "Invalid binding option(s) \"binding_key\" passed to the AMQP Messenger transport."
    ));
}

#[test]
fn testExceptionIfInvalidExchangeOptionIsPassed() {
    let e = Connection::from_dsn(
        "amqp://host",
        &map(vec![("exchange", map_value(vec![("foo", s("bar"))]))]),
        None,
    )
    .unwrap_err();
    assert_eq!(
        "Invalid exchange option(s) \"foo\" passed to the AMQP Messenger transport.",
        message(&e)
    );
}

#[test]
fn testSetsParametersOnTheQueueAndExchange() {
    let amqp_queue = MockQueue::new().on(
        "setArguments",
        Expect::once().with(vec![map_value(vec![
            ("x-dead-letter-exchange", s("dead-exchange")),
            ("x-delay", Value::Int(100)),
            ("x-expires", Value::Int(150)),
            ("x-max-length", Value::Int(200)),
            ("x-max-length-bytes", Value::Int(300)),
            ("x-max-priority", Value::Int(4)),
            ("x-message-ttl", Value::Int(100)),
        ])]),
    );
    let amqp_exchange = MockExchange::new().on(
        "setArguments",
        Expect::once().with(vec![map_value(vec![(
            "alternate-exchange",
            s("alternate"),
        )])]),
    );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let dsn = "amqp://localhost/%2f/messages?\
        queues[messages][arguments][x-dead-letter-exchange]=dead-exchange&\
        queues[messages][arguments][x-message-ttl]=100&\
        queues[messages][arguments][x-delay]=100&\
        queues[messages][arguments][x-expires]=150&";
    let connection = from_dsn_with(
        dsn,
        vec![
            (
                "queues",
                map_value(vec![(
                    "messages",
                    map_value(vec![(
                        "arguments",
                        map_value(vec![
                            ("x-max-length", s("200")),
                            ("x-max-length-bytes", s("300")),
                            ("x-max-priority", s("4")),
                        ]),
                    )]),
                )]),
            ),
            (
                "delay",
                map_value(vec![(
                    "arguments",
                    map_value(vec![
                        ("x-queue-type", s("classic")),
                        ("x-message-deduplication", Value::Bool(true)),
                    ]),
                )]),
            ),
            (
                "exchange",
                map_value(vec![(
                    "arguments",
                    map_value(vec![("alternate-exchange", s("alternate"))]),
                )]),
            ),
        ],
        &factory,
    );
    publish(&connection, "body").unwrap();
}

fn queue_arguments(name: &str) -> Vec<(&'static str, Value)> {
    vec![(
        "queues",
        map_value(vec![(
            "messages",
            map_value(vec![(
                "arguments",
                map_value(vec![(name, s("not-a-number"))]),
            )]),
        )]),
    )]
}

#[rstest]
#[case::x_delay_dsn("?queues[messages][arguments][x-delay]=not-a-number", None)]
#[case::x_expires_dsn("?queues[messages][arguments][x-expires]=not-a-number", None)]
#[case::x_max_length_dsn("?queues[messages][arguments][x-max-length]=not-a-number", None)]
#[case::x_max_length_bytes_dsn(
    "?queues[messages][arguments][x-max-length-bytes]=not-a-number",
    None
)]
#[case::x_max_priority_dsn("?queues[messages][arguments][x-max-priority]=not-a-number", None)]
#[case::x_message_ttl_dsn("?queues[messages][arguments][x-message-ttl]=not-a-number", None)]
#[case::x_delay_option("", Some("x-delay"))]
#[case::x_expires_option("", Some("x-expires"))]
#[case::x_max_length_option("", Some("x-max-length"))]
#[case::x_max_length_bytes_option("", Some("x-max-length-bytes"))]
#[case::x_max_priority_option("", Some("x-max-priority"))]
#[case::x_message_ttl_option("", Some("x-message-ttl"))]
fn testFromDsnWithInvalidValueOnQueueArguments(#[case] query: &str, #[case] option: Option<&str>) {
    let dsn = format!("amqp://localhost/%2f/messages{query}");
    let options = option.map_or_default(queue_arguments);

    let e = Connection::from_dsn(&dsn, &map(options), None).unwrap_err();
    assert!(e.is_a(INVALID_ARGUMENT));
    assert!(message(&e).contains("Integer expected for queue argument"));
}

#[test]
fn testFromDsnWithInvalidQueryOptions() {
    let cases = [
        (
            "heartbeat=abc",
            "Option \"heartbeat\" of the AMQP Messenger transport must be an integer.",
        ),
        (
            "prefetch_count=abc",
            "Option \"prefetch_count\" of the AMQP Messenger transport must be an integer.",
        ),
        (
            "sasl_method=EXTERNAL",
            "Option \"sasl_method\" of the AMQP Messenger transport must be an integer.",
        ),
        (
            "read_timeout=abc",
            "Option \"read_timeout\" of the AMQP Messenger transport must be a number.",
        ),
        (
            "confirm_timeout=1s",
            "Option \"confirm_timeout\" of the AMQP Messenger transport must be a number.",
        ),
        (
            "confirm_timeout=-0.5",
            "Option \"confirm_timeout\" of the AMQP Messenger transport must be greater than or equal to zero.",
        ),
        (
            "auto_setup=nope",
            "Option \"auto_setup\" of the AMQP Messenger transport must be a boolean.",
        ),
        (
            "persistent=nope",
            "Option \"persistent\" of the AMQP Messenger transport must be a boolean.",
        ),
        (
            "delay[daily_delay_queues]=nope",
            "Option \"delay.daily_delay_queues\" of the AMQP Messenger transport must be a boolean.",
        ),
        (
            "queues=nope",
            "Option \"queues\" of the AMQP Messenger transport must be an array or a boolean.",
        ),
    ];

    for (query, expected) in cases {
        let Err(e) = from_dsn(&format!("amqp://localhost?{query}")) else {
            panic!("\"{query}\" should have been rejected.");
        };
        assert!(e.is_a(INVALID_ARGUMENT), "{query}");
        assert_eq!(expected, message(&e), "{query}");
    }
}

#[test]
fn testFromDsnWithInvalidOptions() {
    let e = Connection::from_dsn(
        "amqp://localhost",
        &map(vec![("heartbeat", Value::Float(1.5))]),
        None,
    )
    .unwrap_err();
    assert!(e.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "Option \"heartbeat\" of the AMQP Messenger transport must be an integer.",
        message(&e)
    );
}

#[test]
fn testNegativeConfirmTimeoutIsRejectedBeforePublishing() {
    let error = Connection::new(
        &map(vec![("confirm_timeout", Value::Int(-1))]),
        PhpArray::new(),
        PhpArray::new(),
        None,
    )
    .unwrap_err();

    assert!(error.is_a("Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException"));
    assert_eq!(
        PhpString::from(
            "Option \"confirm_timeout\" of the AMQP Messenger transport must be greater than or equal to zero."
        ),
        error.message()
    );
}

#[test]
fn testCredentialsAreNotExposedInTrace() {
    let connection = Connection::from_dsn(
        "amqp://user:s3cr3t@localhost",
        &map(vec![("read_timeout", Value::Int(-1))]),
        None,
    )
    .unwrap();

    let Err(e) = connection.channel() else {
        panic!("An exception should have been thrown.");
    };
    assert!(e.is_a(AmqpExceptionClass::Connection.name()));
    assert!(!message(&e).contains("s3cr3t"));
    assert!(!format!("{e:?}").contains("s3cr3t"));
}

#[test]
fn testItUsesANormalConnectionByDefault() {
    let amqp_connection = MockConnection::new().on("connect", Expect::once());
    // makes sure the channel looks connected, so it's not re-created
    let amqp_channel = MockChannel::new().on("isConnected", Expect::once().returns(true));
    let factory = TestAmqpFactory::new(
        amqp_connection,
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testItDispatchesTheSignalsRaisedWhileFetching() {
    let received = Arc::new(Mutex::new(false));
    let previous_handler = pcntl::pcntl_signal_get_handler(SIGUSR1).unwrap();
    let previous_async = pcntl::pcntl_async_signals(Some(true));
    let flag = Arc::clone(&received);
    pcntl::pcntl_signal(
        SIGUSR1,
        SignalDisposition::handler(move |_| {
            *lock(&flag) = true;
            Ok(())
        }),
    )
    .unwrap();

    let amqp_channel = MockChannel::new().on("isConnected", Expect::any().returns(true));
    let flag = Arc::clone(&received);
    let amqp_queue = MockQueue::new().on(
        "get",
        Expect::once().callback(move |_| {
            pcntl::posix_kill(pcntl::posix_getpid(), SIGUSR1).unwrap();

            // the transport holds the signal back until the extension is done
            assert!(!*lock(&flag));

            Ok(Value::Null)
        }),
    );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        amqp_channel,
        amqp_queue,
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);

    assert!(connection.get("messages").unwrap().is_none());
    assert!(*lock(&received));
    assert!(pcntl::pcntl_async_signals(None));

    pcntl::pcntl_signal(SIGUSR1, previous_handler).unwrap();
    pcntl::pcntl_async_signals(Some(previous_async));
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&name| name.to_owned()).collect()
}

/// A queue named `messages` that gives an envelope to each `consume()`
/// with a callback.
fn consumed_queue() -> Arc<MockQueue> {
    MockQueue::new()
        .on("getName", Expect::any().returns("messages"))
        .with_envelopes(vec![Some(AmqpEnvelope::default())])
}

#[test]
fn testItConsumesWithALongLivedConsumerWhenPrefetchCountIsSet() {
    let amqp_channel = MockChannel::new()
        .on("isConnected", Expect::any().returns(true))
        .on("setPrefetchCount", Expect::once().with(vec![Value::Int(7)]));
    let amqp_queue = consumed_queue().on(
        "consume",
        Expect::exactly(2).callback(series(vec![
            vec![Value::Int(AMQP_NOPARAM)],
            vec![Value::Int(AMQP_JUST_CONSUME)],
        ])),
    );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        amqp_channel,
        amqp_queue,
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://localhost?prefetch_count=7", vec![], &factory);

    assert_eq!(7, connection.get_prefetch_count());
    assert_eq!(
        vec![("messages".to_owned(), AmqpEnvelope::default())],
        connection.consume(&names(&["messages"]), 1).unwrap()
    );
}

#[rstest]
#[case::unbounded_by_default("amqp://localhost", None)]
#[case::bounded_when_consuming("amqp://localhost?prefetch_count=7", Some(1.0))]
#[case::kept_when_set("amqp://localhost?prefetch_count=7&read_timeout=2.5", Some(2.5))]
#[case::bounded_when_set_to_zero("amqp://localhost?prefetch_count=7&read_timeout=0", Some(1.0))]
fn testConsumingBoundsTheReadTimeout(
    #[case] dsn: &str,
    #[case] expected_read_timeout: Option<f64>,
) {
    let read_timeout = Arc::new(Mutex::new(None));
    let seen = Arc::clone(&read_timeout);
    let factory = credentials_factory(move |credentials| {
        *lock(&seen) = credentials.get(&Key::from("read_timeout")).cloned();
    });

    from_dsn_with(dsn, vec![], &factory).channel().unwrap();

    assert_eq!(
        expected_read_timeout.map(Value::Float),
        *lock(&read_timeout)
    );
}

#[test]
fn testConsumingRequiresAPrefetchCount() {
    let e = from_dsn("amqp://localhost")
        .unwrap()
        .consume(&names(&["messages"]), 1)
        .unwrap_err();
    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\LogicException"));
    assert_eq!(
        "Consuming requires the \"prefetch_count\" option to be set on the transport.",
        message(&e)
    );
}

#[test]
fn testItAllowsToUseAPersistentConnection() {
    let amqp_connection = MockConnection::new().on("pconnect", Expect::once());
    // makes sure the channel looks connected, so it's not re-created
    let amqp_channel = MockChannel::new().on("isConnected", Expect::once().returns(true));
    let factory = TestAmqpFactory::new(
        amqp_connection,
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://localhost?persistent=true", vec![], &factory);
    publish(&connection, "body").unwrap();
}

/// A connection stub that records which of `connect`, `pconnect`,
/// `disconnect` and `pdisconnect` are called.
fn recording_connection(calls: &Arc<Mutex<Vec<&'static str>>>) -> Arc<MockConnection> {
    let amqp_connection = MockConnection::new();
    for method in ["connect", "pconnect", "disconnect", "pdisconnect"] {
        let calls = Arc::clone(calls);
        amqp_connection.on(
            method,
            Expect::any().callback(move |_| {
                lock(&calls).push(method);
                Ok(Value::Null)
            }),
        );
    }
    amqp_connection
}

#[test]
fn testItReadsThePersistentOptionAsABoolean() {
    let _clock = clock();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let amqp_connection = recording_connection(&calls);
    let amqp_channel = MockChannel::new().with_connection(amqp_connection.clone());
    let factory = TestAmqpFactory::new(
        amqp_connection,
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    );

    let get_calls = |connection: Connection| {
        lock(&calls).clear();
        connection.channel().unwrap();
        connection.set_last_activity_time(php2rs_compatibility_tools::value::clock::time() - 3);
        connection.channel().unwrap();
        lock(&calls).clone()
    };

    let cases = [
        ("persistent=true", true),
        ("persistent=yes", true),
        ("persistent=on", true),
        ("persistent=1", true),
        ("persistent=false", false),
        ("persistent=no", false),
        ("persistent=off", false),
        ("persistent=0", false),
        ("persistent=", false),
    ];

    for (query, persistent) in cases {
        let expected = if persistent {
            vec!["pconnect", "pdisconnect"]
        } else {
            vec!["connect", "disconnect"]
        };
        assert_eq!(
            expected,
            get_calls(from_dsn_with(
                &format!("amqp://localhost?heartbeat=1&{query}"),
                vec![],
                &factory
            )),
            "{query}"
        );
    }

    assert_eq!(
        vec!["pconnect", "pdisconnect"],
        get_calls(from_dsn_with(
            "amqp://localhost?heartbeat=1",
            vec![("persistent", Value::Bool(true))],
            &factory
        ))
    );
    assert_eq!(
        vec!["connect", "disconnect"],
        get_calls(from_dsn_with(
            "amqp://localhost?heartbeat=1",
            vec![("persistent", Value::Bool(false))],
            &factory
        ))
    );
    assert_eq!(
        vec!["connect", "disconnect"],
        get_calls(from_dsn_with(
            "amqp://localhost?heartbeat=1",
            vec![("persistent", Value::Null)],
            &factory
        ))
    );
    assert_eq!(
        vec!["connect", "disconnect"],
        get_calls(
            Connection::new(
                &map(vec![
                    ("heartbeat", Value::Int(1)),
                    ("persistent", s("false")),
                ]),
                PhpArray::new(),
                PhpArray::new(),
                factory.factory(),
            )
            .unwrap()
        )
    );
}

#[test]
fn testItSetupsTheConnectionWithDefaults() {
    let _clock = clock();
    let amqp_queue = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::once().with(vec![s(DEFAULT_EXCHANGE_NAME), Value::Null]),
    );
    let amqp_exchange = MockExchange::new()
        .on("declareExchange", Expect::once())
        .on(
            "publish",
            Expect::once().with(vec![
                s("body"),
                Value::Null,
                Value::Int(AMQP_NOPARAM),
                attributes(vec![]),
            ]),
        );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish(&connection, "body").unwrap();
}

/// The two queues and the exchange of `testItSetupsTheConnection()`.
fn setup_connection(dsn: &str) {
    let _clock = clock();
    let amqp_exchange = MockExchange::new()
        .on("declareExchange", Expect::once())
        .on(
            "publish",
            Expect::once().with(vec![
                s("body"),
                s("routing_key"),
                Value::Int(AMQP_NOPARAM),
                attributes(vec![]),
            ]),
        );
    let amqp_queue0 = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::exactly(2).callback(series(vec![
            vec![s(DEFAULT_EXCHANGE_NAME), s("binding_key0"), empty()],
            vec![s(DEFAULT_EXCHANGE_NAME), s("binding_key1"), empty()],
        ])),
    );
    let amqp_queue1 = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::exactly(2).callback(series(vec![
            vec![s(DEFAULT_EXCHANGE_NAME), s("binding_key2"), empty()],
            vec![s(DEFAULT_EXCHANGE_NAME), s("binding_key3"), empty()],
        ])),
    );

    let factory = TestAmqpFactory::lists(
        vec![MockConnection::new()],
        vec![MockChannel::new()],
        vec![amqp_queue0, amqp_queue1],
        vec![amqp_exchange],
    );

    let connection = from_dsn_with(dsn, vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testItSetupsTheConnection() {
    setup_connection(
        "amqp://localhost?\
        exchange[default_publish_routing_key]=routing_key&\
        queues[queue0][binding_keys][0]=binding_key0&\
        queues[queue0][binding_keys][1]=binding_key1&\
        queues[queue1][binding_keys][0]=binding_key2&\
        queues[queue1][binding_keys][1]=binding_key3",
    );
}

#[test]
fn testItSetupsTheTTLConnection() {
    setup_connection(
        "amqps://localhost?\
        cacert=/etc/ssl/certs&\
        exchange[default_publish_routing_key]=routing_key&\
        queues[queue0][binding_keys][0]=binding_key0&\
        queues[queue0][binding_keys][1]=binding_key1&\
        queues[queue1][binding_keys][0]=binding_key2&\
        queues[queue1][binding_keys][1]=binding_key3",
    );
}

#[test]
fn testQueueBindingArguments() {
    let _clock = clock();
    let amqp_exchange = MockExchange::new()
        .on("declareExchange", Expect::once())
        .on(
            "publish",
            Expect::once().with(vec![
                s("body"),
                Value::Null,
                Value::Int(AMQP_NOPARAM),
                attributes(vec![]),
            ]),
        );
    let amqp_queue = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::exactly(1).with(vec![
            s(DEFAULT_EXCHANGE_NAME),
            Value::Null,
            map_value(vec![("x-match", s("all"))]),
        ]),
    );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let dsn = "amqp://localhost?exchange[type]=headers\
        &queues[queue0][binding_arguments][x-match]=all";
    let connection = from_dsn_with(dsn, vec![], &factory);
    publish(&connection, "body").unwrap();
}

fn queue_factory(amqp_queue: Arc<MockQueue>) -> Arc<TestAmqpFactory> {
    TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        MockExchange::new(),
    )
}

#[test]
fn testQueueAdditionalBindings() {
    let amqp_queue = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::exactly(5).callback(series(vec![
            vec![s("exchange0"), Value::Null, empty()],
            vec![s("exchange1"), Value::Null, empty()],
            vec![s("exchange2"), s("binding_key0"), empty()],
            vec![s("exchange2"), s("binding_key1"), empty()],
            vec![
                s("exchange3"),
                Value::Null,
                map_value(vec![("x-match", s("all"))]),
            ],
        ])),
    );

    let dsn = "amqp://localhost?exchange[name]=exchange0\
        &queues[queueName][bindings][exchange1]\
        &queues[queueName][bindings][exchange2][binding_keys][0]=binding_key0\
        &queues[queueName][bindings][exchange2][binding_keys][1]=binding_key1\
        &queues[queueName][bindings][exchange3][binding_arguments][x-match]=all";

    let connection = from_dsn_with(dsn, vec![], &queue_factory(amqp_queue));
    connection.setup().unwrap();
}

#[test]
fn testQueueAdditionalBindingsWithTheDefaultExchange() {
    let amqp_queue = MockQueue::new().on("declareQueue", Expect::once()).on(
        "bind",
        Expect::once().with(vec![s("exchange1"), Value::Null, empty()]),
    );

    let connection = from_dsn_with(
        "amqp://localhost?exchange[name]=&queues[queueName][bindings][exchange1]",
        vec![],
        &queue_factory(amqp_queue),
    );
    connection.setup().unwrap();
}

#[test]
fn testExchangeBindingArguments() {
    let _clock = clock();
    let all = || map_value(vec![("x-match", s("all"))]);
    let any = || map_value(vec![("x-match", s("any"))]);
    let amqp_exchange = MockExchange::new()
        .on("declareExchange", Expect::once())
        .on(
            "bind",
            Expect::exactly(4).callback(series(vec![
                vec![s("exchange0"), s("binding_key0"), all()],
                vec![s("exchange0"), s("binding_key1"), all()],
                vec![s("exchange1"), s("binding_key2"), any()],
                vec![s("exchange1"), s("binding_key3"), any()],
            ])),
        )
        .on(
            "publish",
            Expect::once().with(vec![
                s("body"),
                Value::Null,
                Value::Int(AMQP_NOPARAM),
                attributes(vec![]),
            ]),
        );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        MockQueue::new(),
        amqp_exchange,
    );

    let dsn = "amqp://localhost?exchange[type]=headers\
        &exchange[bindings][exchange0][binding_arguments][x-match]=all\
        &exchange[bindings][exchange0][binding_keys][0]=binding_key0\
        &exchange[bindings][exchange0][binding_keys][1]=binding_key1\
        &exchange[bindings][exchange1][binding_arguments][x-match]=any\
        &exchange[bindings][exchange1][binding_keys][0]=binding_key2\
        &exchange[bindings][exchange1][binding_keys][1]=binding_key3";
    let connection = from_dsn_with(dsn, vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testNoBindingKeysInExchangeBindings() {
    let factory = stub_factory();

    let dsn = "amqp://localhost?exchange[type]=headers\
        &exchange[bindings][exchange0][binding_arguments][x-match]=all";
    let e = Connection::from_dsn(dsn, &PhpArray::new(), factory.factory())
        .and_then(|connection| publish(&connection, "body"))
        .unwrap_err();
    assert!(e.is_a("InvalidArgumentException"));
    assert_eq!(
        "The \"binding_keys\" option must be set to a non-empty array for exchange \"exchange0\".",
        message(&e)
    );
}

#[test]
fn testItCanDisableTheSetup() {
    let amqp_queue = MockQueue::new()
        .on("declareQueue", Expect::never())
        .on("bind", Expect::never());
    let amqp_exchange = MockExchange::new().on("declareExchange", Expect::never());
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let connection = from_dsn_with(
        "amqp://localhost",
        vec![("auto_setup", s("false"))],
        &factory,
    );
    publish(&connection, "body").unwrap();

    let connection = from_dsn_with(
        "amqp://localhost",
        vec![("auto_setup", Value::Bool(false))],
        &factory,
    );
    publish(&connection, "body").unwrap();

    let connection = from_dsn_with("amqp://localhost?auto_setup=false", vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testItSetupQueuesOnce() {
    let amqp_queue = MockQueue::new()
        .on("declareQueue", Expect::once())
        .on("bind", Expect::once());
    let amqp_exchange = MockExchange::new().on("declareExchange", Expect::once());
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let connection = from_dsn_with(
        "amqp://localhost",
        vec![("auto_setup", Value::Bool(true))],
        &factory,
    );
    publish(&connection, "body").unwrap();
    publish(&connection, "body").unwrap();
}

#[test]
fn testItKeepsConnectionAlive() {
    let amqp_channel = MockChannel::new().on(
        "qos",
        Expect::once().with(vec![Value::Int(0), Value::Int(0)]),
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &channel_factory(amqp_channel));
    connection.keepalive().unwrap();
}

#[test]
fn testAutoSetupWithDelayDeclaresExchangeQueuesAndDelay() {
    let amqp_queue = MockQueue::new()
        .on(
            "setName",
            Expect::once().with(vec![s(DEFAULT_EXCHANGE_NAME)]),
        )
        .on("declareQueue", Expect::once());
    let amqp_exchange = MockExchange::new()
        .on(
            "setName",
            Expect::once().with(vec![s(DEFAULT_EXCHANGE_NAME)]),
        )
        .on("declareExchange", Expect::once());
    let delay_exchange = MockExchange::new()
        .on("setName", Expect::once().with(vec![s("delays")]))
        .on("declareExchange", Expect::once())
        .on("publish", Expect::once());
    let factory = TestAmqpFactory::lists(
        vec![MockConnection::new()],
        vec![MockChannel::new()],
        vec![amqp_queue, MockQueue::new()],
        vec![amqp_exchange, delay_exchange],
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish_with(
        &connection,
        "{}",
        vec![("x-some-headers", s("foo"))],
        5000,
        None,
    )
    .unwrap();
}

/// `createDelayOrRetryConnection($delayExchange, $deadLetterExchangeName,
/// $delayQueueName, $dailyDelayQueues)`.
fn create_delay_or_retry_connection(
    delay_exchange: Arc<MockExchange>,
    dead_letter_exchange_name: &str,
    delay_queue_name: &str,
    daily_delay_queues: Option<Value>,
) -> (Connection, Arc<MockQueue>) {
    let options = daily_delay_queues
        .map(|value| ("daily_delay_queues", value))
        .into_iter()
        .collect();
    create_delay_connection(
        delay_exchange,
        dead_letter_exchange_name,
        delay_queue_name,
        5000,
        options,
    )
}

/// `createDelayOrRetryConnection()` with an expected delay and the
/// options of `delay`.
fn create_delay_connection(
    delay_exchange: Arc<MockExchange>,
    dead_letter_exchange_name: &str,
    delay_queue_name: &str,
    expected_delay: i64,
    delay_options: Vec<(&str, Value)>,
) -> (Connection, Arc<MockQueue>) {
    let base_expire = match delay_options.first() {
        Some((_, Value::Bool(true))) => 86400 * 1000,
        _ => 0,
    };
    let delay_queue = MockQueue::new()
        .on("setName", Expect::once().with(vec![s(delay_queue_name)]))
        .on(
            "setArguments",
            Expect::once().with(vec![map_value(vec![
                ("x-message-ttl", Value::Int(expected_delay)),
                (
                    "x-expires",
                    Value::Int(expected_delay + 10000 + base_expire),
                ),
                ("x-dead-letter-exchange", s(dead_letter_exchange_name)),
                ("x-dead-letter-routing-key", s("")),
            ])]),
        )
        .on("declareQueue", Expect::once())
        .on(
            "bind",
            Expect::once().with(vec![s("delays"), s(delay_queue_name)]),
        );
    let factory = TestAmqpFactory::lists(
        vec![MockConnection::new()],
        vec![MockChannel::new()],
        vec![
            MockQueue::new(),
            Arc::clone(&delay_queue) as Arc<dyn AmqpQueue>,
        ],
        vec![MockExchange::new(), delay_exchange as Arc<dyn AmqpExchange>],
    );
    let options = if delay_options.is_empty() {
        vec![]
    } else {
        vec![("delay", map_value(delay_options))]
    };

    (
        from_dsn_with("amqp://localhost", options, &factory),
        delay_queue,
    )
}

fn delay_exchange_publishing(args: Vec<Value>) -> Arc<MockExchange> {
    MockExchange::new().on("publish", Expect::once().with(args))
}

#[test]
fn testItDelaysTheMessage() {
    let _clock = clock();
    let delay_exchange = delay_exchange_publishing(vec![
        s("{}"),
        s("delay_messages__5000_delay"),
        Value::Int(AMQP_NOPARAM),
        attributes(vec![("x-some-headers", s("foo"))]),
    ]);
    let (connection, _queue) = create_delay_or_retry_connection(
        delay_exchange,
        DEFAULT_EXCHANGE_NAME,
        "delay_messages__5000_delay",
        None,
    );

    publish_with(
        &connection,
        "{}",
        vec![("x-some-headers", s("foo"))],
        5000,
        None,
    )
    .unwrap();
}

/// Publishes `{}` with `delay`, which the delay queue must round to
/// `expected_delay`.
fn assert_delay(delay: i64, expected_delay: i64, granularity: Option<Value>) {
    let name = format!("delay_messages__{expected_delay}_delay");
    let delay_exchange =
        delay_exchange_publishing(vec![s("{}"), s(&name), Value::Int(AMQP_NOPARAM)]);
    let (connection, _queue) = create_delay_connection(
        delay_exchange,
        DEFAULT_EXCHANGE_NAME,
        &name,
        expected_delay,
        granularity
            .map(|granularity| ("granularity", granularity))
            .into_iter()
            .collect(),
    );

    publish_with(&connection, "{}", vec![], delay, None).unwrap();
}

#[test]
fn testItRoundsTheDelayUpToTheConfiguredGranularity() {
    assert_delay(5200, 6000, Some(Value::Int(1000)));
}

#[test]
fn testTheDelayGranularityIsNormalizedToAnInteger() {
    assert_delay(5200, 6000, Some(s("1000")));
}

#[test]
fn testADelayOnTheGranularityGridIsLeftUnchanged() {
    assert_delay(5000, 5000, Some(Value::Int(1000)));
}

#[test]
fn testItRoundsTheDelayUpToTwoSignificantDigitsByDefault() {
    assert_delay(5234, 5300, None);
}

#[test]
fn testTheDefaultDelayGranularityScalesWithTheDelay() {
    assert_delay(52345, 53000, None);
}

#[test]
fn testTheDelayRoundingIsDisabledByAGranularityOfOne() {
    assert_delay(5234, 5234, Some(Value::Int(1)));
}

#[test]
fn testItThrowsWhenTheDelayGranularityIsNotPositive() {
    let Err(e) = from_dsn("amqp://localhost?delay[granularity]=0") else {
        panic!("An exception should have been thrown.");
    };
    assert!(e.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "The \"delay.granularity\" option of the AMQP Messenger transport must be a positive integer, \"0\" given.",
        message(&e)
    );
}

#[test]
fn testItPublishesImmediatelyWithNegativeDelay() {
    let _clock = clock();
    let amqp_queue = MockQueue::new()
        .on("setName", Expect::once().with(vec![s("messages")]))
        .on("setArguments", Expect::never())
        .on("declareQueue", Expect::once())
        .on("bind", Expect::once().with(vec![s("messages")]));
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![
            s("{}"),
            Value::Null,
            Value::Int(AMQP_NOPARAM),
            attributes(vec![("x-some-headers", s("foo"))]),
        ]),
    );
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        amqp_queue,
        amqp_exchange,
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);

    publish_with(
        &connection,
        "{}",
        vec![("x-some-headers", s("foo"))],
        -5000,
        None,
    )
    .unwrap();
}

fn today() -> String {
    php2rs_compatibility_tools::value::datetime::DateTimeImmutable::from_timestamp(
        php2rs_compatibility_tools::value::clock::time(),
        0,
        php2rs_compatibility_tools::value::datetime::date_default_timezone_get(),
    )
    .format("Y-m-d")
}

#[test]
fn testDailyDelayQueueKeepsItsRoutingKeyAcrossMidnight() {
    // strtotime('2026-01-01 23:59:59')
    let _clock = php2rs_compatibility_tools::value::clock::mock(1_767_311_999);
    let key = "delay_messages__5000_delay_2026-01-01";
    let queue = MockQueue::new().on(
        "bind",
        Expect::once()
            .with(vec![s("delays"), s(key)])
            .callback(|_| {
                php2rs_compatibility_tools::value::clock::sleep(2);
                Ok(Value::Null)
            }),
    );
    let exchange = delay_exchange_publishing(vec![s("{}"), s(key)]);
    let factory = TestAmqpFactory::new(MockConnection::new(), MockChannel::new(), queue, exchange);

    let connection = from_dsn_with(
        "amqp://localhost?auto_setup=0&delay[daily_delay_queues]=1",
        vec![],
        &factory,
    );
    publish_with(&connection, "{}", vec![], 5000, None).unwrap();
}

#[test]
fn testItDelaysTheMessageWithDailyDelayQueues() {
    let _clock = clock();
    let date = today();
    let name = format!("delay_messages__5000_delay_{date}");
    let delay_exchange = delay_exchange_publishing(vec![
        s("{}"),
        s(&name),
        Value::Int(AMQP_NOPARAM),
        attributes(vec![("x-some-headers", s("foo"))]),
    ]);
    let (connection, _queue) = create_delay_or_retry_connection(
        delay_exchange,
        DEFAULT_EXCHANGE_NAME,
        &name,
        Some(Value::Bool(true)),
    );

    publish_with(
        &connection,
        "{}",
        vec![("x-some-headers", s("foo"))],
        5000,
        None,
    )
    .unwrap();
}

#[test]
fn testItRetriesTheMessage() {
    let delay_exchange = delay_exchange_publishing(vec![
        s("{}"),
        s("delay_messages__5000_retry"),
        Value::Int(AMQP_NOPARAM),
    ]);
    let (connection, _queue) =
        create_delay_or_retry_connection(delay_exchange, "", "delay_messages__5000_retry", None);

    let amqp_stamp = AmqpStamp::create_from_amqp_envelope(&AmqpEnvelope::default(), None, Some(""));
    publish_with(&connection, "{}", vec![], 5000, Some(&amqp_stamp)).unwrap();
}

#[test]
fn testItDoesNotPublishTheExpirationIntoTheDelayQueue() {
    let _clock = clock();
    let delay_exchange = delay_exchange_publishing(vec![
        s("{}"),
        s("delay_messages__5000_delay"),
        Value::Int(AMQP_NOPARAM),
        map_value(vec![
            ("app_id", s("app")),
            ("headers", empty()),
            ("delivery_mode", Value::Int(2)),
            ("timestamp", Value::Int(NOW)),
        ]),
    ]);
    let (connection, _queue) = create_delay_or_retry_connection(
        delay_exchange,
        DEFAULT_EXCHANGE_NAME,
        "delay_messages__5000_delay",
        None,
    );

    let stamp = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("app_id", s("app")), ("expiration", s("100"))]),
    );
    publish_with(&connection, "{}", vec![], 5000, Some(&stamp)).unwrap();
}

#[test]
fn testItDoesNotPublishTheExpirationOfARetriedMessageIntoTheDelayQueue() {
    let delay_exchange = MockExchange::new().on(
        "publish",
        Expect::once()
            .with(vec![
                s("{}"),
                s("delay_messages__5000_retry"),
                Value::Int(AMQP_NOPARAM),
            ])
            .callback(|args| {
                let Some(Value::Array(attributes)) = args.get(3) else {
                    panic!("no attributes");
                };
                assert!(attributes.get(&Key::from("expiration")).is_none());
                Ok(Value::Null)
            }),
    );
    let (connection, _queue) =
        create_delay_or_retry_connection(delay_exchange, "", "delay_messages__5000_retry", None);

    let amqp_envelope = AmqpEnvelope {
        expiration: Some("100".to_owned()),
        ..AmqpEnvelope::default()
    };
    let stamp = AmqpStamp::create_from_amqp_envelope(&amqp_envelope, None, Some(""));
    publish_with(&connection, "{}", vec![], 5000, Some(&stamp)).unwrap();
}

#[test]
fn testItRetriesTheMessageWithDailyDelayQueues() {
    let _clock = clock();
    let date = today();
    let name = format!("delay_messages__5000_retry_{date}");
    let delay_exchange =
        delay_exchange_publishing(vec![s("{}"), s(&name), Value::Int(AMQP_NOPARAM)]);
    let (connection, _queue) =
        create_delay_or_retry_connection(delay_exchange, "", &name, Some(Value::Bool(true)));

    let amqp_stamp = AmqpStamp::create_from_amqp_envelope(&AmqpEnvelope::default(), None, Some(""));
    publish_with(&connection, "{}", vec![], 5000, Some(&amqp_stamp)).unwrap();
}

#[test]
fn testItRetriesTheMessageWithoutDelayThroughTheDefaultExchange() {
    let amqp_exchange = MockExchange::new().on("publish", Expect::never());
    let default_exchange = MockExchange::new()
        .on("setName", Expect::once().with(vec![s("")]))
        .on(
            "publish",
            Expect::once().with(vec![s("{}"), s("original_queue")]),
        );
    let factory = TestAmqpFactory::lists(
        vec![MockConnection::new()],
        vec![MockChannel::new()],
        vec![MockQueue::new()],
        vec![amqp_exchange, default_exchange],
    );

    let connection = from_dsn_with(
        "amqp://localhost?exchange[default_publish_routing_key]=routing_key",
        vec![],
        &factory,
    );

    let amqp_stamp = AmqpStamp::create_from_amqp_envelope(
        &AmqpEnvelope::default(),
        None,
        Some("original_queue"),
    );
    publish_with(&connection, "{}", vec![], 0, Some(&amqp_stamp)).unwrap();
}

#[test]
fn testDailyDelayQueuesOptionIsNormalizedToBoolean() {
    let _clock = clock();
    let delay_exchange = delay_exchange_publishing(vec![
        s("{}"),
        s("delay_messages__5000_delay"),
        Value::Int(AMQP_NOPARAM),
        attributes(vec![("x-some-headers", s("foo"))]),
    ]);
    let (connection, _queue) = create_delay_or_retry_connection(
        delay_exchange,
        DEFAULT_EXCHANGE_NAME,
        "delay_messages__5000_delay",
        Some(s("false")),
    );

    publish_with(
        &connection,
        "{}",
        vec![("x-some-headers", s("foo"))],
        5000,
        None,
    )
    .unwrap();
}

/// The delay queue and exchange of a 120000 ms delay with a routing key.
fn delay_with_routing_key(
    routing_key: &str,
    name: &str,
) -> (Connection, Arc<MockQueue>, Arc<MockExchange>) {
    let delay_queue = MockQueue::new();
    let delay_exchange = MockExchange::new();
    let factory = TestAmqpFactory::lists(
        vec![MockConnection::new()],
        vec![MockChannel::new()],
        vec![
            MockQueue::new(),
            Arc::clone(&delay_queue) as Arc<dyn AmqpQueue>,
        ],
        vec![
            MockExchange::new(),
            Arc::clone(&delay_exchange) as Arc<dyn AmqpExchange>,
        ],
    );

    let connection = from_dsn_with(
        "amqp://localhost",
        vec![(
            "retry",
            map_value(vec![("dead_routing_key", s("my_dead_routing_key"))]),
        )],
        &factory,
    );

    delay_queue
        .on("setName", Expect::once().with(vec![s(name)]))
        .on(
            "setArguments",
            Expect::once().with(vec![map_value(vec![
                ("x-message-ttl", Value::Int(120_000)),
                ("x-expires", Value::Int(120_000 + 10000)),
                ("x-dead-letter-exchange", s(DEFAULT_EXCHANGE_NAME)),
                ("x-dead-letter-routing-key", s(routing_key)),
            ])]),
        )
        .on("declareQueue", Expect::once())
        .on("bind", Expect::once().with(vec![s("delays"), s(name)]));
    delay_exchange.on(
        "publish",
        Expect::once().with(vec![
            s("{}"),
            s(name),
            Value::Int(AMQP_NOPARAM),
            attributes(vec![]),
        ]),
    );

    (connection, delay_queue, delay_exchange)
}

#[test]
fn testItDelaysTheMessageWithADifferentRoutingKeyAndTTLs() {
    let _clock = clock();
    let (connection, _queue, _exchange) =
        delay_with_routing_key("", "delay_messages__120000_delay");
    publish_with(&connection, "{}", vec![], 120_000, None).unwrap();
}

#[test]
fn testNoCredentialLeakageWhenConnectionFails() {
    let amqp_connection = MockConnection::new().on(
        "connect",
        Expect::any().throws(amqp_exception(AmqpExceptionClass::Connection, "Oups.")),
    );
    let factory = TestAmqpFactory::new(
        amqp_connection,
        MockChannel::new(),
        MockQueue::new(),
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://user:secretpassword@localhost", vec![], &factory);
    let Err(e) = connection.channel() else {
        panic!("an AMQPException");
    };
    assert!(e.is_a(AmqpExceptionClass::Exception.name()));
    assert_eq!(
        "Could not connect to the AMQP server. Please verify the provided DSN.",
        message(&e)
    );
}

#[test]
fn testNoCaCertOnSslConnectionFromDsn() {
    let factory = stub_factory();

    let e = Connection::from_dsn("amqps://", &PhpArray::new(), factory.factory()).unwrap_err();
    assert!(e.is_a(INVALID_ARGUMENT));
    assert_eq!(
        "No CA certificate has been provided. Set \"amqp.cacert\" in your php.ini or pass the \"cacert\" parameter in the DSN to use SSL. Alternatively, you can use amqp:// to use without SSL.",
        message(&e)
    );
}

#[test]
fn testNoCaCertOnSslConnectionWhenCaCertIsFalse() {
    let e = Connection::from_dsn("amqps://", &map(vec![("cacert", Value::Bool(false))]), None)
        .unwrap_err();
    assert!(e.is_a(INVALID_ARGUMENT));
    assert!(message(&e).contains("No CA certificate has been provided."));
}

/// A factory whose exchange is `amqp_exchange`.
fn exchange_factory(amqp_exchange: Arc<MockExchange>) -> Arc<TestAmqpFactory> {
    TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        MockQueue::new(),
        amqp_exchange,
    )
}

#[test]
fn testAmqpStampHeadersAreUsed() {
    let _clock = clock();
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![
            s("body"),
            Value::Null,
            Value::Int(AMQP_NOPARAM),
            attributes(vec![("Foo", s("X")), ("Bar", s("Y"))]),
        ]),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    let stamp = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("headers", map_value(vec![("Bar", s("Y"))]))]),
    );
    publish_with(&connection, "body", vec![("Foo", s("X"))], 0, Some(&stamp)).unwrap();
}

#[test]
fn testAmqpStampDeliveryModeIsUsed() {
    let _clock = clock();
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![
            s("body"),
            Value::Null,
            Value::Int(AMQP_NOPARAM),
            map_value(vec![
                ("headers", empty()),
                ("delivery_mode", Value::Int(1)),
                ("timestamp", Value::Int(NOW)),
            ]),
        ]),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    let stamp = AmqpStamp::new(
        None,
        AMQP_NOPARAM,
        map(vec![("delivery_mode", Value::Int(1))]),
    );
    publish_with(&connection, "body", vec![], 0, Some(&stamp)).unwrap();
}

#[test]
fn testItCanPublishWithTheDefaultRoutingKey() {
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![s("body"), s("routing_key")]),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with(
        "amqp://localhost?exchange[default_publish_routing_key]=routing_key",
        vec![],
        &factory,
    );
    publish(&connection, "body").unwrap();
}

#[test]
fn testItCanPublishWithASuppliedRoutingKey() {
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![s("body"), s("routing_key")]),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with(
        "amqp://localhost?exchange[default_publish_routing_key]=default_routing_key",
        vec![],
        &factory,
    );
    let stamp = AmqpStamp::new(
        Some("routing_key".to_owned()),
        AMQP_NOPARAM,
        PhpArray::new(),
    );
    publish_with(&connection, "body", vec![], 0, Some(&stamp)).unwrap();
}

#[test]
fn testItDelaysTheMessageWithTheInitialSuppliedRoutingKeyAsArgument() {
    let _clock = clock();
    let (connection, _queue, _exchange) =
        delay_with_routing_key("routing_key", "delay_messages_routing_key_120000_delay");
    let stamp = AmqpStamp::new(
        Some("routing_key".to_owned()),
        AMQP_NOPARAM,
        PhpArray::new(),
    );
    publish_with(&connection, "{}", vec![], 120_000, Some(&stamp)).unwrap();
}

#[test]
fn testItCanPublishWithCustomFlagsAndAttributes() {
    let _clock = clock();
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::once().with(vec![
            s("body"),
            s("routing_key"),
            Value::Int(AMQP_IMMEDIATE),
            map_value(vec![
                ("delivery_mode", Value::Int(2)),
                ("headers", map_value(vec![("type", s(DUMMY_MESSAGE))])),
                ("timestamp", Value::Int(NOW)),
            ]),
        ]),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    let stamp = AmqpStamp::new(
        Some("routing_key".to_owned()),
        AMQP_IMMEDIATE,
        map(vec![("delivery_mode", Value::Int(2))]),
    );
    publish_with(
        &connection,
        "body",
        vec![("type", s(DUMMY_MESSAGE))],
        0,
        Some(&stamp),
    )
    .unwrap();
}

/// A factory whose channel is `amqp_channel`.
fn channel_factory(amqp_channel: Arc<MockChannel>) -> Arc<TestAmqpFactory> {
    TestAmqpFactory::new(
        MockConnection::new(),
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    )
}

#[test]
fn testItPublishMessagesWithoutWaitingForConfirmation() {
    let amqp_channel = MockChannel::new().on(
        "waitForConfirm",
        Expect::never().with(vec![Value::Float(0.5)]),
    );
    let factory = channel_factory(amqp_channel);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testItPublishMessagesWithoutWaitingForConfirmationWhenConfirmTimeoutIsEmpty() {
    let amqp_channel = MockChannel::new()
        .on("confirmSelect", Expect::never())
        .on("waitForConfirm", Expect::never());
    let factory = channel_factory(amqp_channel);

    let connection = from_dsn_with("amqp://localhost?confirm_timeout=", vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testSetChannelToConfirmMessage() {
    let amqp_channel = MockChannel::new()
        .on("confirmSelect", Expect::once())
        .on("setConfirmCallback", Expect::once());
    let factory = channel_factory(amqp_channel);

    let connection = from_dsn_with("amqp://localhost?confirm_timeout=0.5", vec![], &factory);
    connection.setup().unwrap();
}

#[test]
fn testItCanPublishAndWaitForConfirmation() {
    let amqp_channel = MockChannel::new().on(
        "waitForConfirm",
        Expect::once().with(vec![Value::Float(0.5)]),
    );
    let factory = channel_factory(amqp_channel);

    let connection = from_dsn_with("amqp://localhost?confirm_timeout=0.5", vec![], &factory);
    publish(&connection, "body").unwrap();
}

/// `createConfirmingConnection($confirms, $connected)`: each
/// `waitForConfirm()` call gives the confirms of one entry to the
/// callbacks, and times out unless a callback stops the wait.
fn create_confirming_connection(
    confirms: Vec<Vec<(&'static str, i64)>>,
    connected: &[bool],
) -> (Connection, Arc<MockChannel>) {
    let amqp_channel = MockChannel::new();
    amqp_channel.on(
        "isConnected",
        Expect::any().consecutive(connected.iter().map(|c| Value::Bool(*c)).collect()),
    );
    let channel = weak(&amqp_channel);
    let count = confirms.len();
    let mut confirms: VecDeque<_> = confirms.into();
    amqp_channel.on(
        "waitForConfirm",
        Expect::exactly(count)
            .with(vec![Value::Float(0.5)])
            .callback(move |_| {
                let channel = channel.upgrade().expect("the channel");
                for (method, seq_no) in confirms.pop_front().unwrap_or_default() {
                    let keep_waiting = if method == "ack" {
                        channel.ack(seq_no, false)?
                    } else {
                        channel.nack(seq_no, false)?
                    };
                    if !keep_waiting {
                        return Ok(Value::Null);
                    }
                }

                Err(amqp_exception(
                    AmqpExceptionClass::Queue,
                    "Wait timeout exceed",
                ))
            }),
    );

    let factory = channel_factory(Arc::clone(&amqp_channel));

    (
        from_dsn_with("amqp://localhost?confirm_timeout=0.5", vec![], &factory),
        amqp_channel,
    )
}

#[test]
fn testALateAckIsNotTakenForTheConfirmOfTheNextMessage() {
    let (connection, _channel) =
        create_confirming_connection(vec![vec![], vec![("ack", 1), ("nack", 2)]], &[true, true]);

    let Err(e) = publish(&connection, "m1") else {
        panic!("The confirm of the first message should have timed out.");
    };
    assert!(e.is_a(AmqpExceptionClass::Queue.name()));

    let e = publish(&connection, "m2").unwrap_err();
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        "Message publication failed due to a negative acknowledgment (nack) from the broker.",
        message(&e)
    );
}

#[test]
fn testALateNackDoesNotFailTheNextMessage() {
    let (connection, _channel) =
        create_confirming_connection(vec![vec![], vec![("nack", 1), ("ack", 2)]], &[true, true]);

    let Err(e) = publish(&connection, "m1") else {
        panic!("The confirm of the first message should have timed out.");
    };
    assert!(e.is_a(AmqpExceptionClass::Queue.name()));

    publish(&connection, "m2").unwrap();
}

#[test]
fn testConfirmsAreCountedFromOneOnANewChannel() {
    let (connection, _channel) =
        create_confirming_connection(vec![vec![("ack", 1)], vec![("ack", 1)]], &[true, false]);

    publish(&connection, "m1").unwrap();
    publish(&connection, "m2").unwrap();
}

/// One confirm of the broker: whether it is an ack, the sequence number
/// and the "multiple" flag; or what the wait throws.
type Confirm = std::result::Result<(bool, i64, bool), Throwable>;

#[expect(clippy::unnecessary_wraps, reason = "an entry of a list of confirms")]
const fn ack(seq_no: i64, multiple: bool) -> Confirm {
    Ok((true, seq_no, multiple))
}

#[expect(clippy::unnecessary_wraps, reason = "an entry of a list of confirms")]
const fn nack(seq_no: i64, multiple: bool) -> Confirm {
    Ok((false, seq_no, multiple))
}

/// `createConfirmingChannel($waits)`: each `waitForConfirm()` call gives
/// the confirms of one entry to the callbacks, until one stops the wait.
fn create_confirming_channel(waits: Vec<Vec<Confirm>>) -> Arc<MockChannel> {
    let amqp_channel = MockChannel::new().on("isConnected", Expect::any().returns(true));
    let channel = weak(&amqp_channel);
    let count = waits.len();
    let mut waits: VecDeque<_> = waits.into();
    amqp_channel.on(
        "waitForConfirm",
        Expect::exactly(count)
            .with(vec![Value::Float(0.5)])
            .callback(move |_| {
                let channel = channel.upgrade().expect("the channel");
                for confirm in waits.pop_front().unwrap_or_default() {
                    let (is_ack, seq_no, multiple) = confirm?;
                    let keep_waiting = if is_ack {
                        channel.ack(seq_no, multiple)?
                    } else {
                        channel.nack(seq_no, multiple)?
                    };
                    if !keep_waiting {
                        break;
                    }
                }

                Ok(Value::Null)
            }),
    )
}

/// The arguments of `publish($body, [], 0, null)` for each key.
fn batch(messages: &[(impl Into<Key> + Clone, &str)]) -> Vec<(Key, BatchMessage)> {
    messages
        .iter()
        .map(|(key, body)| {
            (
                key.clone().into(),
                BatchMessage {
                    body: PhpString::from(*body),
                    headers: PhpArray::new(),
                    delay_in_ms: 0,
                    amqp_stamp: None,
                },
            )
        })
        .collect()
}

fn confirming_connection(
    amqp_channel: Arc<MockChannel>,
    amqp_exchange: Arc<MockExchange>,
) -> Connection {
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        amqp_channel,
        MockQueue::new(),
        amqp_exchange,
    );
    from_dsn_with("amqp://localhost?confirm_timeout=0.5", vec![], &factory)
}

/// `array_keys($exceptions)`.
fn failed_keys(exceptions: &[(Key, Throwable)]) -> Vec<Key> {
    exceptions.iter().map(|(key, _)| key.clone()).collect()
}

#[test]
fn testPublishBatchWaitsForTheConfirmsOnce() {
    let amqp_exchange = MockExchange::new().on("publish", Expect::exactly(3));
    let connection = confirming_connection(
        create_confirming_channel(vec![vec![ack(3, true)]]),
        amqp_exchange,
    );

    assert!(
        connection
            .publish_batch(batch(&[("a", "a"), ("b", "b"), ("c", "c")]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testPublishBatchWaitsAgainWhenTheWaitEndsBeforeAllMessagesAreConfirmed() {
    let connection = confirming_connection(
        create_confirming_channel(vec![vec![ack(1, false)], vec![ack(2, false)]]),
        MockExchange::new(),
    );

    assert!(
        connection
            .publish_batch(batch(&[(0, "a"), (1, "b")]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testPublishBatchTellsWhichMessagesWereNacked() {
    let connection = confirming_connection(
        create_confirming_channel(vec![vec![nack(3, false), ack(2, true), nack(4, false)]]),
        MockExchange::new(),
    );
    let exceptions = connection
        .publish_batch(batch(&[("a", "a"), ("b", "b"), ("c", "c"), ("d", "d")]))
        .unwrap();

    assert_eq!(
        vec![Key::from("c"), Key::from("d")],
        failed_keys(&exceptions)
    );
    assert!(exceptions[0].1.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        "Message publication failed due to a negative acknowledgment (nack) from the broker.",
        message(&exceptions[0].1)
    );
    assert!(exceptions[1].1.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testPublishBatchReportsTheUnconfirmedMessagesWhenTheWaitTimesOut() {
    let timeout = amqp_exception(AmqpExceptionClass::Queue, "Wait timeout exceed");
    let connection = confirming_connection(
        create_confirming_channel(vec![vec![ack(1, false), Err(Arc::clone(&timeout))]]),
        MockExchange::new(),
    );
    let exceptions = connection
        .publish_batch(batch(&[(0, "a"), (1, "b"), (2, "c")]))
        .unwrap();

    assert_eq!(vec![Key::from(1), Key::from(2)], failed_keys(&exceptions));
    let (first, second) = (&exceptions[0].1, &exceptions[1].1);
    assert!(Arc::ptr_eq(first, second));
    assert!(first.is_a(TRANSPORT_EXCEPTION));
    assert_eq!("Wait timeout exceed", message(first));
    assert!(Arc::ptr_eq(&timeout, &first.previous().unwrap()));
}

#[test]
fn testPublishBatchCountsTheMessagesPublishedBeforeOnTheChannel() {
    let connection = confirming_connection(
        create_confirming_channel(vec![
            vec![ack(1, false)],
            vec![ack(2, false), nack(3, false)],
        ]),
        MockExchange::new(),
    );
    publish(&connection, "first").unwrap();

    assert_eq!(
        vec![Key::from("b")],
        failed_keys(
            &connection
                .publish_batch(batch(&[("a", "a"), ("b", "b")]))
                .unwrap()
        )
    );
}

/// An exchange that keeps the bodies of `count` `publish()` calls.
fn recording_exchange(count: usize) -> (Arc<MockExchange>, Arc<Mutex<Vec<Value>>>) {
    let published = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&published);
    let exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(count).callback(move |args| {
            lock(&seen).push(args[0].clone());
            Ok(Value::Null)
        }),
    );
    (exchange, published)
}

#[test]
fn testPublishBatchPublishesTheUnconfirmedMessagesAgainAfterAConnectionException() {
    let (amqp_exchange, published) = recording_exchange(5);
    let connection = confirming_connection(
        create_confirming_channel(vec![
            vec![
                ack(1, false),
                Err(amqp_exception(
                    AmqpExceptionClass::Connection,
                    "a socket error occurred",
                )),
            ],
            vec![ack(2, true)],
        ]),
        amqp_exchange,
    );

    assert!(
        connection
            .publish_batch(batch(&[(0, "a"), (1, "b"), (2, "c")]))
            .unwrap()
            .is_empty()
    );
    assert_eq!(["a", "b", "c", "b", "c"].map(s).to_vec(), *lock(&published));
}

#[test]
fn testPublishBatchWithoutConfirms() {
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new().on("waitForConfirm", Expect::never()),
        MockQueue::new(),
        MockExchange::new().on("publish", Expect::exactly(2)),
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);

    assert!(
        connection
            .publish_batch(batch(&[(0, "a"), (1, "b")]))
            .unwrap()
            .is_empty()
    );
}

#[test]
fn testPublishBatchWithoutConfirmsStopsAtTheFirstFailure() {
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(2).callback(|args| {
            if args[0] == s("b") {
                return Err(amqp_exception(
                    AmqpExceptionClass::Channel,
                    "Could not publish.",
                ));
            }
            Ok(Value::Null)
        }),
    );

    let connection = from_dsn_with("amqp://localhost", vec![], &exchange_factory(amqp_exchange));
    let exceptions = connection
        .publish_batch(batch(&[("a", "a"), ("b", "b"), ("c", "c")]))
        .unwrap();

    assert_eq!(
        vec![Key::from("b"), Key::from("c")],
        failed_keys(&exceptions)
    );
    let (first, second) = (&exceptions[0].1, &exceptions[1].1);
    assert!(Arc::ptr_eq(first, second));
    assert!(first.is_a(TRANSPORT_EXCEPTION));
    assert_eq!("Could not publish.", message(first));
}

#[test]
fn testItCanBeConstructedWithTLSOptionsAndNonTLSDsn() {
    assert_eq!(
        default_connection(),
        Connection::from_dsn(
            "amqp://",
            &map(vec![
                ("cacert", s("foobar")),
                ("cert", s("foobar")),
                ("key", s("foobar")),
                ("verify", Value::Bool(false)),
            ]),
            None,
        )
        .unwrap()
    );
}

const VERIFY_CASES: [(&str, bool); 8] = [
    ("verify=true", true),
    ("verify=yes", true),
    ("verify=on", true),
    ("verify=1", true),
    ("verify=false", false),
    ("verify=no", false),
    ("verify=off", false),
    ("verify=0", false),
];

/// A factory that keeps the credentials of the last `createConnection()`.
fn credentials_factory(
    on_credentials: impl Fn(&PhpArray) + Send + Sync + 'static,
) -> Arc<TestAmqpFactory> {
    stub_factory().on(
        "createConnection",
        Expect::any().callback(move |args| {
            let Some(Value::Array(credentials)) = args.first() else {
                panic!("no credentials");
            };
            on_credentials(credentials);
            Ok(Value::Null)
        }),
    )
}

#[test]
fn testItReadsTheVerifyOptionAsABoolean() {
    let connection_options = Arc::new(Mutex::new(PhpArray::new()));
    let kept = Arc::clone(&connection_options);
    let factory = credentials_factory(move |credentials| *lock(&kept) = credentials.clone());
    let verify = || lock(&connection_options).get(&Key::from("verify")).cloned();

    let mut cases = VERIFY_CASES.to_vec();
    cases.push(("verify=", false));
    for (query, expected) in cases {
        from_dsn_with(
            &format!("amqps://localhost?cacert=/etc/ssl/certs&{query}"),
            vec![],
            &factory,
        )
        .channel()
        .unwrap();
        assert_eq!(Some(Value::Bool(expected)), verify(), "{query}");
    }

    from_dsn_with(
        "amqps://localhost?cacert=/etc/ssl/certs",
        vec![("verify", s("true"))],
        &factory,
    )
    .channel()
    .unwrap();
    assert_eq!(Some(Value::Bool(true)), verify());

    from_dsn_with(
        "amqps://localhost?cacert=/etc/ssl/certs",
        vec![("verify", Value::Null)],
        &factory,
    )
    .channel()
    .unwrap();
    assert_eq!(None, verify());
}

#[test]
fn testItRejectsInvalidVerifyOptions() {
    for query in ["verify=ture", "verify=2", "verify[]=1"] {
        let Err(e) = from_dsn(&format!("amqps://localhost?cacert=/etc/ssl/certs&{query}")) else {
            panic!("\"{query}\" should have been rejected.");
        };
        assert!(e.is_a(INVALID_ARGUMENT));
        assert_eq!(
            "Option \"verify\" of the AMQP Messenger transport must be a boolean.",
            message(&e)
        );
    }
}

#[test]
fn testTheAmqpExtensionGetsTheVerifyOption() {
    let verify = Arc::new(Mutex::new(None));
    let kept = Arc::clone(&verify);
    let factory = credentials_factory(move |credentials| {
        *lock(&kept) = Some(LapinConnection::new(credentials).unwrap().get_verify());
    });

    for (query, expected) in VERIFY_CASES {
        from_dsn_with(
            &format!("amqps://localhost?cacert=/etc/ssl/certs&{query}"),
            vec![],
            &factory,
        )
        .channel()
        .unwrap();
        assert_eq!(Some(expected), *lock(&verify), "{query}");
    }

    from_dsn_with(
        "amqps://localhost?cacert=/etc/ssl/certs",
        vec![("verify", Value::Null)],
        &factory,
    )
    .channel()
    .unwrap();
    assert_eq!(
        Some(LapinConnection::new(&PhpArray::new()).unwrap().get_verify()),
        *lock(&verify)
    );
}

#[test]
fn testItCanRetryPublishWhenAMQPConnectionExceptionIsThrown() {
    let socket_error = || amqp_exception(AmqpExceptionClass::Connection, "a socket error occurred");
    let mut errors = VecDeque::from([socket_error()]);
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(2).callback(move |_| errors.pop_front().map_or(Ok(Value::Null), Err)),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish(&connection, "body").unwrap();
}

#[test]
fn testItCanRetryPublishWithDelayWhenAMQPConnectionExceptionIsThrown() {
    let socket_error = || amqp_exception(AmqpExceptionClass::Connection, "a socket error occurred");
    let mut errors = VecDeque::from([socket_error()]);
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(2).callback(move |_| errors.pop_front().map_or(Ok(Value::Null), Err)),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    publish_with(&connection, "body", vec![], 5000, None).unwrap();
}

#[test]
fn testItDoesNotReconnectWhileMessageIsInFlightWhenHeartbeatExpires() {
    let _clock = clock();
    let connected = Arc::new(Mutex::new(true));

    let amqp_connection = MockConnection::new()
        .on("disconnect", Expect::never())
        .on("pdisconnect", Expect::never());
    let flag = Arc::clone(&connected);
    amqp_connection.on(
        "connect",
        Expect::any().callback(move |_| {
            *lock(&flag) = true;
            Ok(Value::Null)
        }),
    );

    let amqp_channel = MockChannel::new().with_connection(amqp_connection.clone());
    let flag = Arc::clone(&connected);
    amqp_channel.on(
        "isConnected",
        Expect::any().callback(move |_| Ok(Value::Bool(*lock(&flag)))),
    );

    let amqp_exchange = MockExchange::new().on("publish", Expect::once());

    let amqp_envelope = AmqpEnvelope {
        delivery_tag: Some(1),
        ..AmqpEnvelope::default()
    };

    let queue = MockQueue::new()
        .with_envelopes(vec![Some(amqp_envelope)])
        .on("get", Expect::once())
        .on("ack", Expect::once().with(vec![Value::Int(1)]));
    let queue_after_reconnect = MockQueue::new().on("ack", Expect::never());

    let factory = TestAmqpFactory::lists(
        vec![amqp_connection as Arc<dyn AmqpConnection>],
        vec![amqp_channel as Arc<dyn AmqpChannel>],
        vec![
            queue as Arc<dyn AmqpQueue>,
            queue_after_reconnect as Arc<dyn AmqpQueue>,
        ],
        vec![amqp_exchange as Arc<dyn AmqpExchange>],
    );

    let connection = from_dsn_with("amqp://localhost?heartbeat=1", vec![], &factory);

    let envelope = connection.get(DEFAULT_EXCHANGE_NAME).unwrap().unwrap();

    connection.set_last_activity_time(php2rs_compatibility_tools::value::clock::time() - 3);

    publish(&connection, "body").unwrap();
    connection.ack(&envelope, DEFAULT_EXCHANGE_NAME).unwrap();
}

#[test]
fn testItReconnectsWhenHeartbeatExpiresAfterGettingNoMessage() {
    let _clock = clock();
    let connected = Arc::new(Mutex::new(true));

    let amqp_connection = MockConnection::new();
    let flag = Arc::clone(&connected);
    amqp_connection.on(
        "disconnect",
        Expect::once().callback(move |_| {
            *lock(&flag) = false;
            Ok(Value::Null)
        }),
    );
    let flag = Arc::clone(&connected);
    amqp_connection.on(
        "connect",
        Expect::any().callback(move |_| {
            *lock(&flag) = true;
            Ok(Value::Null)
        }),
    );

    let amqp_channel = MockChannel::new().with_connection(amqp_connection.clone());
    let flag = Arc::clone(&connected);
    amqp_channel.on(
        "isConnected",
        Expect::any().callback(move |_| Ok(Value::Bool(*lock(&flag)))),
    );

    let factory = TestAmqpFactory::new(
        amqp_connection,
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    );

    let connection = from_dsn_with("amqp://localhost?heartbeat=1", vec![], &factory);

    assert!(connection.get(DEFAULT_EXCHANGE_NAME).unwrap().is_none());
    assert!(connection.get(DEFAULT_EXCHANGE_NAME).unwrap().is_none());

    connection.set_last_activity_time(php2rs_compatibility_tools::value::clock::time() - 3);

    connection.get(DEFAULT_EXCHANGE_NAME).unwrap();
}

#[rstest]
#[case("amqp://localhost", false, "connect", Some("disconnect"))]
#[case(
    "amqp://localhost?prefetch_count=3",
    true,
    "connect",
    Some("disconnect")
)]
#[case(
    "amqp://localhost?prefetch_count=3&confirm_timeout=1",
    false,
    "connect",
    Some("disconnect")
)]
#[case("amqp://localhost?persistent=true", false, "pconnect", None)]
#[case(
    "amqp://localhost?persistent=true&prefetch_count=3",
    false,
    "pconnect",
    None
)]
#[case(
    "amqp://localhost?persistent=true&prefetch_count=3&confirm_timeout=1",
    false,
    "pconnect",
    None
)]
#[case(
    "amqp://localhost?persistent=true&prefetch_count=3",
    true,
    "pconnect",
    Some("pdisconnect")
)]
#[case(
    "amqp://localhost?persistent=true&prefetch_count=3&confirm_timeout=1",
    true,
    "pconnect",
    Some("pdisconnect")
)]
fn testCloseKeepsOnlyPersistentConnectionsThatDidNotConsume(
    #[case] dsn: &str,
    #[case] consume: bool,
    #[case] connect_method: &str,
    #[case] disconnect_method: Option<&str>,
) {
    let amqp_connection = MockConnection::new()
        .on(connect_method, Expect::exactly(2))
        .on(
            "isPersistent",
            Expect::any().returns(connect_method == "pconnect"),
        );
    for method in ["disconnect", "pdisconnect"] {
        amqp_connection.on(
            method,
            if disconnect_method == Some(method) {
                Expect::once()
            } else {
                Expect::never()
            },
        );
    }
    let amqp_channel = MockChannel::new()
        .on("isConnected", Expect::any().returns(true))
        .with_connection(amqp_connection.clone());
    let factory = TestAmqpFactory::new(
        amqp_connection,
        amqp_channel,
        MockQueue::new(),
        MockExchange::new(),
    );

    let connection = from_dsn_with(dsn, vec![], &factory);
    connection.close().unwrap();
    if consume {
        connection.consume(&names(&["messages"]), 1).unwrap();
    } else {
        publish(&connection, "body").unwrap();
    }
    connection.close().unwrap();
    connection.channel().unwrap();
}

/// The factory's lists give the consume objects first and the publish
/// objects after them, in the order in which the transport creates them.
#[test]
fn testAConsumingConnectionWaitsForConfirmsOnAConnectionOfItsOwn() {
    let wait = || Expect::once().with(vec![Value::Float(0.5)]);
    let consume_connection = MockConnection::new()
        .on("pconnect", Expect::once())
        .on("isPersistent", Expect::any().returns(true))
        .on("pdisconnect", Expect::once());
    let publish_connection = MockConnection::new()
        .on("connect", Expect::once())
        .on("disconnect", Expect::once());
    let consume_channel = MockChannel::new()
        .on("isConnected", Expect::any().returns(true))
        .with_connection(consume_connection.clone())
        .on("setPrefetchCount", Expect::once().with(vec![Value::Int(3)]))
        .on("confirmSelect", Expect::once())
        .on("waitForConfirm", wait());
    let publish_channel = MockChannel::new()
        .on("isConnected", Expect::any().returns(true))
        .with_connection(publish_connection.clone())
        .on("confirmSelect", Expect::once())
        .on("waitForConfirm", wait());
    let consume_exchange = MockExchange::new()
        .on("declareExchange", Expect::once())
        .on("publish", Expect::once().with(vec![s("before")]));
    let publish_exchange = MockExchange::new().on("publish", Expect::once().with(vec![s("after")]));

    let factory = TestAmqpFactory::lists(
        vec![consume_connection, publish_connection],
        vec![consume_channel, publish_channel],
        vec![consumed_queue()],
        vec![consume_exchange, publish_exchange],
    )
    .on("createConnection", Expect::exactly(2))
    .on("createExchange", Expect::exactly(2));

    let connection = from_dsn_with(
        "amqp://localhost?prefetch_count=3&confirm_timeout=0.5&persistent=true",
        vec![],
        &factory,
    );
    publish(&connection, "before").unwrap();
    assert_eq!(
        1,
        connection.consume(&names(&["messages"]), 1).unwrap().len()
    );
    publish(&connection, "after").unwrap();
    connection.close().unwrap();
}

#[test]
fn testAConsumingConnectionThatDoesNotWaitForConfirmsPublishesOnItsOwnChannel() {
    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new().on("isConnected", Expect::any().returns(true)),
        MockQueue::new().on("getName", Expect::any().returns("messages")),
        MockExchange::new().on("publish", Expect::once().with(vec![s("body")])),
    )
    .on("createConnection", Expect::once());

    let connection = from_dsn_with("amqp://localhost?prefetch_count=3", vec![], &factory);
    connection.consume(&names(&["messages"]), 1).unwrap();
    publish(&connection, "body").unwrap();
}

#[test]
fn testAPublishRetriedOnAConsumingConnectionKeepsItsConsumeChannel() {
    let connected = || MockChannel::new().on("isConnected", Expect::any().returns(true));
    let consume_channel = connected();
    let mut attempts = 0;
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(2).callback(move |_| {
            attempts += 1;
            if attempts == 1 {
                return Err(amqp_exception(
                    AmqpExceptionClass::Connection,
                    "a socket error occurred",
                ));
            }
            Ok(Value::Null)
        }),
    );

    let factory = TestAmqpFactory::lists(
        vec![
            MockConnection::new(),
            MockConnection::new(),
            MockConnection::new(),
        ],
        vec![consume_channel.clone(), connected()],
        vec![MockQueue::new().on("getName", Expect::any().returns("messages"))],
        vec![amqp_exchange],
    )
    // the consume connection, then one publish connection per attempt
    .on("createConnection", Expect::exactly(3));

    let connection = from_dsn_with(
        "amqp://localhost?prefetch_count=3&confirm_timeout=0.5",
        vec![],
        &factory,
    );
    connection.consume(&names(&["messages"]), 1).unwrap();
    publish(&connection, "body").unwrap();

    assert!(std::ptr::addr_eq(
        Arc::as_ptr(&consume_channel),
        Arc::as_ptr(&connection.channel().unwrap())
    ));
}

#[test]
fn testClearResetsInFlightMessagesCounter() {
    let factory = stub_factory();
    let connection = from_dsn_with("amqp://localhost", vec![], &factory);

    connection.set_in_flight_messages(2);

    connection.clear();

    assert_eq!(0, connection.in_flight_messages());
}

#[test]
fn testItWillRetryMaxThreeTimesWhenAMQPConnectionExceptionIsThrown() {
    let exception = amqp_exception(AmqpExceptionClass::Connection, "a socket error occurred");
    let thrown = Arc::clone(&exception);
    let amqp_exchange = MockExchange::new().on(
        "publish",
        Expect::exactly(4).callback(move |_| Err(Arc::clone(&thrown))),
    );
    let factory = exchange_factory(amqp_exchange);

    let connection = from_dsn_with("amqp://localhost", vec![], &factory);
    let e = publish(&connection, "body").unwrap_err();
    assert!(e.is_a(AmqpExceptionClass::Connection.name()));
    assert_eq!(message(&exception), message(&e));
}

#[test]
fn testGettingDefaultExchange() {
    let amqp_exchange = MockExchange::new()
        .on("setName", Expect::once().with(vec![s("")]))
        .on("setType", Expect::once().with(vec![s(AMQP_EX_TYPE_DIRECT)]))
        .on("setFlags", Expect::never())
        .on("setArguments", Expect::never());

    let factory = exchange_factory(amqp_exchange).on("createExchange", Expect::once());

    let connection = Connection::new(
        &map(localhost(5672)),
        map(vec![("name", s(""))]),
        map(vec![("", empty())]),
        factory.factory(),
    )
    .unwrap();

    connection.exchange().unwrap();
}

#[test]
fn testBindIsNotCalledWhenPublishingInDefaultExchange() {
    let amqp_exchange = MockExchange::new().on("declareExchange", Expect::never());
    let queue = MockQueue::new().on("bind", Expect::never());

    let factory = TestAmqpFactory::new(
        MockConnection::new(),
        MockChannel::new(),
        queue,
        amqp_exchange,
    )
    .on("createExchange", Expect::once())
    .on("createQueue", Expect::once());

    let connection = Connection::new(
        &map(localhost(5672)),
        map(vec![("name", s(""))]),
        map(vec![("", empty())]),
        factory.factory(),
    )
    .unwrap();

    publish(&connection, "body").unwrap();
}

#[test]
fn testDefaultQueueBindingCanBeDisabledViaQueuesOption() {
    assert_eq!(
        connection(
            localhost(5672),
            vec![("name", s(DEFAULT_EXCHANGE_NAME))],
            vec![],
        ),
        Connection::from_dsn("amqp://", &map(vec![("queues", Value::Bool(false))]), None).unwrap()
    );
}

#[test]
fn testDefaultQueueBindingCanBeDisabledViaDsnQueuesOption() {
    assert_eq!(
        connection(
            localhost(5672),
            vec![("name", s(DEFAULT_EXCHANGE_NAME))],
            vec![],
        ),
        from_dsn("amqp://localhost?queues=false").unwrap()
    );
}
