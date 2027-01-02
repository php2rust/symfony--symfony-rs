//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineIntegrationTest.php.
//!
//! On an in-memory SQLite database (`MESSENGER_DOCTRINE_DSN` names
//! another one).
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineIntegrationTest.php

use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::date_create::date_create;
use php2rs_compatibility_tools::value::datetime::{DateTimeImmutable, TimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_doctrine_messenger::transport::connection::NewMessage;
use php2rs_rustfony_doctrine_messenger::transport::dbal::run;
use php2rs_rustfony_doctrine_messenger::transport::{
    Connection, ConnectionInterface, DbalConnection,
};
use php2rust_doctrine_dbal::ParameterTypes;
use php2rust_doctrine_dbal::schema::AbstractSchemaManager;

use crate::support::{
    ConcurrentSetup, DUMMY_MESSAGE, count_inserts, driver_connection, dummy_headers, execute,
    from_now, json_encode, list_of, map, string_of,
};

type DbalConn = php2rust_doctrine_dbal::Connection;

/// `setUp()`: the DBAL connection and the transport's connection on it.
fn set_up() -> (Arc<DbalConn>, Connection) {
    let driver_connection = driver_connection(None);
    let connection = Connection::new(
        PhpArray::new(),
        Arc::clone(&driver_connection) as Arc<dyn DbalConnection>,
    );
    (driver_connection, connection)
}

fn utc() -> TimeZone {
    TimeZone::identifier("UTC").unwrap()
}

/// `new \DateTimeImmutable($text, new \DateTimeZone('UTC'))`.
fn date(text: &str) -> DateTimeImmutable {
    date_create(text.as_bytes(), Some(utc())).unwrap().unwrap()
}

/// A date of the tests: a relative one, or one `date_create()` reads.
fn date_of(text: &str) -> DateTimeImmutable {
    match text {
        "now" => from_now(0),
        "+1 minute" => from_now(60),
        "now -2 hours" => from_now(-7200),
        _ => date(text),
    }
}

/// `formatDateTime($dateTime)`.
fn format_date_time(driver: &DbalConn, date: &DateTimeImmutable) -> Value {
    let platform = run(driver.get_shared_database_platform()).unwrap();
    Value::from(date.format(&platform.get_date_time_format_string()))
}

fn body_of(rows: &[PhpArray], i: usize) -> Value {
    rows[i].get(&"body".into()).cloned().unwrap_or(Value::Null)
}

fn send_hi(connection: &Connection, body: &str, delay: i64) -> String {
    connection
        .send(&body.into(), &dummy_headers(), delay)
        .unwrap()
}

/// `$this->driverConnection->fetchOne('SELECT delivered_at FROM messenger_messages WHERE id = ?', [$id])`.
fn delivered_at(driver: &DbalConn, id: &Value) -> Option<Value> {
    run(driver.fetch_one(
        "SELECT delivered_at FROM messenger_messages WHERE id = ?",
        &list(vec![id.clone()]),
        &ParameterTypes::new(),
    ))
    .unwrap()
}

fn list(values: Vec<Value>) -> PhpArray {
    let Value::Array(list) = list_of(values) else {
        unreachable!()
    };
    list
}

fn set_delivered_at_2000(driver: &DbalConn, id: &Value) {
    run(driver.execute_statement(
        "UPDATE messenger_messages SET delivered_at = ? WHERE id = ?",
        &list(vec![Value::from("2000-01-01 00:00:00"), id.clone()]),
        &ParameterTypes::new(),
    ))
    .unwrap();
}

#[test]
fn testConnectionSendAndGet() {
    let (_driver, connection) = set_up();
    send_hi(&connection, "{\"message\": \"Hi\"}", 0);
    let encoded = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("{\"message\": \"Hi\"}"), body_of(&encoded, 0));
    assert_eq!(Some(&dummy_headers()), encoded[0].get(&"headers".into()));
}

#[test]
fn testSendRejectsHeadersWithInvalidUtf8() {
    let (_, connection) = set_up();
    connection.setup().unwrap();

    let e = connection
        .send(
            &PhpString::from("{}"),
            &Value::Array(map(vec![
                ("type", Value::from(DUMMY_MESSAGE)),
                ("trace", Value::String(PhpString::from(b"\xFF".to_vec()))),
            ])),
            0,
        )
        .unwrap_err();

    assert!(e.is_a("Symfony\\Component\\Messenger\\Exception\\TransportException"));
    assert!(e.previous().unwrap().is_a("JsonException"));
    assert_eq!(0, connection.get_message_count().unwrap());
}

