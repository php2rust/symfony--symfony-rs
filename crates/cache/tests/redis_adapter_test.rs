//! RedisAdapterTest.php and AbstractRedisAdapterTestCase.php at
//! symfony/cache: `new RedisAdapter($redis, $namespace,
//! $defaultLifetime)` over `createConnection('redis://'.REDIS_HOST,
//! ['lazy' => true])`, with the AdapterTestCase.php tests it inherits
//! (`adapter_test_case`).
//!
//! `REDIS_HOST` is `localhost` unless the environment sets it, as
//! upstream's phpunit.xml.dist does; without a server there the tests
//! skip with a note on stderr, as upstream's `setUpBeforeClass()` does.
//! Upstream's pools all use the class name as namespace; here each test
//! has a namespace of its own (Rust runs the tests in parallel on one
//! server). `AbstractAdapter::createConnection()` gives `redis:` DSNs to
//! `RedisAdapter::createConnection()`, which is called directly.
//!
//! Upstream: symfony/cache Tests/Adapter/RedisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::ResettableInterface;
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis::{self, Command, Redis};
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, RedisConnection};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;

/// `getenv('REDIS_HOST')`.
pub fn redis_host() -> String {
    std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

/// `setUpBeforeClass()`: whether a server answers at `REDIS_HOST`.
pub fn redis_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let host = redis_host();
        let (name, port) = host
            .split_once(':')
            .map_or((host.as_str(), 6379), |(h, p)| {
                (h, p.parse().unwrap_or(6379))
            });
        let ok = Redis::new()
            .connect(php_redis::ConnectParams {
                host: name.to_owned(),
                port,
                timeout: 2.0,
                read_timeout: 0.0,
                auth: None,
                tls: php_redis::TlsOptions::default(),
            })
            .is_ok();
        if !ok {
            eprintln!("{host}: no Redis server; the Redis tests are skipped");
        }
        ok
    })
}

/// `$options` of `createConnection()`.
pub fn options(pairs: &[(&str, Value)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (k, v) in pairs {
        options.insert(*k, v.clone());
    }
    options
}

/// `self::$redis`: `createConnection('redis://'.REDIS_HOST, ['lazy' =>
/// true])`, a `RedisProxy`.
pub fn shared_redis() -> RedisConnection {
    static REDIS: OnceLock<RedisConnection> = OnceLock::new();
    REDIS
        .get_or_init(|| {
            redis_trait::create_connection(
                &format!("redis://{}", redis_host()),
                &options(&[("lazy", Value::Bool(true))]),
            )
            .unwrap()
        })
        .clone()
}

/// The namespace of a test: upstream's class name, and the test's own
/// directory name, in the characters a Redis namespace allows.
pub fn namespace(class: &str, dir: &[u8]) -> Vec<u8> {
    let name = dir.rsplit(|&c| c == b'/').next().unwrap_or_default();
    let mut namespace = class.as_bytes().to_vec();
    namespace.push(b'.');
    namespace.extend(name.iter().map(|&c| {
        if c.is_ascii_alphanumeric() || c == b'-' {
            c
        } else {
            b'_'
        }
    }));
    namespace
}

/// `testDeleteItemsWhenKeyHoldsAnotherType` of
/// AbstractRedisAdapterTestCase.php: `getId($cache, 'bar')` is the
/// namespace, `:` and the key.
pub fn delete_items_when_key_holds_another_type<C: cases::Case>(
    class: &str,
    redis: &RedisConnection,
) {
    let cache = cases::create_cache_pool::<C>("testDeleteItemsWhenKeyHoldsAnotherType");

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("foo"));
    assert!(cache.save(&item));
    let id = [&namespace(class, &cache.dir())[..], b":bar"].concat();
    redis.call("SADD", &id, &[b"bar"]).unwrap().unwrap();
    assert!(cache.has_item(b"bar").unwrap());

    cache.delete_items(&[b"foo", b"bar"]).unwrap();

    assert!(!cache.has_item(b"foo").unwrap());
    assert!(!cache.has_item(b"bar").unwrap());
}

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "redis";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = shared_redis();
        // assertInstanceOf(RedisProxy::class, self::$redis)
        assert_eq!(php_redis::REDIS_PROXY_CLASS, redis.class());
        RedisAdapter::create(
            redis,
            &namespace(
                "Symfony.Component.Cache.Tests.Adapter.RedisAdapterTest",
                dir,
            ),
            default_lifetime,
            None,
        )
        .unwrap()
    }
}

