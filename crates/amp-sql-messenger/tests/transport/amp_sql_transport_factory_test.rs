//! Port of Symfony\Component\Messenger\Bridge\AmpSql\Tests\Transport\AmpSqlTransportFactoryTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/amp-sql-messenger Tests/Transport/AmpSqlTransportFactoryTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_amp_sql_messenger::transport::AmpSqlTransportFactory;
use rstest::rstest;
use symfony_messenger::exception::Throwable;
use symfony_messenger::transport::receiver::MessageCountAwareInterface;
use symfony_messenger::transport::sender::SenderInterface;
use symfony_messenger::transport::{
    CloseableTransportInterface, SetupableTransportInterface, TransportFactoryInterface,
};

use crate::support::{DatabaseFile, dummy, php_serializer};

const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Messenger\\Exception\\InvalidArgumentException";

fn rejected(dsn: &str, options: &PhpArray) -> Throwable {
    let e = AmpSqlTransportFactory::create(dsn, options, php_serializer())
        .err()
        .expect("Expected the DSN to be rejected.");
    assert!(e.is_a(INVALID_ARGUMENT_EXCEPTION));
    e
}

fn message(e: &Throwable) -> String {
    e.message().to_string_lossy().into_owned()
}

#[test]
fn testSupports() {
    let factory = AmpSqlTransportFactory;
    let options = PhpArray::new();

    assert!(factory.supports("amp-sqlite:///tmp/messages.db", &options));
    assert!(factory.supports("amp-mysql://localhost/app", &options));
    assert!(factory.supports("amp-postgres://localhost/app", &options));
    assert!(!factory.supports("doctrine://default", &options));
}

#[test]
fn testCredentialsAreNotExposedByInvalidDsnError() {
    let e = rejected(
        "amp-sqlite://user:secret@localhost/messages.db",
        &PhpArray::new(),
    );

    assert!(!message(&e).contains("user"));
    assert!(!message(&e).contains("secret"));
}

/// An error has no trace: its previous exceptions are checked.
#[rstest]
#[case::configuration_error("amp-mysql://user:secret@localhost/app?unknown=1")]
#[case::driver_configuration_error("amp-postgres://user:secret@localhost/app?sslmode=wrong")]
fn testCredentialsAreNotExposedByInvalidDsnTrace(#[case] dsn: &str) {
    let e = rejected(dsn, &PhpArray::new());

    assert!(!message(&e).contains("secret"));
    assert!(e.previous().is_none());
}

#[test]
fn testCreatesTransportForRelativePath() {
    let transport = AmpSqlTransportFactory::create(
        "amp-sqlite://var/messages.db",
        &PhpArray::new(),
        php_serializer(),
    )
    .unwrap();
    transport.close().unwrap();
}

#[test]
fn testCreatesTransportForAbsolutePath() {
    let database = DatabaseFile::new();
    let transport =
        AmpSqlTransportFactory::create(&database.dsn(), &PhpArray::new(), php_serializer())
            .unwrap();

    transport.setup().unwrap();
    assert!(database.path().exists());
    transport.close().unwrap();
}

#[rstest]
#[case::without_tls("amp-mysql://user:pass@localhost/app")]
#[case::with_tls("amp-mysql://user:pass@localhost/app?tls_ca=/path/to/ca.pem")]
fn testMysqlConnectionsDisableNagleAlgorithm(#[case] dsn: &str) {
    let config = AmpSqlTransportFactory::mysql_config(dsn, &PhpArray::new()).unwrap();

    assert!(config.get_connect_context().has_tcp_no_delay());
}

#[test]
fn testTheTransportCanBeUsedAgainAfterBeingClosed() {
    let database = DatabaseFile::new();
    let transport =
        AmpSqlTransportFactory::create(&database.dsn(), &PhpArray::new(), php_serializer())
            .unwrap();

    transport.send(dummy("first", vec![])).unwrap();
    transport.close().unwrap();
    transport.send(dummy("second", vec![])).unwrap();

    assert_eq!(2, transport.get_message_count().unwrap());
    transport.close().unwrap();
}

#[cfg(feature = "postgres")]
#[test]
fn testPreservesPreviousExceptionWhenDsnIsInvalid() {
    let e = rejected(
        "amp-postgres://localhost/app?sslmode=wrong",
        &PhpArray::new(),
    );

    assert_eq!("The given AMPHP SQL Messenger DSN is invalid.", message(&e));
    assert!(message(&e.previous().unwrap()).contains("Invalid SSL mode"));
}

#[rstest]
#[case::missing_path("amp-sqlite://", None, "must contain a file database path")]
#[case::memory_database("amp-sqlite:///:memory:", None, "must contain a file database path")]
#[case::credentials(
    "amp-sqlite://user:secret@localhost/messages.db",
    None,
    "DSN is invalid"
)]
#[case::unknown_option("amp-sqlite://messages.db", Some(("unknown", Value::Bool(true))), "Unknown option found")]
#[case::invalid_table("amp-sqlite://messages.db", Some(("table_name", Value::from("messages; DROP TABLE messages"))), "valid unquoted SQL identifier")]
#[case::negative_timeout("amp-sqlite://messages.db", Some(("busy_timeout", Value::Int(-1))), "non-negative integer")]
#[cfg_attr(
    feature = "mysql",
    case::mysql_missing_database("amp-mysql://localhost", None, "must contain a database name")
)]
#[cfg_attr(
    feature = "postgres",
    case::postgres_missing_database(
        "amp-postgres://localhost",
        None,
        "must contain a database name"
    )
)]
#[cfg_attr(
    feature = "postgres",
    case::postgres_invalid_ssl_mode(
        "amp-postgres://localhost/app?sslmode=wrong",
        None,
        "DSN is invalid"
    )
)]
#[cfg_attr(
    feature = "mysql",
    case::mysql_key_without_certificate(
        "amp-mysql://localhost/app?tls_key=/tmp/key.pem",
        None,
        "requires \"tls_cert\""
    )
)]
fn testRejectsInvalidDsn(
    #[case] dsn: &str,
    #[case] option: Option<(&str, Value)>,
    #[case] expected: &str,
) {
    let e = rejected(dsn, &option.into_iter().collect());

    assert!(message(&e).contains(expected), "{}", message(&e));
}

/// Without the driver of a server, the message of a missing package.
#[cfg(not(all(feature = "mysql", feature = "postgres")))]
#[test]
fn a_missing_driver_is_told() {
    for (missing, dsn, package) in [
        (
            !cfg!(feature = "mysql"),
            "amp-mysql://localhost/app",
            "amphp/mysql",
        ),
        (
            !cfg!(feature = "postgres"),
            "amp-postgres://localhost/app",
            "amphp/postgres",
        ),
    ] {
        if missing {
            let e = rejected(dsn, &PhpArray::new());
            assert!(message(&e).contains(package), "{}", message(&e));
        }
    }
}
