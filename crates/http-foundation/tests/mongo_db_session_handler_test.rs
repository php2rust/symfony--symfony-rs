//! Session/Storage/Handler/MongoDbSessionHandlerTest.php at
//! symfony/http-foundation v8.2.2. Names and assertions are PHPUnit's;
//! each data set of `provideInvalidOptions()` is a case.
//!
//! The manager is the workspace's `MongoDB` client (`symfony-php-mongodb`);
//! the `MongoDB\Client` mock implements its `ClientInterface` and checks
//! that `getManager()` is called once. The tests need a server at
//! `MONGODB_URI` and skip without one (`setUp()`) or without the
//! variable; they run one at a time, as they share upstream's collection.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/MongoDbSessionHandlerTest.php

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_http_foundation::exception::{Class, Error};
use php2rs_rustfony_http_foundation::php_session::ini_get;
use php2rs_rustfony_http_foundation::session::storage::handler::mongo_db_session_handler::{
    Mongo, MongoDbSessionHandler,
};
use php2rs_rustfony_http_foundation::session::storage::handler::{
    SessionHandlerInterface as _, SessionUpdateTimestampHandlerInterface as _,
};
use rstest::rstest;
use symfony_php_mongodb::{Bson, BulkWrite, ClientInterface, Document, Manager, WriteConcern};

use crate::native_session::TestResult;

const DABASE_NAME: &str = "sf-test";
const COLLECTION_NAME: &str = "session-test";

/// The test case: `$this->manager`, `$this->options` and
/// `$this->storage`; `tearDown()` when it is dropped.
struct Case {
    _guard: MutexGuard<'static, ()>,
    manager: Arc<Manager>,
    options: PhpArray,
    storage: MongoDbSessionHandler,
}

/// `setUp()`: `None` (the test skips) without a server.
fn set_up() -> Result<Option<Case>, Box<dyn std::error::Error>> {
    static GUARD: Mutex<()> = Mutex::new(());
    let uri = std::env::var("MONGODB_URI").unwrap_or_default();
    if uri.is_empty() {
        eprintln!("skipped: MONGODB_URI is not set");
        return Ok(None);
    }
    let guard = GUARD.lock().unwrap_or_else(PoisonError::into_inner);
    let manager = Arc::new(Manager::new(&uri));
    if let Err(e) = manager.execute_command(DABASE_NAME, Document::new().with("ping", 1))
        && e.class == "ConnectionTimeoutException"
    {
        eprintln!("skipped: MongoDB Server \"{uri}\" not running: {e}");
        return Ok(None);
    }
    let mut options = PhpArray::new();
    options.insert("id_field", Value::string("_id"));
    options.insert("data_field", Value::string("data"));
    options.insert("time_field", Value::string("time"));
    options.insert("expiry_field", Value::string("expires_at"));
    options.insert("database", Value::string(DABASE_NAME));
    options.insert("collection", Value::string(COLLECTION_NAME));
    let storage = MongoDbSessionHandler::new(Mongo::Manager(Arc::clone(&manager)), &options)?;
    Ok(Some(Case {
        _guard: guard,
        manager,
        options,
        storage,
    }))
}

impl Drop for Case {
    /// `tearDown()`: drops the collection; the server may return a
    /// `NamespaceNotFound` error (26) if the collection does not exist.
    fn drop(&mut self) {
        if let Err(e) = self
            .manager
            .execute_command(DABASE_NAME, Document::new().with("drop", COLLECTION_NAME))
            && e.code != 26
            && !std::thread::panicking()
        {
            panic!("{e}");
        }
    }
}

impl Case {
    /// `getSessions()`.
    fn get_sessions(&self) -> Result<Vec<Document>, Box<dyn std::error::Error>> {
        self.manager
            .execute_query(
                &format!("{DABASE_NAME}.{COLLECTION_NAME}"),
                Document::new(),
                None,
                None,
            )
            .map_err(Into::into)
    }

    /// `insertSession($sessionId, $data, $timeDiff)`.
    fn insert_session(
        &self,
        session_id: &str,
        data: &str,
        time_diff: i64,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let time = time() + time_diff;
        let mut write = BulkWrite::new();
        write.insert(
            Document::new()
                .with("_id", session_id)
                .with("data", Bson::Binary(0, data.as_bytes().to_vec()))
                .with("time", Bson::DateTime(time * 1000))
                .with(
                    "expires_at",
                    Bson::DateTime((time + gc_maxlifetime()) * 1000),
                ),
        );
        self.manager.execute_bulk_write(
            &format!("{DABASE_NAME}.{COLLECTION_NAME}"),
            &write,
            WriteConcern::Default,
        )?;
        Ok(())
    }
}

/// `(int) \ini_get('session.gc_maxlifetime')`.
fn gc_maxlifetime() -> i64 {
    php2rs_compatibility_tools::value::numeric::int_cast(&Value::String(
        ini_get("gc_maxlifetime").unwrap_or_default(),
    ))
}

/// `$sessions[$i]->$field`.
fn field<'a>(session: &'a Document, name: &str) -> &'a Bson {
    session.get(name).unwrap_or(&Bson::Null)
}

/// `round((string) $utcDateTime / 1000)`.
const fn round_seconds(milliseconds: i64) -> i64 {
    (milliseconds + 500).div_euclid(1000)
}

/// `$sessions[$i]->data->getData()`.
fn data(session: &Document) -> &[u8] {
    match field(session, "data") {
        Bson::Binary(_, data) => data,
        other => panic!("not a Binary: {other:?}"),
    }
}

