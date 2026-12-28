//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\ConnectionTest.php.
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/ConnectionTest.php

use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::date_create::date_create;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, ConnectionInterface, DbalConnection,
};
use php2rust_doctrine_dbal::platforms::{
    MariaDB1060Platform, MariaDBPlatform, MySQL80Platform, MySQLPlatform, OraclePlatform,
    PostgreSQLPlatform, SQLServerPlatform, SQLitePlatform, SharedPlatform,
};
use php2rust_doctrine_dbal::schema::Table;
use rstest::rstest;
use symfony_messenger::exception::Throwable;

use crate::support::{
    Expect, MockDbal, MockQueryBuilder, MockResult, dbal_stub_exception, dummy_headers,
    empty_schema, json_encode, list_of, map, runtime_exception,
};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

/// `new Connection($configuration, $driverConnection)`.
fn connection(configuration: Vec<(&str, Value)>, driver: &Arc<MockDbal>) -> Connection {
    Connection::new(
        map(configuration),
        Arc::clone(driver) as Arc<dyn DbalConnection>,
    )
}

/// `['id' => $id, 'body' => $body, 'headers' => json_encode(['type' => DummyMessage::class])]`.
fn row(id: impl Into<Value>, body: &str) -> PhpArray {
    map(vec![
        ("id", id.into()),
        ("body", Value::from(body)),
        ("headers", Value::from(json_encode(&dummy_headers()))),
    ])
}

fn field(row: &PhpArray, key: &str) -> Value {
    row.get(&Key::from(key)).cloned().unwrap_or(Value::Null)
}

fn assert_same_exception(expected: &Throwable, actual: &Throwable) {
    assert_eq!(expected.class(), actual.class());
    assert_eq!(expected.message(), actual.message());
}

#[test]
fn testGetAMessageWillChangeItsStatus() {
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::get_result(Some(row(1, "{\"message\":\"Hi\"}")));
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));

    query_builder.on("getSQL", Expect::any().returns(""));
    query_builder.on("getParameters", Expect::any().returns(PhpArray::new()));
    query_builder.on("getParameterTypes", Expect::any().returns(PhpArray::new()));
    driver.on("executeStatement", Expect::any().returns(1));

    let connection = connection(vec![], &driver);
    let doctrine_envelope = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::Int(1), field(&doctrine_envelope[0], "id"));
    assert_eq!(
        Value::from("{\"message\":\"Hi\"}"),
        field(&doctrine_envelope[0], "body")
    );
    assert_eq!(dummy_headers(), field(&doctrine_envelope[0], "headers"));
}

#[test]
fn testGetWithNoPendingMessageWillReturnNull() {
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::get_result(None);
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));

    query_builder.on("getSQL", Expect::any().returns("SELECT FOR UPDATE"));
    driver.on("createQueryBuilder", Expect::once());
    driver.on("update", Expect::never());

    let connection = connection(vec![], &driver);
    assert!(connection.get(1).unwrap().is_none());
}

#[test]
fn testGetWithSkipLockedWithForUpdateMethod() {
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::get_result(None);
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));

    query_builder.on(
        "forUpdate",
        Expect::once().with(vec![Value::from("SKIP_LOCKED")]),
    );
    query_builder.on(
        "getSQL",
        Expect::any().returns("SELECT FOR UPDATE SKIP LOCKED"),
    );
    driver.on("createQueryBuilder", Expect::once());
    driver.on("update", Expect::never());
    driver.on(
        "executeQuery",
        Expect::any().callback(|args| {
            assert!(crate::support::string_of(&args[0]).contains("SKIP LOCKED"));
            Ok(Value::Null)
        }),
    );

    let connection = connection(vec![("skip_locked", Value::Bool(true))], &driver);
    assert!(connection.get(1).unwrap().is_none());
}

#[test]
fn testGetRethrowsTheCommitExceptionWhenTheTransactionIsNoLongerActive() {
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::get_result(None);
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));
    let exception = dbal_stub_exception();

    query_builder.on("getSQL", Expect::any().returns("SELECT FOR UPDATE"));
    driver.on("commit", Expect::any().throws(Arc::clone(&exception)));
    driver.on("isTransactionActive", Expect::any().returns(false));
    driver.on("rollBack", Expect::never());

    let connection = connection(vec![], &driver);

    let Err(e) = connection.get(1) else {
        panic!("get() should throw");
    };
    assert_same_exception(&exception, &e);
}

