//! AbstractRedisSessionHandlerTestCase.php at symfony/http-foundation
//! v8.1.11: the tests of `RedisSessionHandler` that each client's test
//! class inherits (`redis_session_handler_test` and the others call them
//! with their client). Names and assertions are PHPUnit's. The tests of
//! every client hold one lock, as they share the keys of one server, and
//! skip without a Redis server at `REDIS_HOST`.
//!
//! Upstream: symfony/http-foundation Tests/Session/Storage/Handler/AbstractRedisSessionHandlerTestCase.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::redis_trait::RedisConnection;
use php2rs_rustfony_cache::session::redis_session_handler::RedisSessionHandler;
use symfony_http_foundation::exception::{Class, Error};
use symfony_http_foundation::php_session::ini_get;
use symfony_http_foundation::session::storage::handler::{
    SessionHandlerInterface as _, SessionUpdateTimestampHandlerInterface as _, Ttl,
};

use crate::redis_adapter_test::redis_available;

pub const PREFIX: &str = "prefix_";

/// The test case: `$this->redisClient` and `$this->storage`.
pub struct Case {
    _guard: MutexGuard<'static, ()>,
    pub redis_client: RedisConnection,
    pub storage: RedisSessionHandler,
}

/// `setUp()`: `None` (the test skips) without a Redis server; the client
/// is `createRedisClient($host)`.
pub fn set_up(create_redis_client: impl FnOnce() -> RedisConnection) -> Option<Case> {
    static GUARD: Mutex<()> = Mutex::new(());
    if !redis_available() {
        return None;
    }
    let guard = GUARD.lock().unwrap_or_else(PoisonError::into_inner);
    let redis_client = create_redis_client();
    let storage = RedisSessionHandler::new(redis_client.clone(), &options(Some(PREFIX), None))
        .expect("valid options");
    Some(Case {
        _guard: guard,
        redis_client,
        storage,
    })
}

/// `['prefix' => $prefix, 'ttl' => $ttl]`.
fn options(prefix: Option<&str>, ttl: Option<Value>) -> PhpArray {
    let mut options = PhpArray::new();
    if let Some(prefix) = prefix {
        options.insert("prefix", Value::from(prefix));
    }
    if let Some(ttl) = ttl {
        options.insert("ttl", ttl);
    }
    options
}

impl Case {
    /// `$this->redisClient->$name(self::PREFIX.$id, ...$args)`.
    fn redis(&self, name: &'static str, id: &str, args: &[&[u8]]) -> Value {
        self.redis_client
            .call(name, format!("{PREFIX}{id}").as_bytes(), args)
            .expect("a reply")
            .expect("no error reply")
    }

    /// `(bool) $this->redisClient->exists(self::PREFIX.$id)`.
    fn exists(&self, id: &str) -> bool {
        self.redis("EXISTS", id, &[]).is_truthy()
    }

    /// `$this->redisClient->ttl(self::PREFIX.$id)`.
    fn ttl(&self, id: &str) -> i64 {
        php2rs_compatibility_tools::value::numeric::int_cast(&self.redis("TTL", id, &[]))
    }
}

/// `(int) \ini_get('session.gc_maxlifetime')`.
fn gc_maxlifetime() -> i64 {
    php2rs_compatibility_tools::value::numeric::int_cast(&Value::String(
        ini_get("gc_maxlifetime").unwrap_or_default(),
    ))
}

pub fn open_session(case: &Case) {
    assert!(case.storage.open(b"", b"").unwrap());
}

pub fn close_session(case: &Case) {
    assert!(case.storage.close().unwrap());
}

pub fn read_session(case: &Case) {
    case.redis("SET", "id1", &[b""]);
    case.redis("SET", "id2", &[b"abc123"]);

    assert_eq!(Some("".into()), case.storage.read(b"id1").unwrap());
    assert_eq!(Some("abc123".into()), case.storage.read(b"id2").unwrap());
}

pub fn write_session(case: &Case) {
    assert!(case.storage.write(b"id", b"data").unwrap());

    assert!(case.exists("id"));
    assert_eq!(Value::from("data"), case.redis("GET", "id", &[]));
}