#[test]
fn testGet() {
    if !redis_available() {
        return;
    }
    cases::test_get::<Case>();
}

#[test]
fn testRecursiveGet() {
    if !redis_available() {
        return;
    }
    cases::test_recursive_get::<Case>();
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if !redis_available() {
        return;
    }
    cases::test_dont_save_when_asked_not_to::<Case>();
}

#[test]
fn testGetMetadata() {
    if !redis_available() {
        return;
    }
    cases::test_get_metadata::<Case>();
}

#[test]
fn testGetReportsFailedSaves() {
    if !redis_available() {
        return;
    }
    cases::test_get_reports_failed_saves::<Case>();
}

#[test]
fn testNotUnserializable() {
    if !redis_available() {
        return;
    }
    cases::test_not_unserializable::<Case>();
}

#[test]
fn testClearPrefix() {
    if !redis_available() {
        return;
    }
    cases::test_clear_prefix::<Case>();
}

#[test]
fn testClearPrefixWithUnderscore() {
    if !redis_available() {
        return;
    }
    cases::test_clear_prefix_with_underscore::<Case>();
}

#[test]
fn testClearWithInvalidPrefix() {
    if !redis_available() {
        return;
    }
    cases::test_clear_with_invalid_prefix::<Case>();
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if !redis_available() {
        return;
    }
    cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if !redis_available() {
        return;
    }
    cases::test_invalid_key_without_assertions::<Case>();
}

#[test]
fn testDeleteItemsWhenKeyHoldsAnotherType() {
    if !redis_available() {
        return;
    }
    delete_items_when_key_holds_another_type::<Case>(
        "Symfony.Component.Cache.Tests.Adapter.RedisAdapterTest",
        &shared_redis(),
    );
}

#[test]
fn testNullByteInKey() {
    if !redis_available() {
        return;
    }
    cases::test_null_byte_in_key::<Case>();
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if !redis_available() {
        return;
    }
    cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
}

#[test]
fn testErrorsDontInvalidate() {
    if !redis_available() {
        return;
    }
    cases::test_errors_dont_invalidate::<Case>();
}

#[test]
fn testNamespaces() {
    if !redis_available() {
        return;
    }
    cases::test_namespaces::<Case>();
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if !redis_available() {
        return;
    }
    cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
}

/// `AbstractRedisAdapterTestCase::testClearWithPrefix`: the pool of this
/// test has `Redis::SCAN_PREFIX` set on its connection (its own here, as
/// the other tests run at the same time).
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
        return;
    }
    let redis = redis_trait::create_connection(
        &format!("redis://{}", redis_host()),
        &options(&[("lazy", Value::Bool(true))]),
    )
    .unwrap();
    redis.set_option(php_redis::OPT_SCAN, &Value::Int(php_redis::SCAN_PREFIX));
    let cache = RedisAdapter::create(
        redis,
        b"Symfony.Component.Cache.Tests.Adapter.RedisAdapterTest.testClearWithPrefix",
        0,
        None,
    )
    .unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

fn redis_of(connection: &RedisConnection) -> &Redis {
    connection.as_redis().expect("a \\Redis")
}

#[test]
fn testCreateHostConnection() {
    create_host_connection();
}

/// `testCreateHostConnection`, which RedisTagAwareAdapterTest.php inherits.
pub fn create_host_connection() {
    if !redis_available() {
        return;
    }
    let redis =
        redis_trait::create_connection("redis:?host[h1]&host[h2]&host[/foo:]", &PhpArray::new())
            .unwrap();
    assert_eq!(redis_trait::REDIS_ARRAY_CLASS, redis.class());
    assert_eq!(
        ["h1:6379", "h2:6379", "/foo"].as_slice(),
        redis.as_array().unwrap().hosts()
    );

    do_test_create_connection(&redis_host());
}