#[test]
fn testItThrowsATransportExceptionIfItCannotAcknowledgeMessage() {
    let driver = Arc::new(MockDbal::new());
    driver.on("delete", Expect::any().throws(dbal_stub_exception()));

    let connection = connection(vec![], &driver);
    let Err(e) = connection.ack("dummy_id") else {
        panic!("ack() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

#[test]
fn testItThrowsATransportExceptionIfItCannotRejectMessage() {
    let driver = Arc::new(MockDbal::new());
    driver.on("delete", Expect::any().throws(dbal_stub_exception()));

    let connection = connection(vec![], &driver);
    let Err(e) = connection.reject("dummy_id") else {
        panic!("reject() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
}

/// The values of `values()` of `send()`.
fn insert_values() -> Value {
    Value::Array(map(vec![
        ("body", Value::from("?")),
        ("headers", Value::from("?")),
        ("queue_name", Value::from("?")),
        ("created_at", Value::from("?")),
        ("available_at", Value::from("?")),
    ]))
}

#[rstest]
#[case::testSend(Value::from("1"))]
#[case::testSendLastInsertIdReturnsInteger(Value::Int(1))]
fn testSend(#[case] last_insert_id: Value) {
    let query_builder = MockQueryBuilder::new();
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder));

    driver.on("createQueryBuilder", Expect::once());
    query_builder.on("insert", Expect::once());
    query_builder.on("values", Expect::once().with(vec![insert_values()]));
    query_builder.on("getSQL", Expect::once().returns("INSERT"));
    driver.on("beginTransaction", Expect::once());
    driver.on(
        "executeStatement",
        Expect::once().with(vec![Value::from("INSERT")]).returns(1),
    );
    driver.on("lastInsertId", Expect::once().returns(last_insert_id));
    driver.on("commit", Expect::once());

    let connection = connection(vec![], &driver);
    let id = connection
        .send(&"test".into(), &Value::Array(PhpArray::new()), 0)
        .unwrap();

    assert_eq!("1", id);
}

#[test]
fn testKeepalive() {
    let query_builder = MockQueryBuilder::new();
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder));

    let connection = connection(
        vec![
            ("redeliver_timeout", Value::Int(30)),
            ("table_name", Value::from("messenger_messages")),
        ],
        &driver,
    );

    query_builder.on(
        "update",
        Expect::once().with(vec![Value::from("messenger_messages")]),
    );
    query_builder.on(
        "set",
        Expect::once().with(vec![Value::from("delivered_at"), Value::from("?")]),
    );
    query_builder.on("where", Expect::once().with(vec![Value::from("id = ?")]));
    query_builder.on("getSQL", Expect::once().returns("UPDATE"));

    driver.on("createQueryBuilder", Expect::once());
    driver.on(
        "executeStatement",
        Expect::once().with(vec![Value::from("UPDATE")]).returns(1),
    );

    // the keepalive runs from a signal handler that can interrupt the connection between a
    // driver call and its nesting-level update, where a transaction corrupts that state
    driver.on("beginTransaction", Expect::never());
    driver.on("commit", Expect::never());
    driver.on("rollBack", Expect::never());

    connection.keepalive("1", None).unwrap();
}

#[test]
fn testKeepaliveWrapsFailuresInTransportException() {
    let query_builder = MockQueryBuilder::new();
    query_builder.on("getSQL", Expect::any().returns("UPDATE"));

    let driver = Arc::new(MockDbal::new().query_builder(&query_builder));
    driver.on(
        "executeStatement",
        Expect::any().throws(runtime_exception("No connection.")),
    );
    driver.on("rollBack", Expect::never());

    let connection = connection(
        vec![
            ("redeliver_timeout", Value::Int(30)),
            ("table_name", Value::from("messenger_messages")),
        ],
        &driver,
    );

    let Err(e) = connection.keepalive("1", None) else {
        panic!("keepalive() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(e.message().to_string().contains("No connection."));
}

#[test]
fn testKeepaliveThrowsExceptionWhenRedeliverTimeoutIsLessThenInterval() {
    let driver = Arc::new(MockDbal::new());

    let connection = connection(vec![("redeliver_timeout", Value::Int(30))], &driver);

    let Err(e) = connection.keepalive("1", Some(60)) else {
        panic!("keepalive() should throw");
    };
    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert!(e.message().to_string().contains(
        "Doctrine redeliver_timeout (30s) cannot be smaller than the keepalive interval (60s)."
    ));
}

#[test]
fn testSendRethrowsTheCommitExceptionWhenTheTransactionIsNoLongerActive() {
    let query_builder = MockQueryBuilder::new();
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder));
    let exception = dbal_stub_exception();

    query_builder.on("getSQL", Expect::any().returns("INSERT"));
    driver.on("executeStatement", Expect::any().returns(1));
    driver.on("lastInsertId", Expect::any().returns("1"));
    driver.on("commit", Expect::any().throws(Arc::clone(&exception)));
    driver.on("isTransactionActive", Expect::any().returns(false));
    driver.on("rollBack", Expect::never());

    let connection = connection(vec![], &driver);

    let Err(e) = connection.send(&"test".into(), &Value::Array(PhpArray::new()), 0) else {
        panic!("send() should throw");
    };
    assert_same_exception(&exception, &e);
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC").unwrap()
}

/// `$date` as seconds since the epoch, with its microseconds.
fn seconds(date: &DateTimeImmutable) -> f64 {
    date.format("U.u").parse().unwrap()
}

/// The date of a `DateTimeImmutable` object.
fn date_of(value: &Value) -> DateTimeImmutable {
    let Value::Object(object) = value else {
        panic!("not a date: {value:?}");
    };
    assert_eq!("DateTimeImmutable", object.class());
    let properties = object.properties();
    let date = crate::support::string_of(&properties.get(&Key::from("date")).cloned().unwrap());
    let zone = crate::support::string_of(&properties.get(&Key::from("timezone")).cloned().unwrap());
    date_create(date.as_bytes(), TimeZone::identifier(&zone))
        .unwrap()
        .unwrap()
}

/// `getAvailableAtOfSentMessage($delay)`, in seconds.
fn get_available_at_of_sent_message(delay: i64) -> f64 {
    let query_builder = MockQueryBuilder::new();
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder));

    driver.on("createQueryBuilder", Expect::once());
    query_builder.on("insert", Expect::once());
    query_builder.on("values", Expect::once());
    query_builder.on("getSQL", Expect::once().returns("INSERT"));

    let available_at: Arc<Mutex<Option<Value>>> = Arc::new(Mutex::new(None));
    let captured = Arc::clone(&available_at);
    driver.on(
        "executeStatement",
        Expect::once()
            .with(vec![Value::from("INSERT")])
            .callback(move |args| {
                let Value::Array(parameters) = &args[1] else {
                    panic!("no parameters");
                };
                *captured.lock().unwrap() = parameters.get(&Key::Int(4)).cloned();
                Ok(Value::Int(1))
            }),
    );
    driver.on("lastInsertId", Expect::once().returns("1"));

    connection(vec![], &driver)
        .send(&"test".into(), &Value::Array(PhpArray::new()), delay)
        .unwrap();

    let available_at = date_of(&available_at.lock().unwrap().clone().unwrap());

    // the column holds seconds, so the fractional part never reaches the database
    #[expect(clippy::cast_precision_loss, reason = "a timestamp")]
    let whole = available_at.timestamp() as f64;
    whole
}

