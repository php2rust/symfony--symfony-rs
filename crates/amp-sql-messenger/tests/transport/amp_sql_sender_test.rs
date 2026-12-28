//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\AmpSqlSenderTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/AmpSqlSenderTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::StdClass;
use php2rs_compatibility_tools::value::{Key, Thrown};
use php2rs_rustfony_amp_sql_messenger::sql::{
    SqlConnection, SqlConnectionPool, SqlError, SqliteConfig,
};
use php2rs_rustfony_amp_sql_messenger::transport::backend::SqliteBackend;
use php2rs_rustfony_amp_sql_messenger::transport::connection::Configuration;
use php2rs_rustfony_amp_sql_messenger::transport::{AmpSqlSender, Connection};
use symfony_messenger::Envelope;
use symfony_messenger::exception::{Throwable, downcast};
use symfony_messenger::transport::sender::{BatchSenderInterface, SenderInterface};

use crate::support::{StubSerializer, encoded_body};

const TRANSPORT_EXCEPTION: &str = "Symfony\\Component\\Messenger\\Exception\\TransportException";
const SQL_QUERY_ERROR: &str = "Amp\\Sql\\SqlQueryError";
const SERIALIZED_BODY: &str = "serialized-secret-body";

fn envelope() -> Envelope {
    Envelope::new(Arc::new(StdClass::default()), vec![])
}

fn serializer() -> StubSerializer {
    StubSerializer {
        encode: Box::new(|| Ok(encoded_body(SERIALIZED_BODY.as_bytes()))),
        decode: Box::new(|_| Ok(envelope())),
    }
}

fn failing_serializer() -> StubSerializer {
    StubSerializer {
        encode: Box::new(|| {
            Err(Arc::new(Thrown::new(
                "RuntimeException",
                SERIALIZED_BODY,
                0,
            )))
        }),
        ..serializer()
    }
}

fn sender(
    connection: &SqlConnectionPool,
    auto_setup: bool,
    serializer: StubSerializer,
) -> AmpSqlSender {
    let connection = connection.clone();
    AmpSqlSender::new(
        Arc::new(Connection::new(
            Box::new(move || Ok(Arc::new(connection.clone()))),
            Box::new(SqliteBackend),
            Configuration {
                auto_setup,
                ..Configuration::default()
            },
        )),
        Arc::new(serializer),
    )
}

fn connect() -> SqlConnectionPool {
    SqlConnectionPool::sqlite_connection(&SqliteConfig::new(":memory:").unwrap())
}

fn assert_message_does_not_contain(needle: &str, e: &Throwable) {
    let message = e.message();
    let message = message.to_string_lossy();
    assert!(!message.contains(needle), "{message}");
}

#[test]
fn testDatabaseErrorKeepsSafeDiagnostics() {
    let connection = connect();
    let e = sender(&connection, false, serializer())
        .send(envelope())
        .err()
        .unwrap();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_message_does_not_contain(SERIALIZED_BODY, &e);
    let previous = e.previous().unwrap();
    assert!(previous.is_a(SQL_QUERY_ERROR));
    assert_message_does_not_contain(SERIALIZED_BODY, &previous);
    // the error has no trace; its query has placeholders only
    let encoded = php2rs_compatibility_tools::value::base64::encode(SERIALIZED_BODY.as_bytes());
    assert!(
        !downcast::<SqlError>(&previous)
            .unwrap()
            .get_query()
            .contains(&encoded)
    );
    assert!(previous.previous().is_none());
    connection.close();
}

#[test]
fn testSerializationErrorDoesNotExposeMessageBody() {
    let connection = connect();
    let e = sender(&connection, true, failing_serializer())
        .send(envelope())
        .err()
        .unwrap();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_message_does_not_contain(SERIALIZED_BODY, &e);
    assert!(e.previous().is_none());
    connection.close();
}

#[test]
fn testSendBatchDatabaseErrorKeepsSafeDiagnostics() {
    let connection = connect();
    let e = sender(&connection, false, serializer())
        .send_batch(vec![(Key::Int(0), envelope()), (Key::Int(1), envelope())])
        .err()
        .unwrap();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_eq!(
        "Could not send the messages to AMPHP SQL.",
        e.message().to_string_lossy()
    );
    let previous = e.previous().unwrap();
    assert!(previous.is_a(SQL_QUERY_ERROR));
    assert_message_does_not_contain(SERIALIZED_BODY, &previous);
    let encoded = php2rs_compatibility_tools::value::base64::encode(SERIALIZED_BODY.as_bytes());
    let query = downcast::<SqlError>(&previous).unwrap().get_query();
    assert!(!query.contains(SERIALIZED_BODY));
    assert!(!query.contains(&encoded));
    assert!(previous.previous().is_none());
    connection.close();
}

#[test]
fn testSendBatchSerializationErrorDoesNotExposeMessageBody() {
    let e = sender(&connect(), true, failing_serializer())
        .send_batch(vec![(Key::Int(0), envelope())])
        .err()
        .unwrap();

    assert!(e.is_a(TRANSPORT_EXCEPTION));
    assert_message_does_not_contain(SERIALIZED_BODY, &e);
    assert!(e.previous().is_none());
}