/// `createConnectionWithConcurrentSetup()`: another process creates the
/// table just before this connection does.
fn create_connection_with_concurrent_setup() -> Connection {
    Connection::new(
        PhpArray::new(),
        Arc::new(ConcurrentSetup(driver_connection(None))),
    )
}

#[test]
fn testSendWhenTheTableIsCreatedConcurrently() {
    let connection = create_connection_with_concurrent_setup();

    connection
        .send(
            &PhpString::from("the body"),
            &Value::Array(map(vec![("my", Value::from("header"))])),
            0,
        )
        .unwrap();

    assert_eq!(1, connection.get_message_count().unwrap());
}

#[test]
fn testGetWhenTheTableIsCreatedConcurrently() {
    let connection = create_connection_with_concurrent_setup();

    assert!(connection.get(1).unwrap().is_none());
}

#[test]
fn testSendThrowsTheCreationErrorWhenTheTableCannotBeCreated() {
    let (driver_connection, connection) = set_up();
    execute(&driver_connection, "PRAGMA query_only = 1");

    let e = connection
        .send(&PhpString::from("the body"), &no_headers(), 0)
        .unwrap_err();

    assert!(
        e.message().to_string().contains("readonly database"),
        "{}",
        e.message()
    );
}

#[test]
fn testKeepaliveRenewsTheLease() {
    let (driver, connection) = set_up();
    send_hi(&connection, "{\"message\": \"Hi\"}", 0);
    let encoded = connection.get(1).unwrap().unwrap();
    let id = encoded[0].get(&"id".into()).cloned().unwrap();
    set_delivered_at_2000(&driver, &id);

    connection.keepalive(&string_of(&id), None).unwrap();

    assert_ne!(
        Some(Value::from("2000-01-01 00:00:00")),
        delivered_at(&driver, &id)
    );
}

#[test]
fn testKeepaliveWhileTheConnectionIsInATransaction() {
    let (driver, connection) = set_up();
    send_hi(&connection, "{\"message\": \"Hi\"}", 0);
    let encoded = connection.get(1).unwrap().unwrap();
    let id = encoded[0].get(&"id".into()).cloned().unwrap();
    set_delivered_at_2000(&driver, &id);

    run(driver.begin_transaction()).unwrap();
    connection.keepalive(&string_of(&id), None).unwrap();
    run(driver.commit()).unwrap();

    assert_ne!(
        Some(Value::from("2000-01-01 00:00:00")),
        delivered_at(&driver, &id)
    );
}

/// `available_at` of the message whose body is `body`.
fn available_at(driver: &DbalConn, body: &str) -> DateTimeImmutable {
    let value = run(driver.fetch_one(
        "SELECT m.available_at FROM messenger_messages m WHERE m.body = ?",
        &list(vec![Value::from(body)]),
        &ParameterTypes::new(),
    ))
    .unwrap()
    .unwrap();
    date(&string_of(&value))
}

#[test]
fn testSendWithDelay() {
    let (driver, connection) = set_up();
    send_hi(&connection, "{\"message\": \"Hi i am delayed\"}", 600_000);

    let available_at = available_at(&driver, "{\"message\": \"Hi i am delayed\"}");

    let now = from_now(60);
    assert!(available_at.timestamp() > now.timestamp());
}

#[test]
fn testSendWithNegativeDelay() {
    let (driver, connection) = set_up();
    send_hi(
        &connection,
        "{\"message\": \"Hi, I am not actually delayed\"}",
        -600_000,
    );

    let available_at = available_at(&driver, "{\"message\": \"Hi, I am not actually delayed\"}");

    let now = from_now(-60);
    assert!(available_at.timestamp() < now.timestamp());
}

/// `$this->driverConnection->insert('messenger_messages', [...])`.
fn insert(driver: &DbalConn, body: &str, available_at: &str, delivered_at: Option<&str>) {
    let mut data = map(vec![
        ("body", Value::from(body)),
        ("headers", Value::from(json_encode(&dummy_headers()))),
        ("queue_name", Value::from("default")),
        (
            "created_at",
            format_date_time(driver, &date("2019-03-15 12:00:00")),
        ),
        (
            "available_at",
            format_date_time(driver, &date_of(available_at)),
        ),
    ]);
    if let Some(delivered_at) = delivered_at {
        data.insert(
            "delivered_at",
            format_date_time(driver, &date_of(delivered_at)),
        );
    }
    run(driver.insert("messenger_messages", &data, &ParameterTypes::new())).unwrap();
}