#[rstest]
#[case::_1ms(1)]
#[case::_500ms(500)]
#[case::_999ms(999)]
#[case::_1000ms(1000)]
#[case::_1001ms(1001)]
#[case::_2500ms(2500)]
fn testSendMakesTheMessageAvailableNoEarlierThanTheDelay(#[case] delay: i64) {
    let before_send = seconds(&DateTimeImmutable::now(utc()));
    let available_at = get_available_at_of_sent_message(delay);
    let after_send = seconds(&DateTimeImmutable::now(utc()));

    #[expect(clippy::cast_precision_loss, reason = "small delays")]
    let (delay, upper) = (delay as f64 / 1000.0, (delay + 1000) as f64 / 1000.0);
    assert!(available_at >= before_send + delay - 1e-6);
    assert!(available_at < after_send + upper);
}

#[test]
fn testSendMakesAMessageWithoutDelayAvailableImmediately() {
    let available_at = get_available_at_of_sent_message(0);

    assert!(available_at <= seconds(&DateTimeImmutable::now(utc())));
}

#[rstest]
#[case::no_options("doctrine://default", vec![], "default", "messenger_messages", 3600, "default", true)]
#[case::test_options_array(
    "doctrine://default",
    vec![
        ("table_name", Value::from("name_from_options")),
        ("redeliver_timeout", Value::Int(1800)),
        ("queue_name", Value::from("important")),
        ("auto_setup", Value::Bool(false)),
    ],
    "default", "name_from_options", 1800, "important", false
)]
#[case::options_from_dsn(
    "doctrine://default?table_name=name_from_dsn&redeliver_timeout=1200&queue_name=normal&auto_setup=false",
    vec![], "default", "name_from_dsn", 1200, "normal", false
)]
#[case::options_from_dsn_array_wins_over_options_from_options(
    "doctrine://default?table_name=name_from_dsn&redeliver_timeout=1200&queue_name=normal&auto_setup=true",
    vec![
        ("table_name", Value::from("name_from_options")),
        ("redeliver_timeout", Value::Int(1800)),
        ("queue_name", Value::from("important")),
        ("auto_setup", Value::Bool(false)),
    ],
    "default", "name_from_dsn", 1200, "normal", true
)]
#[case::options_from_dsn_with_falsey_boolean("doctrine://default?auto_setup=0", vec![], "default", "messenger_messages", 3600, "default", false)]
#[case::options_from_dsn_with_thruthy_boolean("doctrine://default?auto_setup=1", vec![], "default", "messenger_messages", 3600, "default", true)]
fn testBuildConfiguration(
    #[case] dsn: &str,
    #[case] options: Vec<(&str, Value)>,
    #[case] expected_connection: &str,
    #[case] expected_table_name: &str,
    #[case] expected_redeliver_timeout: i64,
    #[case] expected_queue: &str,
    #[case] expected_auto_setup: bool,
) {
    let config = Connection::build_configuration(dsn, &map(options)).unwrap();
    let actual = (
        field(&config, "connection"),
        field(&config, "table_name"),
        php2rs_compatibility_tools::value::ops::to_int(&field(&config, "redeliver_timeout")),
        field(&config, "queue_name"),
        field(&config, "auto_setup").is_truthy(),
    );
    assert_eq!(
        (
            Value::from(expected_connection),
            Value::from(expected_table_name),
            expected_redeliver_timeout,
            Value::from(expected_queue),
            expected_auto_setup,
        ),
        actual
    );
}

