//! MemcachedSessionHandlerTest.php at symfony/http-foundation v8.1.15.
//! Names and assertions are PHPUnit's. The `\Memcached` mock implements
//! the handler's `MemcachedInterface`: it records the calls and gives the
//! configured answers (`expects($this->once())`, `never()`, `with()`);
//! a stub answers as PHPUnit's stubs do (`null`, `false`, `0`).
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/MemcachedSessionHandlerTest.php

use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::php_memcached::{RES_CONNECTION_FAILURE, RES_NOTFOUND, RES_NOTSTORED};
use php2rs_rustfony_cache::session::memcached_session_handler::{
    MemcachedInterface, MemcachedSessionHandler,
};
use rstest::rstest;
use symfony_http_foundation::exception::{Class, Error};
use symfony_http_foundation::session::storage::handler::{
    SessionHandlerInterface as _, SessionUpdateTimestampHandlerInterface as _,
};

const PREFIX: &str = "prefix_";
const TTL: i64 = 1000;

/// `get()`'s answer.
#[derive(Debug, Clone, Default)]
enum Get {
    /// A stub's `null`.
    #[default]
    Null,
    /// `false`.
    False,
    /// A string.
    Data(&'static str),
}

/// A call: the key, the value and the expiration.
type Call = (Vec<u8>, Option<Vec<u8>>, Option<i64>);

/// The `\Memcached` mock: the answers, and the calls it got.
#[derive(Debug, Default)]
struct MemcachedMock {
    get: Get,
    result_code: i64,
    /// `replace()`'s answer.
    replaced: bool,
    calls: Mutex<Vec<(String, Call)>>,
}

impl MemcachedMock {
    fn record(&self, method: &str, key: &[u8], value: Option<&Value>, expiration: Option<i64>) {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((
                method.to_owned(),
                (
                    key.to_vec(),
                    value.map(|v| v.to_php_string().unwrap_or_default().as_bytes().to_vec()),
                    expiration,
                ),
            ));
    }

    /// The calls of a method.
    fn calls(&self, method: &str) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|call| call.0 == method)
            .map(|call| call.1.clone())
            .collect()
    }
}

impl MemcachedInterface for MemcachedMock {
    fn get(&self, key: &[u8]) -> Option<Value> {
        self.record("get", key, None, None);
        match self.get {
            Get::Null => Some(Value::Null),
            Get::False => None,
            Get::Data(data) => Some(Value::from(data)),
        }
    }

    fn get_result_code(&self) -> i64 {
        self.result_code
    }

    fn set(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.record("set", key, Some(value), Some(expiration));
        true
    }

    fn replace(&self, key: &[u8], value: &Value, expiration: i64) -> bool {
        self.record("replace", key, Some(value), Some(expiration));
        self.replaced
    }

    fn touch(&self, key: &[u8], expiration: i64) -> bool {
        self.record("touch", key, None, Some(expiration));
        true
    }

    fn delete(&self, key: &[u8]) -> bool {
        self.record("delete", key, None, None);
        true
    }

    fn quit(&self) -> bool {
        self.record("quit", b"", None, None);
        true
    }
}

/// `['prefix' => self::PREFIX, 'expiretime' => $expiretime]`.
fn options(expiretime: i64) -> PhpArray {
    let mut options = PhpArray::new();
    options.insert("prefix", Value::from(PREFIX));
    options.insert("expiretime", Value::Int(expiretime));
    options
}

/// `getSessionHandler($memcached)`.
fn get_session_handler(memcached: &Arc<MemcachedMock>) -> MemcachedSessionHandler {
    MemcachedSessionHandler::new(memcached.clone(), &options(TTL)).unwrap()
}

fn key(id: &str) -> Vec<u8> {
    format!("{PREFIX}{id}").into_bytes()
}

/// `$this->equalTo($expected, 2)`.
#[track_caller]
fn assert_delta(expected: i64, actual: Option<i64>) {
    let actual = actual.expect("an expiration");
    assert!((expected - actual).abs() <= 2, "{expected} != {actual}");
}

#[test]
fn testOpenSession() {
    let memcached = Arc::new(MemcachedMock::default());
    assert!(get_session_handler(&memcached).open(b"", b"").unwrap());
}

#[test]
fn testCloseSession() {
    let memcached = Arc::new(MemcachedMock::default());

    assert!(get_session_handler(&memcached).close().unwrap());
    assert_eq!(1, memcached.calls("quit").len());
}

#[test]
fn testReadSession() {
    let memcached = Arc::new(MemcachedMock::default());

    assert_eq!(
        Some("".into()),
        get_session_handler(&memcached).read(b"id").unwrap()
    );
    assert_eq!(vec![(key("id"), None, None)], memcached.calls("get"));
}

#[test]
fn testReadMissingSession() {
    let memcached = Arc::new(MemcachedMock {
        get: Get::False,
        result_code: RES_NOTFOUND,
        ..MemcachedMock::default()
    });

    assert_eq!(
        Some("".into()),
        get_session_handler(&memcached).read(b"id").unwrap()
    );
    assert_eq!(vec![(key("id"), None, None)], memcached.calls("get"));
}

#[test]
fn testReadSessionFailure() {
    let memcached = Arc::new(MemcachedMock {
        get: Get::False,
        result_code: RES_CONNECTION_FAILURE,
        ..MemcachedMock::default()
    });

    assert_eq!(None, get_session_handler(&memcached).read(b"id").unwrap());
    assert_eq!(vec![(key("id"), None, None)], memcached.calls("get"));
}