#[test]
fn testItRetrieveTheFirstAvailableMessage() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    // insert messages
    // one currently handled
    insert(
        &driver,
        "{\"message\": \"Hi handled\"}",
        "2019-03-15 12:00:00",
        Some("now"),
    );
    // one available later
    insert(
        &driver,
        "{\"message\": \"Hi delayed\"}",
        "2019-03-15 13:00:00",
        None,
    );
    // one available
    insert(
        &driver,
        "{\"message\": \"Hi available\"}",
        "2019-03-15 12:30:00",
        None,
    );

    let encoded = connection.get(1).unwrap().unwrap();
    assert_eq!(
        Value::from("{\"message\": \"Hi available\"}"),
        body_of(&encoded, 0)
    );
}

#[test]
fn testItCountMessages() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    // insert messages
    // one currently handled
    insert(
        &driver,
        "{\"message\": \"Hi handled\"}",
        "2019-03-15 12:00:00",
        Some("now"),
    );
    // one available later
    insert(&driver, "{\"message\": \"Hi delayed\"}", "+1 minute", None);
    // one available
    insert(
        &driver,
        "{\"message\": \"Hi available\"}",
        "2019-03-15 12:30:00",
        None,
    );
    // another available
    insert(
        &driver,
        "{\"message\": \"Hi available\"}",
        "2019-03-15 12:30:00",
        None,
    );

    assert_eq!(2, connection.get_message_count().unwrap());
}

#[test]
fn testItRetrieveTheMessageThatIsOlderThanRedeliverTimeout() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    insert(
        &driver,
        "{\"message\": \"Hi requeued\"}",
        "2019-03-15 12:00:00",
        Some("now -2 hours"),
    );
    insert(
        &driver,
        "{\"message\": \"Hi available\"}",
        "2019-03-15 12:30:00",
        None,
    );

    let next = connection.get(1).unwrap().unwrap();
    assert_eq!(
        Value::from("{\"message\": \"Hi requeued\"}"),
        body_of(&next, 0)
    );
    connection
        .reject(&string_of(next[0].get(&"id".into()).unwrap()))
        .unwrap();
}