fn build_configuration_error(dsn: &str, options: Vec<(&str, Value)>) -> Throwable {
    let Err(e) = Connection::build_configuration(dsn, &map(options)) else {
        panic!("{dsn} should have been rejected.");
    };
    assert!(e.is_a(INVALID_ARGUMENT_EXCEPTION));
    e
}

#[test]
fn testItThrowsAnExceptionIfAnExtraOptionsInDefined() {
    let e = build_configuration_error(
        "doctrine://default",
        vec![("new_option", Value::from("woops"))],
    );
    assert!(e.message().to_string().contains(
        "Unknown option found: [new_option]. Allowed options are [table_name, queue_name, redeliver_timeout, auto_setup]"
    ));
}

#[test]
fn testItThrowsAnExceptionIfAnExtraOptionsInDefinedInDSN() {
    let e = build_configuration_error("doctrine://default?new_option=woops", vec![]);
    assert!(e.message().to_string().contains(
        "Unknown option found in DSN: [new_option]. Allowed options are [table_name, queue_name, redeliver_timeout, auto_setup]"
    ));
}

#[rstest]
#[case::redeliver_timeout_1h(
    "redeliver_timeout=1h",
    "Option \"redeliver_timeout\" of the Doctrine Messenger transport must be an integer."
)]
#[case::redeliver_timeout_1_5(
    "redeliver_timeout=1.5",
    "Option \"redeliver_timeout\" of the Doctrine Messenger transport must be an integer."
)]
#[case::redeliver_timeout_empty(
    "redeliver_timeout=",
    "Option \"redeliver_timeout\" of the Doctrine Messenger transport must be an integer."
)]
#[case::auto_setup_nope(
    "auto_setup=nope",
    "Option \"auto_setup\" of the Doctrine Messenger transport must be a boolean."
)]
fn testBuildConfigurationWithInvalidQueryOptions(#[case] query: &str, #[case] message: &str) {
    let e = build_configuration_error(&format!("doctrine://default?{query}"), vec![]);
    assert_eq!(message, e.message().to_string());
}