pub fn write_session_that_was_read(case: &Case) {
    case.redis("SET", "id", &[b"data"]);
    assert_eq!(Some("data".into()), case.storage.read(b"id").unwrap());

    assert!(case.storage.write(b"id", b"new data").unwrap());

    assert_eq!(Value::from("new data"), case.redis("GET", "id", &[]));
    assert!(case.ttl("id") > 0);
}

pub fn write_does_not_recreate_session_destroyed_since_read(case: &Case) {
    case.redis("SET", "id", &[b"data"]);
    assert_eq!(Some("data".into()), case.storage.read(b"id").unwrap());

    case.redis("DEL", "id", &[]);

    assert!(case.storage.write(b"id", b"new data").unwrap());
    assert!(!case.exists("id"));
}

pub fn use_session_gc_max_lifetime_as_time_to_live(case: &Case) {
    case.storage.write(b"id", b"data").unwrap();
    let ttl = case.ttl("id");

    assert!(ttl <= gc_maxlifetime());
    assert!(ttl >= 0);
}

pub fn destroy_session(case: &Case) {
    case.storage.open(b"", b"test").unwrap();
    case.redis("SET", "id", &[b"foo"]);

    assert!(case.exists("id"));
    assert!(case.storage.destroy(b"id").unwrap());
    assert!(!case.exists("id"));
}

pub fn gc_session(case: &Case) {
    // assertIsInt()
    assert!(case.storage.gc(123).unwrap().is_some());
}

pub fn update_timestamp(case: &Case) {
    let low_ttl = 10;

    case.redis("SETEX", "id", &[low_ttl.to_string().as_bytes(), b"foo"]);
    case.storage.update_timestamp(b"id", b"data").unwrap();

    assert!(case.ttl("id") > low_ttl);
}

pub fn update_timestamp_with_empty_data_destroys_session(case: &Case) {
    case.redis("DEL", "id", &[]);

    case.storage.open(b"", b"test").unwrap();
    assert_eq!(Some("".into()), case.storage.read(b"id").unwrap());

    assert!(case.storage.update_timestamp(b"id", b"").unwrap());
    assert!(!case.exists("id"));
}

/// `getOptionFixtures()`.
pub fn option_fixture(name: &str) -> (PhpArray, bool) {
    let pairs: (&[(&str, Value)], bool) = match name {
        "0" => (&[("prefix", Value::string("session"))], true),
        "1" => (&[("ttl", Value::Int(1000))], true),
        "2" => (
            &[("prefix", Value::string("sfs")), ("ttl", Value::Int(1000))],
            true,
        ),
        "3" => (
            &[
                ("prefix", Value::string("sfs")),
                ("foo", Value::string("bar")),
            ],
            false,
        ),
        _ => (
            &[("ttl", Value::string("sfs")), ("foo", Value::string("bar"))],
            false,
        ),
    };
    let mut options = PhpArray::new();
    for (key, value) in pairs.0 {
        options.insert(*key, value.clone());
    }
    (options, pairs.1)
}

pub fn supported_param(case: &Case, options: &PhpArray, supported: bool) {
    match RedisSessionHandler::new(case.redis_client.clone(), options) {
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

pub fn use_ttl_option(case: &Case, ttl: i64) {
    let handler = RedisSessionHandler::new(
        case.redis_client.clone(),
        &options(Some(PREFIX), Some(Value::Int(ttl))),
    )
    .unwrap();
    handler.write(b"id", b"data").unwrap();
    let redis_ttl = case.ttl("id");

    assert!(ttl - 5 < redis_ttl);
    assert!(ttl + 5 > redis_ttl);

    let handler = RedisSessionHandler::new(case.redis_client.clone(), &options(Some(PREFIX), None))
        .unwrap()
        .with_ttl(Ttl::Callback(Arc::new(move || ttl)));
    handler.write(b"id", b"data").unwrap();
    let redis_ttl = case.ttl("id");

    assert!(ttl - 5 < redis_ttl);
    assert!(ttl + 5 > redis_ttl);
}

pub fn update_timestamp_succeeds_for_session_destroyed_since_read(case: &Case) {
    case.redis("SET", "id", &[b"data"]);
    assert_eq!(Some("data".into()), case.storage.read(b"id").unwrap());

    case.redis("DEL", "id", &[]);

    assert!(case.storage.update_timestamp(b"id", b"data").unwrap());
    assert!(!case.exists("id"));
}
