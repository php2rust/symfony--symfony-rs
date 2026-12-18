//! Port of Symfony\Component\Messenger\Bridge\Doctrine\Tests\Transport\DoctrineIntegrationTest.php.
//!
//! On an in-memory SQLite database (`MESSENGER_DOCTRINE_DSN` names
//! another one).
//!
//! Upstream: symfony/doctrine-messenger Tests/Transport/DoctrineIntegrationTest.php

use std::sync::Arc;

use php_value::date_create::date_create;
use php_value::datetime::{DateTimeImmutable, TimeZone};
use php_value::{PhpArray, Value};
use php2rust_doctrine_dbal::schema::{AbstractSchemaManager, DefaultSchemaManagerFactory};
use php2rust_doctrine_dbal::tools::DsnParser;
use php2rust_doctrine_dbal::{Configuration, DriverManager, ParameterTypes};
use symfony_doctrine_messenger::transport::dbal::run;
use symfony_doctrine_messenger::transport::{Connection, ConnectionInterface, DbalConnection};

use crate::support::{dummy_headers, json_encode, list_of, map, string_of};

type DbalConn = php2rust_doctrine_dbal::Connection;

/// `setUp()`: the DBAL connection and the transport's connection on it.
fn set_up() -> (Arc<DbalConn>, Connection) {
    let dsn = std::env::var("MESSENGER_DOCTRINE_DSN")
        .unwrap_or_else(|_| "pdo-sqlite://:memory:".to_owned());
    let params = DsnParser::new([("sqlite", "pdo_sqlite")])
        .parse(dsn.as_bytes())
        .unwrap();
    let mut config = Configuration::new();
    config.set_schema_manager_factory(Arc::new(DefaultSchemaManagerFactory));

    let driver_connection = Arc::new(DriverManager::get_connection(params, Some(config)).unwrap());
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

/// `new \DateTimeImmutable('now + <seconds> seconds', new \DateTimeZone('UTC'))`
/// (the relative formats of the tests: `+1 minute`, `now -2 hours`...).
fn from_now(seconds: i64) -> DateTimeImmutable {
    let now = DateTimeImmutable::now(utc());
    DateTimeImmutable::from_timestamp(now.timestamp() + seconds, now.microsecond(), utc())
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