#[test]
fn testBuildConfigurationWithInvalidOptions() {
    let e = build_configuration_error(
        "doctrine://default",
        vec![("redeliver_timeout", Value::Float(1.5))],
    );
    assert!(e.message().to_string().contains(
        "Option \"redeliver_timeout\" of the Doctrine Messenger transport must be an integer."
    ));
}

#[test]
fn testFind() {
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::find_result(row(1, "{\"message\":\"Hi\"}"));
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));

    query_builder.on(
        "where",
        Expect::once().with(vec![Value::from("m.id = ? and m.queue_name = ?")]),
    );
    query_builder.on("getSQL", Expect::any().returns(""));
    query_builder.on("getParameters", Expect::any().returns(PhpArray::new()));

    let connection = connection(vec![], &driver);
    let doctrine_envelope = connection.find(&Value::Int(1)).unwrap().unwrap();
    assert_eq!(Value::Int(1), field(&doctrine_envelope, "id"));
    assert_eq!(
        Value::from("{\"message\":\"Hi\"}"),
        field(&doctrine_envelope, "body")
    );
    assert_eq!(dummy_headers(), field(&doctrine_envelope, "headers"));
}

#[rstest]
#[case::int_1(Value::Int(1))]
#[case::int_min(Value::Int(i64::MIN))]
#[case::int_max(Value::Int(i64::MAX))]
#[case::leading_zeros("00012")]
#[case::above_int32("2147483648")]
#[case::max_string("9223372036854775807")]
#[case::minus_1("-1")]
#[case::min_string("-9223372036854775808")]
#[case::max_with_zeros("009223372036854775807")]
#[case::min_with_zeros("-009223372036854775808")]
fn testFindAcceptsIntegerIds(#[case] id: impl Into<Value>) {
    let id = id.into();
    let query_builder = MockQueryBuilder::new();
    let stmt = MockResult::find_result(map(vec![
        ("id", id.clone()),
        ("body", Value::from("message")),
        ("headers", Value::from("[]")),
    ]));
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));
    query_builder.on("getSQL", Expect::any().returns(""));
    driver.on(
        "executeQuery",
        Expect::once().with(vec![
            Value::from(""),
            list_of(vec![id.clone(), Value::from("default")]),
        ]),
    );

    let message = connection(vec![], &driver).find(&id).unwrap();

    let message = message.expect("a message");
    assert_eq!(id, field(&message, "id"));
}

#[rstest]
#[case::letters_after_digits("12abc")]
#[case::letters("abc")]
#[case::empty("")]
#[case::float("1.5")]
#[case::leading_space(" 1")]
#[case::null(Value::Null)]
#[case::above_max("9223372036854775808")]
#[case::below_min("-9223372036854775809")]
#[case::far_above_max("10000000000000000000")]
#[case::far_below_min("-10000000000000000000")]
fn testFindReturnsNullForAnInvalidId(#[case] id: impl Into<Value>) {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeQuery", Expect::never());

    assert!(
        connection(vec![], &driver)
            .find(&id.into())
            .unwrap()
            .is_none()
    );
}

#[test]
fn testFindAll() {
    let query_builder = MockQueryBuilder::new();
    let message1 = row(1, "{\"message\":\"Hi\"}");
    let message2 = row(2, "{\"message\":\"Hi again\"}");

    let stmt = MockResult::new();
    stmt.on(
        "fetchAllAssociative",
        Expect::once().returns(list_of(vec![
            Value::Array(message1),
            Value::Array(message2),
        ])),
    );
    let driver = Arc::new(MockDbal::new().query_builder(&query_builder).result(&stmt));
    query_builder.on("getSQL", Expect::any().returns(""));

    let connection = connection(vec![], &driver);
    let doctrine_envelopes = connection.find_all(None).unwrap();

    assert_eq!(Value::Int(1), field(&doctrine_envelopes[0], "id"));
    assert_eq!(
        Value::from("{\"message\":\"Hi\"}"),
        field(&doctrine_envelopes[0], "body")
    );
    assert_eq!(dummy_headers(), field(&doctrine_envelopes[0], "headers"));

    assert_eq!(Value::Int(2), field(&doctrine_envelopes[1], "id"));
    assert_eq!(
        Value::from("{\"message\":\"Hi again\"}"),
        field(&doctrine_envelopes[1], "body")
    );
    assert_eq!(dummy_headers(), field(&doctrine_envelopes[1], "headers"));
}