#[test]
fn testTheTransportIsSetupOnGet() {
    let (driver, connection) = set_up();
    run(driver.execute_statement(
        "CREATE TABLE unrelated (unknown_type_column)",
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap();
    let schema_manager = run(driver.create_schema_manager()).unwrap();
    assert!(!run(schema_manager.tables_exist(&["messenger_messages"])).unwrap());
    assert!(connection.get(1).unwrap().is_none());

    connection
        .send(
            &"the body".into(),
            &Value::Array(map(vec![("my", Value::from("header"))])),
            0,
        )
        .unwrap();
    let envelope = connection.get(1).unwrap().unwrap();
    assert_eq!(Value::from("the body"), body_of(&envelope, 0));
}

/// `listIndexNames()`.
fn list_index_names(driver: &DbalConn) -> Vec<String> {
    let schema_manager = run(driver.create_schema_manager()).unwrap();
    let mut names: Vec<String> = run(schema_manager.list_table_indexes("messenger_messages"))
        .unwrap()
        .iter()
        .map(|(name, _)| name.to_owned())
        .filter(|name| name != "primary")
        .collect();
    names.sort();
    names
}

#[test]
fn testSetupReplacesTheIndexesOfATableCreatedBeforeTheCompositeIndex() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    let composite_index = list_index_names(&driver);
    assert_eq!(1, composite_index.len());

    // bring the table back to the single-column indexes of older versions
    let platform = run(driver.get_shared_database_platform()).unwrap();
    run(driver.execute_statement(
        &platform.get_drop_index_sql(&composite_index[0], "messenger_messages"),
        &PhpArray::new(),
        &ParameterTypes::new(),
    ))
    .unwrap();

    for column in ["queue_name", "available_at", "delivered_at"] {
        run(driver.execute_statement(
            &format!("CREATE INDEX idx_{column} ON messenger_messages ({column})"),
            &PhpArray::new(),
            &ParameterTypes::new(),
        ))
        .unwrap();
    }

    assert_eq!(
        vec!["idx_available_at", "idx_delivered_at", "idx_queue_name"],
        list_index_names(&driver)
    );

    connection.setup().unwrap();

    assert_eq!(composite_index, list_index_names(&driver));
}

/// `[$body, $headers, $delay]` of a batch.
fn new_message(body: impl Into<String>, headers: Value, delay: i64) -> NewMessage {
    NewMessage {
        body: body.into().into(),
        headers,
        delay,
    }
}

fn no_headers() -> Value {
    Value::Array(PhpArray::new())
}

#[test]
fn testDatesAreComputedFromNow() {
    let _clock = php2rs_compatibility_tools::value::clock::mock_at(1_000_000_000.5);
    let (driver, connection) = set_up();

    let id = send_hi(&connection, "{\"message\": \"Hi\"}", 2000);
    connection
        .send_batch(&[(
            Key::Int(0),
            new_message("{\"message\": \"Hi again\"}", dummy_headers(), 2000),
        )])
        .unwrap();

    let dates = crate::support::fetch_first_column(
        &driver,
        "SELECT created_at || ' ' || available_at FROM messenger_messages ORDER BY id",
    );
    assert_eq!(vec!["2001-09-09 01:46:40 2001-09-09 01:46:43"; 2], dates);
    assert!(connection.get(1).unwrap().is_none());

    php2rs_compatibility_tools::value::clock::sleep(3);
    let next = connection.get(1).unwrap().unwrap();
    assert_eq!(id, string_of(next[0].get(&"id".into()).unwrap()));
    let id_value = Value::from(id.as_str());
    assert_eq!(
        Some(Value::from("2001-09-09 01:46:43")),
        delivered_at(&driver, &id_value)
    );

    php2rs_compatibility_tools::value::clock::sleep(10);
    connection.keepalive(&id, None).unwrap();
    assert_eq!(
        Some(Value::from("2001-09-09 01:46:53")),
        delivered_at(&driver, &id_value)
    );
}

/// `insertMessages($bodies, $availableAt, $deliveredAt, $queueName)`.
fn insert_messages(
    driver: &DbalConn,
    bodies: RangeInclusive<i64>,
    available_at: &str,
    delivered_at: Option<&str>,
    queue_name: &str,
) {
    let available_at = format_date_time(driver, &date_of(available_at));
    let delivered_at = delivered_at.map_or(Value::Null, |delivered_at| {
        format_date_time(driver, &date_of(delivered_at))
    });
    for body in bodies {
        let data = map(vec![
            ("body", Value::from(body.to_string())),
            ("headers", Value::from("[]")),
            ("queue_name", Value::from(queue_name)),
            ("created_at", available_at.clone()),
            ("available_at", available_at.clone()),
            ("delivered_at", delivered_at.clone()),
        ]);
        run(driver.insert("messenger_messages", &data, &ParameterTypes::new())).unwrap();
    }
}

fn body(message: &PhpArray) -> i64 {
    string_of(message.get(&"body".into()).unwrap())
        .parse()
        .unwrap()
}

/// `array_column(iterator_to_array($this->connection->findAllInBatches(), false), 'body')`.
fn all_bodies(connection: &Connection) -> Vec<i64> {
    connection
        .find_all_in_batches()
        .map(|message| body(&message.unwrap()))
        .collect()
}

#[test]
fn testFindAllInBatchesListsEachAvailableMessageOnce() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    let insert = |bodies, available_at, delivered_at, queue_name| {
        insert_messages(&driver, bodies, available_at, delivered_at, queue_name);
    };
    insert(1..=1100, "2019-03-15 12:30:00", None, "default");
    insert(1101..=1200, "2019-03-15 12:00:00", None, "default");
    insert(
        1201..=1201,
        "2019-03-15 11:00:00",
        Some("now -2 hours"),
        "default",
    );
    insert(1202..=1202, "2019-03-15 11:00:00", Some("now"), "default");
    insert(1203..=1203, "+1 minute", None, "default");
    insert(1204..=1204, "2019-03-15 11:00:00", None, "other");
    insert(1205..=1210, "2019-03-15 12:45:00", None, "default");

    let expected: Vec<i64> = (1101..=1200)
        .chain(1..=1100)
        .chain(1205..=1210)
        .chain([1201])
        .collect();
    assert_eq!(expected, all_bodies(&connection));
}

#[test]
fn testFindAllInBatchesListsTheTimedOutMessagesByDeliveryDate() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    let insert = |bodies, available_at, delivered_at| {
        insert_messages(&driver, bodies, available_at, delivered_at, "default");
    };
    let available_at = "2019-03-15 12:00:00";
    insert(1..=70, available_at, Some("2019-03-15 13:00:03"));
    insert(71..=220, available_at, Some("2019-03-15 13:00:01"));
    insert(221..=270, available_at, Some("2019-03-15 13:00:02"));
    insert(
        271..=280,
        "2019-03-15 12:00:01",
        Some("2019-03-15 13:00:00"),
    );
    insert(281..=281, "2019-03-15 12:00:30", None);

    let expected: Vec<i64> = std::iter::once(281)
        .chain(71..=220)
        .chain(221..=270)
        .chain(1..=70)
        .chain(271..=280)
        .collect();
    assert_eq!(expected, all_bodies(&connection));
}