#[test]
fn testWriteSession() {
    let memcached = Arc::new(MemcachedMock::default());

    assert!(
        get_session_handler(&memcached)
            .write(b"id", b"data")
            .unwrap()
    );
    let calls = memcached.calls("set");
    assert_eq!(1, calls.len());
    assert_eq!(key("id"), calls[0].0);
    assert_eq!(Some(b"data".to_vec()), calls[0].1);
    assert_delta(TTL, calls[0].2);
}

#[test]
fn testWriteSessionThatWasRead() {
    let memcached = Arc::new(MemcachedMock {
        get: Get::Data("data"),
        replaced: true,
        ..MemcachedMock::default()
    });

    let storage = get_session_handler(&memcached);

    assert_eq!(Some("data".into()), storage.read(b"id").unwrap());
    assert!(storage.write(b"id", b"new data").unwrap());

    assert_eq!(Vec::<Call>::new(), memcached.calls("set"));
    let calls = memcached.calls("replace");
    assert_eq!(1, calls.len());
    assert_eq!(key("id"), calls[0].0);
    assert_eq!(Some(b"new data".to_vec()), calls[0].1);
    assert_delta(TTL, calls[0].2);
}

#[test]
fn testWriteDoesNotRecreateSessionDestroyedSinceRead() {
    let memcached = Arc::new(MemcachedMock {
        get: Get::Data("data"),
        replaced: false,
        result_code: RES_NOTSTORED,
        ..MemcachedMock::default()
    });

    let storage = get_session_handler(&memcached);

    assert_eq!(Some("data".into()), storage.read(b"id").unwrap());
    assert!(storage.write(b"id", b"new data").unwrap());

    assert_eq!(Vec::<Call>::new(), memcached.calls("set"));
    assert_eq!(1, memcached.calls("replace").len());
}

#[test]
fn testWriteSessionWithTtlEndingAfter2038() {
    let memcached = Arc::new(MemcachedMock::default());
    let session_handler =
        MemcachedSessionHandler::new(memcached.clone(), &options(100 * 365 * 86400)).unwrap();

    assert!(session_handler.write(b"id", b"data").unwrap());
    let calls = memcached.calls("set");
    assert_eq!(
        vec![(key("id"), Some(b"data".to_vec()), Some(2_147_483_647))],
        calls
    );
}

#[test]
fn testWriteSessionWithLargeTTL() {
    let memcached = Arc::new(MemcachedMock::default());
    let session_handler =
        MemcachedSessionHandler::new(memcached.clone(), &options(TTL + 60 * 60 * 24 * 30)).unwrap();

    assert!(session_handler.write(b"id", b"data").unwrap());
    let calls = memcached.calls("set");
    assert_eq!(1, calls.len());
    assert_eq!(key("id"), calls[0].0);
    assert_eq!(Some(b"data".to_vec()), calls[0].1);
    assert_delta(time() + TTL + 60 * 60 * 24 * 30, calls[0].2);
}

#[test]
fn testDestroySession() {
    let memcached = Arc::new(MemcachedMock::default());
    let session_handler = get_session_handler(&memcached);
    session_handler.open(b"", b"sid").unwrap();

    assert!(session_handler.destroy(b"id").unwrap());
    assert_eq!(vec![(key("id"), None, None)], memcached.calls("delete"));
}

#[test]
fn testUpdateTimestamp() {
    let memcached = Arc::new(MemcachedMock::default());

    assert!(
        get_session_handler(&memcached)
            .update_timestamp(b"id", b"data")
            .unwrap()
    );
    let calls = memcached.calls("touch");
    assert_eq!(1, calls.len());
    assert_eq!(key("id"), calls[0].0);
    assert_delta(TTL, calls[0].2);
}

#[test]
fn testUpdateTimestampWithEmptyDataDestroysSession() {
    let memcached = Arc::new(MemcachedMock {
        get: Get::False,
        result_code: RES_NOTFOUND,
        ..MemcachedMock::default()
    });

    let session_handler = get_session_handler(&memcached);
    session_handler.open(b"", b"sid").unwrap();
    assert_eq!(Some("".into()), session_handler.read(b"id").unwrap());

    assert!(session_handler.update_timestamp(b"id", b"").unwrap());
    assert_eq!(1, memcached.calls("get").len());
    assert_eq!(0, memcached.calls("touch").len());
}

#[test]
fn testGcSession() {
    let memcached = Arc::new(MemcachedMock::default());
    // assertIsInt()
    assert!(get_session_handler(&memcached).gc(123).unwrap().is_some());
}

#[rstest]
#[case::data_set_0(&[("prefix", Value::string("session"))], true)]
#[case::data_set_1(&[("expiretime", Value::Int(100))], true)]
#[case::data_set_2(&[("prefix", Value::string("session")), ("ttl", Value::Int(200))], true)]
#[case::data_set_3(&[("expiretime", Value::Int(100)), ("foo", Value::string("bar"))], false)]
fn testSupportedOptions(#[case] given: &[(&str, Value)], #[case] supported: bool) {
    let memcached = Arc::new(MemcachedMock::default());
    let mut options = PhpArray::new();
    for (name, value) in given {
        options.insert(*name, value.clone());
    }

    match MemcachedSessionHandler::new(memcached, &options) {
        Ok(_) => assert!(supported),
        Err(e) => {
            let error = e
                .downcast_ref::<Error>()
                .expect("an InvalidArgumentException");
            assert_eq!(Class::PhpInvalidArgument, error.class());
            assert!(!supported);
        }
    }
}

#[test]
fn testGetConnection() {
    let memcached = Arc::new(MemcachedMock::default());
    let session_handler = get_session_handler(&memcached);

    let memcached: Arc<dyn MemcachedInterface> = memcached;
    assert!(Arc::ptr_eq(&memcached, session_handler.get_memcached()));
}