#[rstest]
#[case::MySQL(
    Arc::new(MySQLPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC LIMIT 1 FOR UPDATE"
)]
#[case::MySQL8(
    Arc::new(MySQL80Platform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC LIMIT 1 FOR UPDATE SKIP LOCKED"
)]
#[case::MariaDB(
    Arc::new(MariaDBPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC LIMIT 1 FOR UPDATE"
)]
#[case::MariaDB106(
    Arc::new(MariaDB1060Platform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC LIMIT 1 FOR UPDATE SKIP LOCKED"
)]
#[case::Postgres(
    Arc::new(PostgreSQLPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC LIMIT 1 FOR UPDATE SKIP LOCKED"
)]
#[case::SQL_Server(
    Arc::new(SQLServerPlatform::new()),
    "SELECT m.* FROM messenger_messages m WITH (UPDLOCK, ROWLOCK, READPAST) WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC OFFSET 0 ROWS FETCH NEXT 1 ROWS ONLY  "
)]
#[case::Oracle(
    Arc::new(OraclePlatform::new()),
    "SELECT w.id AS \"id\", w.body AS \"body\", w.headers AS \"headers\", w.queue_name AS \"queue_name\", w.created_at AS \"created_at\", w.available_at AS \"available_at\", w.delivered_at AS \"delivered_at\" FROM messenger_messages w WHERE w.id IN (SELECT m.id FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY available_at ASC FETCH NEXT 1 ROWS ONLY) FOR UPDATE SKIP LOCKED"
)]
fn testGeneratedSql(#[case] platform: SharedPlatform, #[case] expected_sql: &str) {
    let driver = Arc::new(MockDbal::with_platform(platform));

    let expected = expected_sql.trim().to_owned();
    driver.on("beginTransaction", Expect::once());
    driver.on(
        "executeQuery",
        Expect::once().callback(move |args| {
            assert_eq!(expected, crate::support::string_of(&args[0]).trim());
            Ok(Value::Null)
        }),
    );
    driver.on("commit", Expect::once());

    let connection = connection(vec![], &driver);
    connection.get(1).unwrap();
}

/// `$isSameDatabase` of `configureSchema()`.
fn same_database(
    answer: bool,
) -> impl FnMut(&php2rs_rustfony_doctrine_messenger::transport::connection::ExecuteStatement<'_>) -> bool
{
    move |_| answer
}

#[test]
fn testConfigureSchema() {
    let driver = Arc::new(MockDbal::new());

    let connection = connection(vec![("table_name", Value::from("queue_table"))], &driver);
    let schema = connection
        .configure_schema(empty_schema(), driver.as_ref(), &mut same_database(true))
        .unwrap();
    assert!(schema.has_table("queue_table"));

    // Ensure the covering index for the SELECT query exists
    let table = schema.get_table("queue_table").unwrap();
    let has_covering_index = table
        .get_indexes()
        .values()
        .any(|index| index.get_columns() == ["queue_name", "available_at", "delivered_at", "id"]);
    assert!(
        has_covering_index,
        "Expected covering index on [queue_name, available_at, delivered_at, id] not found"
    );
}

#[test]
fn testSetupRestoresSchemaAssetsFilterWhenSchemaUpdateFails() {
    let driver = Arc::new(MockDbal::new());
    let asset_filter: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_: &str| true);
    driver
        .configuration
        .set_schema_assets_filter(Arc::clone(&asset_filter));
    let exception = runtime_exception("Schema update failed.");
    driver.on(
        "createSchemaManager",
        Expect::any().throws(Arc::clone(&exception)),
    );

    let connection = connection(vec![], &driver);

    let Err(e) = connection.setup() else {
        panic!("An exception should have been thrown.");
    };
    assert!(Arc::ptr_eq(&exception, &e));

    assert!(Arc::ptr_eq(
        &asset_filter,
        &driver.configuration.get_schema_assets_filter()
    ));
}