#[test]
fn testFindAllInBatchesReadsTheMessagesBatchByBatch() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    insert_messages(&driver, 1..=1100, "2019-03-15 12:00:00", None, "default");

    let mut messages = connection.find_all_in_batches();
    let first = body(&messages.next().unwrap().unwrap());
    assert_eq!(1, first);

    for deleted in ["50", "130"] {
        run(driver.delete(
            "messenger_messages",
            &map(vec![("body", Value::from(deleted))]),
            &ParameterTypes::new(),
        ))
        .unwrap();
    }
    run(driver.update(
        "messenger_messages",
        &map(vec![(
            "delivered_at",
            format_date_time(&driver, &from_now(0)),
        )]),
        &map(vec![("body", Value::from("1050"))]),
        &ParameterTypes::new(),
    ))
    .unwrap();
    insert_messages(&driver, 1101..=1101, "2019-03-15 12:00:00", None, "default");

    let bodies: Vec<i64> = std::iter::once(first)
        .chain(messages.map(|message| body(&message.unwrap())))
        .collect();

    let expected: Vec<i64> = (1..=1100).filter(|id| ![130, 1050].contains(id)).collect();
    assert_eq!(expected, bodies);
}

#[test]
fn testFindAllInBatchesDoesNotListTheMessagesSentDuringTheListing() {
    let (driver, connection) = set_up();
    connection.setup().unwrap();
    let available_at = "2019-03-15 12:00:00";
    insert_messages(&driver, 1..=150, available_at, None, "default");

    let mut bodies = Vec::new();
    for message in connection.find_all_in_batches() {
        let body = body(&message.unwrap());
        bodies.push(body);

        if 300 == bodies.len() {
            break;
        }

        insert_messages(&driver, body..=body, available_at, None, "default");
    }

    assert_eq!((1..=150).collect::<Vec<i64>>(), bodies);
}

/// `createLoggedConnection($statements)`.
fn create_logged_connection() -> (Connection, Arc<Mutex<Vec<String>>>) {
    let statements = Arc::new(Mutex::new(Vec::new()));
    let connection = Connection::new(
        PhpArray::new(),
        driver_connection(Some(&statements)) as Arc<dyn DbalConnection>,
    );
    (connection, statements)
}

#[test]
fn testSendBatch() {
    let (connection, statements) = create_logged_connection();
    connection.setup().unwrap();

    let message = |body: &str, delay| new_message(body, dummy_headers(), delay);
    connection
        .send_batch(&[
            (Key::from("a"), message("{\"message\": \"a\"}", 0)),
            (Key::from("b"), message("{\"message\": \"b\"}", 600_000)),
            (Key::from("c"), message("{\"message\": \"c\"}", 0)),
        ])
        .unwrap();

    assert_eq!(1, count_inserts(&statements));
    assert_eq!(2, connection.get_message_count().unwrap());
    for expected in ["{\"message\": \"a\"}", "{\"message\": \"c\"}"] {
        let next = connection.get(1).unwrap().unwrap();
        assert_eq!(Value::from(expected), body_of(&next, 0));
    }
    assert!(connection.get(1).unwrap().is_none());
}

/// `$bodies` as messages without headers.
fn batch(bodies: impl IntoIterator<Item = String>) -> Vec<(Key, NewMessage)> {
    (0..)
        .map(Key::Int)
        .zip(
            bodies
                .into_iter()
                .map(|body| new_message(body, no_headers(), 0)),
        )
        .collect()
}

#[test]
fn testSendBatchSplitsLargeBatches() {
    let (connection, statements) = create_logged_connection();
    connection.setup().unwrap();

    let messages = batch(
        (0..250)
            .map(|i| format!("{{\"message\": \"{i}\"}}"))
            .chain(["a".repeat(600_000), "b".repeat(600_000)]),
    );
    connection.send_batch(&messages).unwrap();

    assert_eq!(4, count_inserts(&statements));
    assert_eq!(252, connection.get_message_count().unwrap());
}

#[test]
fn testSendBatchSetsUpTheTable() {
    let (_driver, connection) = set_up();
    connection
        .send_batch(&batch(
            ["a", "b"].map(|text| format!("{{\"message\": \"{text}\"}}")),
        ))
        .unwrap();

    assert_eq!(2, connection.get_message_count().unwrap());
}