#[test]
fn testCreateSocketConnection() {
    create_socket_connection();
}

/// `testCreateSocketConnection`, which RedisTagAwareAdapterTest.php inherits.
pub fn create_socket_connection() {
    let socket = std::env::var("REDIS_SOCKET")
        .unwrap_or_else(|_| "/var/run/redis/redis-server.sock".to_owned());
    if !std::path::Path::new(&socket).exists() {
        eprintln!("Redis socket not found");
        return;
    }
    do_test_create_connection(&socket);
}

fn do_test_create_connection(uri: &str) {
    let none = PhpArray::new();
    let redis = redis_trait::create_connection(&format!("redis://{uri}"), &none).unwrap();
    assert_eq!(php_redis::REDIS_CLASS, redis.class());
    assert!(redis_of(&redis).is_connected());
    assert_eq!(0, redis_of(&redis).get_db_num().unwrap());

    let redis = redis_trait::create_connection(&format!("redis://{uri}/"), &none).unwrap();
    assert_eq!(0, redis_of(&redis).get_db_num().unwrap());

    let redis = redis_trait::create_connection(&format!("redis://{uri}/2"), &none).unwrap();
    assert_eq!(2, redis_of(&redis).get_db_num().unwrap());

    let redis = redis_trait::create_connection(
        &format!("redis://{uri}"),
        &options(&[("timeout", Value::Int(3))]),
    )
    .unwrap();
    assert!((redis_of(&redis).get_timeout().unwrap() - 3.0).abs() < f64::EPSILON);

    let redis = redis_trait::create_connection(&format!("redis://{uri}?timeout=4"), &none).unwrap();
    assert!((redis_of(&redis).get_timeout().unwrap() - 4.0).abs() < f64::EPSILON);

    let redis = redis_trait::create_connection(
        &format!("redis://{uri}"),
        &options(&[("read_timeout", Value::Int(5))]),
    )
    .unwrap();
    assert!((redis_of(&redis).get_read_timeout().unwrap() - 5.0).abs() < f64::EPSILON);
}

#[test]
fn testCreateTlsConnection() {
    create_tls_connection();
}

/// `testCreateTlsConnection`, which RedisTagAwareAdapterTest.php inherits.
pub fn create_tls_connection() {
    if !redis_available() {
        return;
    }
    let redis =
        redis_trait::create_connection("rediss:?host[h1]&host[h2]&host[/foo:]", &PhpArray::new())
            .unwrap();
    assert_eq!(redis_trait::REDIS_ARRAY_CLASS, redis.class());
    assert_eq!(
        ["tls://h1:6379", "tls://h2:6379", "/foo"].as_slice(),
        redis.as_array().unwrap().hosts()
    );

    let redis = redis_trait::create_connection(
        &format!("rediss://{}?lazy=1", redis_host()),
        &PhpArray::new(),
    )
    .unwrap();
    assert_eq!(php_redis::REDIS_PROXY_CLASS, redis.class());
}

fn invalid_argument_message(dsn: &str) -> String {
    let e = redis_trait::create_connection(dsn, &PhpArray::new()).unwrap_err();
    let exception = Exception::of(&*e).expect("a cache exception");
    assert!(
        exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException")
    );
    e.to_string()
}

/// `provideFailedCreateConnection()`.
#[test]
fn testFailedCreateConnection() {
    failed_create_connection();
}

/// `testFailedCreateConnection`, which RedisTagAwareAdapterTest.php inherits.
pub fn failed_create_connection() {
    if !redis_available() {
        return;
    }
    for dsn in [
        "redis://localhost:1234",
        "redis://foo@localhost",
        "redis://localhost/123",
        "redis:///some/local/path",
    ] {
        let message = invalid_argument_message(dsn);
        assert!(message.contains("Redis connection "), "{dsn}: {message}");
    }
}

/// `provideInvalidCreateConnection()`.
#[test]
fn testInvalidCreateConnection() {
    invalid_create_connection();
}

