//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\AmpSqlDatabaseIntegrationTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/AmpSqlDatabaseIntegrationTest.php

use std::collections::HashSet;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_amp_sql_messenger::sql::{
    PostgresConfig, SqlConnection, SqlConnectionPool, SqlExecutor, rows_of,
};
use php2rs_rustfony_amp_sql_messenger::transport::backend::{BackendInterface, PostgresBackend};
use php2rs_rustfony_amp_sql_messenger::transport::{AmpSqlTransport, AmpSqlTransportFactory};
use rstest::rstest;
use symfony_messenger::transport::CloseableTransportInterface;
use symfony_messenger::transport::receiver::{MessageCountAwareInterface, ReceiverInterface};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};

use crate::support::{dummy, message_id, message_values, php_serializer, random_hex, range};

/// These tests run one at a time, as PHPUnit does: they create the same
/// table, which `PostgreSQL` refuses at the same time.
static SERVERS: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    SERVERS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn options() -> PhpArray {
    [
        (
            "queue_name",
            Value::from(format!("test_{}", random_hex(6)).as_str()),
        ),
        ("table_name", Value::from("messenger_amp_test")),
    ]
    .into_iter()
    .collect()
}

fn create_transport(dsn: &str, options: &PhpArray) -> AmpSqlTransport {
    AmpSqlTransportFactory::create(dsn, options, php_serializer()).unwrap()
}

#[rstest]
#[case::mysql(
    "AMP_SQL_MYSQL_DSN",
    "amp-mysql://root:password@127.0.0.1:3306/messenger"
)]
#[case::postgre_sql(
    "AMP_SQL_POSTGRES_DSN",
    "amp-postgres://postgres:password@127.0.0.1:5432/postgres"
)]
fn testConcurrentConsumersDoNotClaimTheSameMessages(
    #[case] dsn_environment_variable: &str,
    #[case] default_dsn: &str,
) {
    let _servers = one_at_a_time();
    let Some(dsn) = get_available_dsn(dsn_environment_variable, default_dsn) else {
        return;
    };
    let options = options();
    let sender = create_transport(&dsn, &options);
    let first_consumer = create_transport(&dsn, &options);
    let second_consumer = create_transport(&dsn, &options);

    for value in range(1..=10) {
        sender.send(dummy(&value, vec![])).unwrap();
    }

    let messages = std::thread::scope(|scope| {
        let first = scope.spawn(|| first_consumer.get(Some(10)).unwrap());
        let second = scope.spawn(|| second_consumer.get(Some(10)).unwrap());
        let mut messages = first.join().unwrap();
        messages.extend(second.join().unwrap());
        messages
    });
    let ids: HashSet<String> = messages
        .iter()
        .map(|envelope| format!("{:?}", message_id(envelope)))
        .collect();

    assert_eq!(10, messages.len());
    assert_eq!(10, ids.len());
    for message in &messages {
        sender.ack(message).unwrap();
    }
    sender.close().unwrap();
    first_consumer.close().unwrap();
    second_consumer.close().unwrap();
}

#[rstest]
#[case::mysql(
    "AMP_SQL_MYSQL_DSN",
    "amp-mysql://root:password@127.0.0.1:3306/messenger"
)]
#[case::postgre_sql(
    "AMP_SQL_POSTGRES_DSN",
    "amp-postgres://postgres:password@127.0.0.1:5432/postgres"
)]
fn testSendBatch(#[case] dsn_environment_variable: &str, #[case] default_dsn: &str) {
    let _servers = one_at_a_time();
    let Some(dsn) = get_available_dsn(dsn_environment_variable, default_dsn) else {
        return;
    };
    let transport = create_transport(&dsn, &options());

    let keys: Vec<Key> = (1..=150)
        .map(|number| Key::from(format!("m{number}").as_str()))
        .collect();
    let envelopes = keys
        .iter()
        .cloned()
        .zip(range(1..=150).iter().map(|value| dummy(value, vec![])))
        .collect();

    let sent = transport.send_batch(envelopes).unwrap();
    assert_eq!(
        keys,
        sent.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>()
    );
    assert_eq!(150, transport.get_message_count().unwrap());
    let ids: Vec<_> = sent.iter().map(|(_, sent)| message_id(sent)).collect();

    let received = transport.get(Some(150)).unwrap();
    assert_eq!(range(1..=150), message_values(&received));

    if dsn.starts_with("amp-postgres:") {
        assert_eq!(ids, received.iter().map(message_id).collect::<Vec<_>>());
    } else {
        assert_eq!(vec![None; 150], ids);
    }

    for message in &received {
        transport.ack(message).unwrap();
    }
    transport.close().unwrap();
}