#[test]
fn testConfigureSchemaDifferentDbalConnection() {
    let driver = Arc::new(MockDbal::new());
    let driver2 = MockDbal::new();

    let connection = connection(vec![], &driver);
    let schema = connection
        .configure_schema(empty_schema(), &driver2, &mut same_database(false))
        .unwrap();
    assert!(!schema.has_table("messenger_messages"));
}

#[test]
fn testConfigureSchemaTableExists() {
    let driver = Arc::new(MockDbal::new());
    let schema = empty_schema()
        .edit()
        .add_table(Table::new("messenger_messages").unwrap())
        .create()
        .unwrap();

    let connection = connection(vec![], &driver);
    let schema = connection
        .configure_schema(schema, driver.as_ref(), &mut same_database(true))
        .unwrap();
    let table = schema.get_table("messenger_messages").unwrap();
    assert!(
        table.get_columns().is_empty(),
        "The table was not overwritten"
    );
}

#[rstest]
#[case::MySQL(
    Arc::new(MySQLPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) LIMIT 50"
)]
#[case::MariaDB(
    Arc::new(MariaDBPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) LIMIT 50"
)]
#[case::SQL_Server(
    Arc::new(SQLServerPlatform::new()),
    "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) ORDER BY (SELECT 0) OFFSET 0 ROWS FETCH NEXT 50 ROWS ONLY"
)]
#[case::Oracle(
    Arc::new(OraclePlatform::new()),
    "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.delivered_at is null OR m.delivered_at < ?) AND (m.available_at <= ?) FETCH NEXT 50 ROWS ONLY"
)]
fn testFindAllSqlGenerated(#[case] platform: SharedPlatform, #[case] expected_sql: &str) {
    let driver = Arc::new(MockDbal::with_platform(platform));

    driver.on(
        "executeQuery",
        Expect::once().with(vec![Value::from(expected_sql)]),
    );

    let connection = connection(vec![], &driver);
    connection.find_all(Some(50)).unwrap();
}

#[test]
fn testConfigureSchemaOracleSequenceNameSuffixed() {
    let driver = Arc::new(MockDbal::with_platform(Arc::new(OraclePlatform::new())));

    // Mock the result returned by executeQuery to be an Oracle version 12.1.0 or higher.
    let result = MockResult::new();
    result.on("fetchOne", Expect::any().returns("12.1.0"));
    let driver = Arc::new(Arc::into_inner(driver).unwrap().result(&result));

    let connection = connection(
        vec![("table_name", Value::from("messenger_messages"))],
        &driver,
    );
    let schema = connection
        .configure_schema(empty_schema(), driver.as_ref(), &mut same_database(true))
        .unwrap();

    let expected_suffix = "_seq";
    let sequences = schema.get_sequences();
    assert_eq!(1, sequences.len());
    let sequence_name = sequences[0].get_object_name().unwrap().to_string();
    assert!(sequence_name.ends_with(expected_suffix));
}

/// `testFindAllInBatchesSqlGenerated()`'s fetches: 100 rows never
/// delivered, 100 whose delivery timed out.
fn batch_rows(ids: std::ops::RangeInclusive<i64>, delivered_at: &Value) -> Value {
    list_of(
        ids.map(|id| {
            Value::Array(map(vec![
                ("id", Value::Int(id)),
                ("body", Value::from("{}")),
                ("headers", Value::from("[]")),
                ("available_at", Value::from("2019-03-15 12:00:00")),
                ("delivered_at", delivered_at.clone()),
            ]))
        })
        .collect(),
    )
}