/// `testInvalidCreateConnection`, which RedisTagAwareAdapterTest.php inherits.
pub fn invalid_create_connection() {
    if !redis_available() {
        return;
    }
    for dsn in ["redis://localhost/foo", "foo://localhost", "redis://"] {
        let message = invalid_argument_message(dsn);
        assert!(message.contains("Invalid Redis DSN"), "{dsn}: {message}");
    }
}

#[test]
fn testAclUserPasswordAuth() {
    acl_user_password_auth();
}

/// `testAclUserPasswordAuth`, which RedisTagAwareAdapterTest.php inherits.
pub fn acl_user_password_auth() {
    if !redis_available() {
        return;
    }
    let none = PhpArray::new();
    let connection =
        redis_trait::create_connection(&format!("redis://{}", redis_host()), &none).unwrap();
    let redis = redis_of(&connection);

    let info = redis.info(None).unwrap();
    let version = info
        .get(&php2rs_compatibility_tools::value::Key::from(
            "redis_version",
        ))
        .and_then(Value::to_php_string)
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    if version
        .split('.')
        .next()
        .and_then(|m| m.parse::<u32>().ok())
        < Some(6)
    {
        eprintln!("Redis server >= 6.0 required");
        return;
    }

    let acl = |args: &[&str]| {
        redis
            .command(&Command::raw(
                "ACL",
                args.iter().map(|a| a.as_bytes().to_vec()),
            ))
            .unwrap()
    };
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "alice", "on"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "alice", ">password"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "alice", "allkeys"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "alice", "+@all"]));

    let connection =
        redis_trait::create_connection(&format!("redis://alice:password@{}", redis_host()), &none)
            .unwrap();
    assert_eq!(
        Value::Bool(true),
        redis_of(&connection)
            .set(b"testAclUserPasswordAuth", b"value2")
            .unwrap()
    );

    let connection =
        redis_trait::create_connection(&format!("redis://{}", redis_host()), &none).unwrap();
    assert_eq!(
        Value::Int(1),
        redis_of(&connection)
            .command(&Command::raw(
                "ACL",
                [b"DELUSER".to_vec(), b"alice".to_vec()]
            ))
            .unwrap()
    );
}

#[test]
fn testClearWithGlobCharactersInConnectionPrefix() {
    clear_with_glob_characters_in_connection_prefix();
}

/// `testClearWithGlobCharactersInConnectionPrefix`, which RedisTagAwareAdapterTest.php inherits.
pub fn clear_with_glob_characters_in_connection_prefix() {
    if !redis_available() {
        return;
    }
    let redis =
        redis_trait::create_connection(&format!("redis://{}", redis_host()), &PhpArray::new())
            .unwrap();
    redis.set_option(php_redis::OPT_PREFIX, &Value::from("prefix[ab]\\*?"));
    let cache = RedisAdapter::create(
        redis,
        b"testClearWithGlobCharactersInConnectionPrefix",
        0,
        None,
    )
    .unwrap();

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    cache.clear();

    assert!(!cache.has_item(b"foo").unwrap());
}

/// The messages of the failed DSNs, as phpredis 6.3 under PHP 8.4 gives
/// them (recorded with `RedisAdapter::createConnection()` in the
/// oracle image, against a local server without a password).
#[test]
fn create_connection_messages_match_phpredis() {
    if !redis_available() || redis_host() != "localhost" {
        return;
    }
    for (dsn, message) in [
        (
            "redis://localhost:1234",
            "Redis connection failed: Connection refused",
        ),
        (
            "redis://foo@localhost",
            "Redis connection failed: Could not authenticate 'ERR AUTH <password> called without any password configured for the default user. Are you sure your configuration is correct?'",
        ),
        (
            "redis://localhost/123",
            "Redis connection failed: DB index is out of range.",
        ),
        (
            "redis:///some/local/path",
            "Redis connection failed: No such file or directory",
        ),
        (
            "redis://localhost/foo",
            "Invalid Redis DSN: parameter \"dbindex\" must be a number.",
        ),
        (
            "foo://localhost",
            "Invalid Redis DSN: it does not start with \"redis[s]:\" nor \"valkey[s]:\".",
        ),
        ("redis://", "Invalid Redis DSN."),
    ] {
        assert_eq!(message, invalid_argument_message(dsn), "{dsn}");
    }
}