#[test]
fn testPostgresUsesTheIndexToSkipTheDelayedMessages() {
    let _servers = one_at_a_time();
    let Some(dsn) = get_available_dsn(
        "AMP_SQL_POSTGRES_DSN",
        "amp-postgres://postgres:password@127.0.0.1:5432/postgres",
    ) else {
        return;
    };
    let dsn = parse_url(dsn.as_bytes()).unwrap();
    let text = |bytes: Option<Vec<u8>>| bytes.map(|bytes| String::from_utf8(bytes).unwrap());
    let config = PostgresConfig::new(
        text(dsn.host).unwrap(),
        dsn.port.unwrap_or(PostgresConfig::DEFAULT_PORT),
        text(dsn.user),
        text(dsn.pass),
        text(dsn.path).unwrap()[1..].to_owned(),
        None,
    )
    .unwrap();
    // one connection, as `connect()` gives
    let connection = SqlConnectionPool::postgres(&config, 1, 60);
    let backend = PostgresBackend;

    backend.setup(&connection, "messenger_amp_test").unwrap();
    connection.query("SET enable_seqscan = off").unwrap();
    let plan = connection
        .query(&format!(
            "EXPLAIN SELECT id FROM messenger_amp_test WHERE queue_name = 'test' AND available_at <= {}",
            backend.get_now_expression()
        ))
        .unwrap();

    let plan: Vec<String> = rows_of(plan)
        .unwrap()
        .iter()
        .map(|row| {
            let Some(Value::String(line)) = row.get(&Key::from("QUERY PLAN")) else {
                panic!("{row:?}")
            };
            line.to_string_lossy().into_owned()
        })
        .collect();
    assert!(
        plan.iter().any(|line| line
            .split_once("Index Cond: ")
            .is_some_and(|(_, condition)| condition.contains("available_at <="))),
        "{plan:?}"
    );
    connection.close();
}

/// `getAvailableDsn($dsnEnvironmentVariable, $defaultDsn)`: `None` skips the
/// test, which only a DSN of the environment requires.
fn get_available_dsn(dsn_environment_variable: &str, default_dsn: &str) -> Option<String> {
    let dsn = std::env::var(dsn_environment_variable).ok();
    let required = dsn.is_some();
    let dsn = dsn
        .filter(|dsn| !dsn.is_empty())
        .unwrap_or_else(|| default_dsn.to_owned());
    let parts = parse_url(dsn.as_bytes()).expect("The database DSN is invalid.");
    let host = String::from_utf8(parts.host.expect("The database DSN is invalid.")).unwrap();
    let scheme = String::from_utf8(parts.scheme.unwrap()).unwrap();
    let port = parts
        .port
        .unwrap_or(if scheme == "amp-mysql" { 3306 } else { 5432 });

    let address = (host.trim_matches(['[', ']']), u16::try_from(port).unwrap())
        .to_socket_addrs()
        .unwrap()
        .next()
        .unwrap();
    if let Err(e) = TcpStream::connect_timeout(&address, Duration::from_millis(100)) {
        assert!(!required, "{scheme} is not available: {e}.");
        eprintln!("skipped: {scheme} is not available: {e}.");
        return None;
    }

    Some(dsn)
}