#[rstest]
#[case::mysql(
    Arc::new(MySQLPlatform::new()),
    [
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
    ],
)]
#[case::mariadb(
    Arc::new(MariaDBPlatform::new()),
    [
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
    ],
)]
#[case::postgresql(
    Arc::new(PostgreSQLPlatform::new()),
    [
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
    ],
)]
#[case::sqlite(
    Arc::new(SQLitePlatform::new()),
    [
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id LIMIT 100",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id LIMIT 100",
    ],
)]
#[case::sql_server(
    Arc::new(SQLServerPlatform::new()),
    [
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
        "SELECT m.* FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id OFFSET 0 ROWS FETCH NEXT 100 ROWS ONLY",
    ],
)]
#[case::oracle(
    Arc::new(OraclePlatform::new()),
    [
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) ORDER BY m.available_at, m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at IS NULL) AND (m.available_at = ?) AND (m.id > ?) ORDER BY m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (NOT (m.delivered_at IS NOT NULL)) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) ORDER BY m.available_at, m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at = ?) AND (m.id > ?) ORDER BY m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at = ?) AND (m.delivered_at > ?) ORDER BY m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
        "SELECT m.id AS \"id\", m.body AS \"body\", m.headers AS \"headers\", m.queue_name AS \"queue_name\", m.created_at AS \"created_at\", m.available_at AS \"available_at\", m.delivered_at AS \"delivered_at\" FROM messenger_messages m WHERE (m.queue_name = ?) AND (m.available_at <= ?) AND (m.id <= ?) AND (m.delivered_at < ?) AND (m.available_at > ?) ORDER BY m.available_at, m.delivered_at, m.id FETCH NEXT 100 ROWS ONLY",
    ],
)]
fn testFindAllInBatchesSqlGenerated(
    #[case] platform: SharedPlatform,
    #[case] expected_sql: [&str; 7],
) {
    let never_delivered = batch_rows(1..=100, &Value::Null);
    let delivery_timed_out = batch_rows(101..=200, &Value::from("2019-03-15 13:00:00"));
    let empty = || list_of(vec![]);
    let mut fetches = vec![
        never_delivered,
        empty(),
        empty(),
        delivery_timed_out,
        empty(),
        empty(),
        empty(),
    ]
    .into_iter();

    let result = MockResult::new();
    result.on("fetchOne", Expect::any().returns(500));
    result.on(
        "fetchAllAssociative",
        Expect::any().callback(move |_| Ok(fetches.next().unwrap())),
    );
    let driver = Arc::new(MockDbal::with_platform(platform).result(&result));

    let statements = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&statements);
    driver.on(
        "executeQuery",
        Expect::any().callback(move |args| {
            let Value::Array(parameters) = &args[1] else {
                unreachable!()
            };
            crate::support::lock(&captured).push((
                crate::support::string_of(&args[0]),
                parameters.values().cloned().collect::<Vec<_>>(),
            ));
            Ok(Value::Null)
        }),
    );

    let connection = connection(vec![], &driver);

    let messages = connection
        .find_all_in_batches()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(200, messages.len());

    let statements = crate::support::lock(&statements);
    assert_eq!(
        "SELECT MAX(m.id) FROM messenger_messages m",
        statements[0].0
    );
    assert_eq!(
        expected_sql.to_vec(),
        statements[1..]
            .iter()
            .map(|(sql, _)| sql.as_str())
            .collect::<Vec<_>>()
    );
    for (_, parameters) in &statements[1..] {
        assert_eq!(Value::Int(500), parameters[2]);
    }
    let available_at = Value::from("2019-03-15 12:00:00");
    let delivered_at = Value::from("2019-03-15 13:00:00");
    assert_eq!(
        [available_at.clone(), Value::Int(100)],
        statements[2].1[3..]
    );
    assert_eq!(std::slice::from_ref(&available_at), &statements[3].1[3..]);
    assert_eq!(
        [available_at.clone(), delivered_at.clone(), Value::Int(200)],
        statements[5].1[4..]
    );
    assert_eq!([available_at.clone(), delivered_at], statements[6].1[4..]);
    assert_eq!([available_at], statements[7].1[4..]);
}

#[test]
fn testCloseIfDisconnectedClosesADeadConnection() {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeQuery", Expect::any().throws(dbal_stub_exception()));
    driver.on("close", Expect::once());

    let connection = connection(vec![], &driver);

    assert!(connection.close_if_disconnected().unwrap());
}

#[test]
fn testCloseIfDisconnectedKeepsAWorkingConnection() {
    let driver = Arc::new(MockDbal::new());
    driver.on("executeQuery", Expect::once());
    driver.on("close", Expect::never());

    let connection = connection(vec![], &driver);

    assert!(!connection.close_if_disconnected().unwrap());
}