/// The connection is the test's own: other tests use the shared one at the
/// same time.
#[test]
fn testShutdownResetClosesTheLazyConnection() {
    if !redis_available() {
        return;
    }
    let redis = redis_trait::create_connection(
        &format!("redis://{}", redis_host()),
        &options(&[("lazy", Value::Bool(true))]),
    )
    .unwrap();
    let RedisConnection::Redis(proxy) = &redis else {
        panic!("a RedisProxy");
    };
    let namespace = b"Symfony.Component.Cache.Tests.Adapter.RedisAdapterTest.shutdown";
    let cache = RedisAdapter::create(redis.clone(), namespace, 0, None).unwrap();
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(proxy.is_lazy_object_initialized());

    cache.reset();
    assert!(proxy.is_lazy_object_initialized());

    cache.reset_with(true);
    assert!(!proxy.is_lazy_object_initialized());

    assert_eq!(Value::from("bar"), cache.get_item(b"foo").unwrap().get());
}

/// A connection of the test's own.
fn own_redis(userinfo: &str) -> RedisConnection {
    let dsn = format!("redis://{userinfo}{}", redis_host());
    redis_trait::create_connection(&dsn, &PhpArray::new()).unwrap()
}

/// `testClearWithClientPrefixKeepsUnrelatedKeys`, which
/// RedisTagAwareAdapterTest.php inherits.
pub fn clear_with_client_prefix_keeps_unrelated_keys(test: &str) {
    if !redis_available() {
        return;
    }
    let other = format!("other:{test}");
    let connection = own_redis("");
    let admin = own_redis("");
    let redis = redis_of(&admin);
    redis.set(other.as_bytes(), b"pending").unwrap();
    connection.set_option(
        php_redis::OPT_PREFIX,
        &Value::from(format!("cache:{test}:")),
    );
    let cache = RedisAdapter::create(connection, b"", 0, None).unwrap();
    let mut item = cache.get_item(b"entry").unwrap();
    item.set(Value::from("value"));
    cache.save(&item);

    assert!(cache.clear());
    assert!(!cache.has_item(b"entry").unwrap());
    assert_eq!(Value::from("pending"), redis.get(other.as_bytes()).unwrap());
    redis.del(&[other.into_bytes()]).unwrap();
}

#[test]
fn testClearWithClientPrefixKeepsUnrelatedKeys() {
    clear_with_client_prefix_keeps_unrelated_keys("RedisAdapterTest");
}

/// `testClearReportsFailedDeletion`, which RedisTagAwareAdapterTest.php
/// inherits: the pool's user may not delete keys, where upstream
/// overrides `doDelete()`.
pub fn clear_reports_failed_deletion(user: &str) {
    if !redis_available() {
        return;
    }
    let admin = own_redis("");
    let acl = |args: &[&str]| {
        let args = args.iter().map(|a| a.as_bytes().to_vec());
        redis_of(&admin)
            .command(&Command::raw("ACL", args))
            .unwrap()
    };
    let rules = [
        "SETUSER",
        user,
        "on",
        ">password",
        "allkeys",
        "+@all",
        "-del",
        "-unlink",
    ];
    assert_eq!(Value::Bool(true), acl(&rules));
    let namespace = format!("products-{user}");
    let pool =
        |connection| RedisAdapter::create(connection, namespace.as_bytes(), 0, None).unwrap();

    let cache = pool(own_redis(&format!("{user}:password@")));
    let mut item = cache.get_item(b"price").unwrap();
    item.set(Value::Int(42));
    assert!(cache.save(&item));

    assert!(!cache.clear());
    assert!(cache.has_item(b"price").unwrap());
    assert!(pool(own_redis("")).clear());
    assert_eq!(Value::Int(1), acl(&["DELUSER", user]));
}

#[test]
fn testClearReportsFailedDeletion() {
    clear_reports_failed_deletion("no-delete");
}
