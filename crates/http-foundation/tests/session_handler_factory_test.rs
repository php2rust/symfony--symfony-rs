//! Session/Storage/Handler/SessionHandlerFactoryTest.php at
//! symfony/http-foundation v8.2.2. Names and assertions are PHPUnit's;
//! each test runs on a thread of its own (PHPUnit: a process of its own),
//! and each data set of `provideConnectionDSN()` is a case. The Redis
//! tests are symfony-cache's (its `session_handler_factory`).
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/SessionHandlerFactoryTest.php

use php2rs_compatibility_tools::value::path::from_path;
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_http_foundation::exception::{Class, Error};
use php2rs_rustfony_http_foundation::php_session::ini_get;
use php2rs_rustfony_http_foundation::session::storage::handler::session_handler_factory::{
    Connection, create_handler,
};
use php2rs_rustfony_http_foundation::session::storage::handler::{
    pdo_session_handler, strict_session_handler,
};
use rstest::rstest;

use crate::native_session::{SavePath, TestResult};

/// `provideConnectionDSN()`: the DSN and the expected save path, `None`
/// for php.ini's.
fn connection_dsn(provided: bool) -> (String, Option<String>) {
    if !provided {
        return ("file://".to_owned(), None);
    }
    let base = String::from_utf8_lossy(&from_path(&SavePath::unique("factory"))).into_owned();
    let path = format!("{base}/session/storage");
    (format!("file://{path}"), Some(path))
}

#[rstest]
#[case::native_file_handler_using_save_path_from_php_ini(false)]
#[case::native_file_handler_using_provided_save_path(true)]
fn testCreateFileHandler(#[case] provided: bool) -> TestResult {
    let ini_save_path = ini_get("save_path").unwrap_or_default();
    let (connection_dsn, expected_path) = connection_dsn(provided);
    let handler = create_handler(Connection::Dsn(connection_dsn), &PhpArray::new())?;

    assert_eq!(strict_session_handler::CLASS, handler.class());
    let expected_path = expected_path.map_or(ini_save_path, Into::into);
    assert_eq!(Some(expected_path), ini_get("save_path"));
    Ok(())
}

#[test]
fn testOptionsOfSqliteDsn() -> TestResult {
    let handler = create_handler(
        Connection::Dsn("sqlite:///sessions.db?db_table=foo&ttl=3600".to_owned()),
        &php_array!["db_table" => "default", "ttl" => 60],
    )?;

    assert_eq!(pdo_session_handler::CLASS, handler.class());
    // the properties of the handler
    let debug = format!("{handler:?}");
    assert!(debug.contains("table: \"foo\""), "{debug}");
    assert!(debug.contains("3600"), "{debug}");
    Ok(())
}

#[test]
fn testCreateHandlerWithUnsupportedDsnDoesNotLeakCredentials() -> TestResult {
    let error = create_handler(
        Connection::Dsn("unsupported://user:s3cr3t@localhost".to_owned()),
        &PhpArray::new(),
    )
    .err()
    .ok_or("An exception should have been thrown.")?;
    let error = error.downcast_ref::<Error>().ok_or("not an Error")?;
    assert_eq!(Class::PhpInvalidArgument, error.class());
    let message = error.message().to_string_lossy();
    assert_eq!("No session handler supports the given DSN.", message);
    assert!(!message.contains("s3cr3t"));
    Ok(())
}