/// The `MongoDB\Client` mock: `getManager()` is expected once.
#[derive(Debug)]
struct ClientMock {
    manager: Arc<Manager>,
    calls: AtomicUsize,
}

impl ClientInterface for ClientMock {
    fn get_manager(&self) -> Arc<Manager> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Arc::clone(&self.manager)
    }
}

#[test]
fn testCreateFromClient() -> TestResult {
    let Some(mut case) = set_up()? else {
        return Ok(());
    };
    let client = Arc::new(ClientMock {
        manager: Arc::clone(&case.manager),
        calls: AtomicUsize::new(0),
    });

    case.storage = MongoDbSessionHandler::new(Mongo::Client(client.clone()), &case.options)?;
    case.storage.write(b"foo", b"bar")?;

    assert_eq!(1, case.get_sessions()?.len());
    assert_eq!(1, client.calls.load(Ordering::SeqCst));
    Ok(())
}

#[rstest]
#[case::empty(&[])]
#[case::collection_missing(&[("database", "foo")])]
#[case::database_missing(&[("collection", "foo")])]
fn testConstructorShouldThrowExceptionForMissingOptions(
    #[case] given: &[(&str, &str)],
) -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    let mut options = PhpArray::new();
    for (name, value) in given {
        options.insert(*name, Value::string(*value));
    }

    let result = MongoDbSessionHandler::new(Mongo::Manager(Arc::clone(&case.manager)), &options);

    let error = result.err().ok_or("no exception")?;
    let error = error.downcast_ref::<Error>().ok_or("not an Error")?;
    assert_eq!(Class::PhpInvalidArgument, error.class());
    Ok(())
}

#[test]
fn testOpenMethodAlwaysReturnTrue() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    assert!(
        case.storage.open(b"test", b"test")?,
        "The \"open\" method should always return true"
    );
    Ok(())
}

#[test]
fn testCloseMethodAlwaysReturnTrue() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    assert!(
        case.storage.close()?,
        "The \"close\" method should always return true"
    );
    Ok(())
}

#[test]
fn testRead() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", 0)?;
    assert_eq!(Some("bar".into()), case.storage.read(b"foo")?);
    Ok(())
}

#[test]
fn testReadNotFound() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", 0)?;
    assert_eq!(Some("".into()), case.storage.read(b"foobar")?);
    Ok(())
}

#[test]
fn testReadExpired() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", -100_000)?;
    assert_eq!(Some("".into()), case.storage.read(b"foo")?);
    Ok(())
}

#[test]
fn testWrite() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    let expected_time = time();
    let expected_expiry = expected_time + gc_maxlifetime();
    assert!(case.storage.write(b"foo", b"bar")?);

    let sessions = case.get_sessions()?;
    assert_eq!(1, sessions.len());
    assert_eq!(&Bson::from("foo"), field(&sessions[0], "_id"));
    assert!(matches!(field(&sessions[0], "data"), Bson::Binary(..)));
    assert_eq!(b"bar", data(&sessions[0]));
    let Bson::DateTime(time) = *field(&sessions[0], "time") else {
        panic!("time is not a UTCDateTime");
    };
    assert!(round_seconds(time) >= expected_time);
    let Bson::DateTime(expires_at) = *field(&sessions[0], "expires_at") else {
        panic!("expires_at is not a UTCDateTime");
    };
    assert!(round_seconds(expires_at) >= expected_expiry);
    Ok(())
}

#[test]
fn testReplaceSessionData() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.storage.write(b"foo", b"bar")?;
    case.storage.write(b"baz", b"qux")?;
    case.storage.write(b"foo", b"foobar")?;

    let sessions = case.get_sessions()?;
    assert_eq!(2, sessions.len());
    assert_eq!(b"foobar", data(&sessions[0]));
    Ok(())
}

#[test]
fn testWriteDoesNotRecreateSessionThatWasRead() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", 0)?;
    assert_eq!(Some("bar".into()), case.storage.read(b"foo")?);

    let manager = Mongo::Manager(Arc::clone(&case.manager));
    MongoDbSessionHandler::new(manager, &case.options)?.destroy(b"foo")?;

    assert!(case.storage.write(b"foo", b"baz")?);
    assert_eq!(0, case.get_sessions()?.len());
    Ok(())
}

#[test]
fn testDestroy() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.storage.write(b"foo", b"bar")?;
    case.storage.write(b"baz", b"qux")?;

    case.storage.open(b"test", b"test")?;

    assert!(case.storage.destroy(b"foo")?);

    let sessions = case.get_sessions()?;
    assert_eq!(1, sessions.len());
    assert_eq!(&Bson::from("baz"), field(&sessions[0], "_id"));
    Ok(())
}

#[test]
fn testUpdateTimestampWithEmptyDataDoesNotReviveExpiredSession() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", -100_000)?;

    case.storage.open(b"test", b"test")?;
    assert_eq!(Some("".into()), case.storage.read(b"foo")?);

    assert!(case.storage.update_timestamp(b"foo", b"")?);
    assert_eq!(Some("".into()), case.storage.read(b"foo")?);
    Ok(())
}

#[test]
fn testGc() -> TestResult {
    let Some(case) = set_up()? else {
        return Ok(());
    };
    case.insert_session("foo", "bar", -100_000)?;
    case.insert_session("bar", "bar", -100_000)?;
    case.insert_session("qux", "bar", -300)?;
    case.insert_session("baz", "bar", 0)?;

    assert_eq!(Some(2), case.storage.gc(1)?);
    assert_eq!(2, case.get_sessions()?.len());
    Ok(())
}
