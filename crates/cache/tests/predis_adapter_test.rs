//! PredisAdapterTest.php at symfony/cache: `new RedisAdapter($redis,
//! $namespace, $defaultLifetime)` over `new \Predis\Client(['host' =>
//! ..., 'port' => ...], ['prefix' => 'prefix_'])`, with the tests it
//! inherits from AbstractRedisAdapterTestCase.php and AdapterTestCase.php
//! (`adapter_test_case`), and its `createConnection()` tests.
//! The tests skip without a Redis server at `REDIS_HOST`, as
//! upstream's `setUpBeforeClass()` does.
//!
//! Upstream: symfony/cache Tests/Adapter/PredisAdapterTest.php Tests/Adapter/AbstractRedisAdapterTestCase.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Mutex, OnceLock};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_cache::ResettableInterface;
use php2rs_rustfony_cache::exception::Exception;
use php2rs_rustfony_cache::php_redis::Command;
use php2rs_rustfony_cache::redis_adapter::RedisAdapter;
use php2rs_rustfony_cache::redis_trait::{self, PREDIS_CLIENT_CLASS, RedisConnection};
use predis::Parameters;
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case::{self as cases, Case as _};
use crate::redis_adapter_test::{
    delete_items_when_key_holds_another_type, namespace, options, redis_available, redis_host,
};

/// The namespace of upstream's pools.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.PredisAdapterTest";

/// `createCachePool($defaultLifetime, $testMethod)`.
struct Case;

impl cases::Case for Case {
    type Pool = RedisAdapter;

    const LABEL: &'static str = "predis";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> RedisAdapter {
        let redis = RedisConnection::Predis(shared_predis());
        // assertInstanceOf(\Predis\Client::class, self::$redis)
        assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
        RedisAdapter::create(redis, &namespace(CLASS, dir), default_lifetime, None).unwrap()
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
        CLASS,
        &RedisConnection::Predis(shared_predis()),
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

/// `testClearWithPrefix()` of AbstractRedisAdapterTestCase.php.
#[test]
fn testClearWithPrefix() {
    if !redis_available() {
        return;
    }
    let cache = Case::create(b"testClearWithPrefix", 0);

    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(cache.has_item(b"foo").unwrap());

    cache.clear();
    assert!(!cache.has_item(b"foo").unwrap());
}

#[test]
fn testCreateConnection() {
    create_connection();
}

#[test]
fn testCreateConnectionWithAuthFromQueryString() {
    create_connection_with_auth_from_query_string();
}

#[test]
fn testCreateConnectionWithAclAuthFromOptions() {
    create_connection_with_acl_auth_from_options();
}

#[test]
fn testCreateConnectionWithAnInvalidAuthShape() {
    create_connection_with_an_invalid_auth_shape();
}

#[test]
fn testCreateSslConnection() {
    create_ssl_connection();
}

#[test]
fn testAclUserPasswordAuth() {
    acl_user_password_auth();
}

#[test]
fn testClearWithGlobCharactersInConnectionPrefix() {
    clear_with_glob_characters_in_connection_prefix();
}

/// `['host' => ..., 'port' => ...]` of `REDIS_HOST`.
fn host_parameters() -> PhpArray {
    let host = redis_host();
    let (name, port) = host.split_once(':').unwrap_or((host.as_str(), "6379"));
    options(&[("host", Value::from(name)), ("port", Value::from(port))])
}

/// A `\Predis\Client` of `REDIS_HOST` with a `prefix` option.
fn predis_client(prefix: &str) -> predis::Client {
    predis::Client::new(
        &Value::Array(host_parameters()),
        &Value::Array(options(&[("prefix", Value::from(prefix))])),
    )
    .unwrap()
}

/// `self::$redis`: `new \Predis\Client(['host' => ..., 'port' => ...],
/// ['prefix' => 'prefix_'])`.
pub fn shared_predis() -> predis::Client {
    static REDIS: OnceLock<predis::Client> = OnceLock::new();
    REDIS.get_or_init(|| predis_client("prefix_")).clone()
}

/// `$redis->getConnection()->getParameters()->toArray()` of a
/// `createConnection()`.
fn connection_parameters(dsn: &str, options: &PhpArray) -> PhpArray {
    let redis = redis_trait::create_connection(dsn, options).unwrap();
    // assertInstanceOf(\Predis\Client::class, $redis)
    assert_eq!(PREDIS_CLIENT_CLASS, redis.class());
    redis
        .as_predis()
        .unwrap()
        .connection()
        .as_node()
        .expect("a connection to one server")
        .parameters()
        .to_array()
        .clone()
}

/// `assertSame($params, $connectionParameters)`.
#[track_caller]
fn assert_same_array(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:?}, got {actual:?}"
    );
}

/// The host and port of `REDIS_HOST`, as `explode(':')` gives them.
fn host_and_port() -> (String, i64) {
    let host = redis_host();
    match host.split_once(':') {
        Some((h, p)) => (h.to_owned(), p.parse().unwrap_or(0)),
        None => (host, 6379),
    }
}

/// `array_intersect_key($array, $keys)`.
fn only_keys_of(keys: &PhpArray, array: &PhpArray) -> PhpArray {
    let pairs = array.iter().filter(|(key, _)| keys.get(key).is_some());
    pairs
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `testCreateConnection`, which PredisTagAwareAdapterTest.php inherits.
pub fn create_connection() {
    let (host, port) = host_and_port();
    let parameters = connection_parameters(
        &format!("redis://{}/1", redis_host()),
        &options(&[
            ("class", Value::from(PREDIS_CLIENT_CLASS)),
            ("timeout", Value::Int(3)),
        ]),
    );
    let expected = options(&[
        ("scheme", Value::from("tcp")),
        ("host", Value::from(host)),
        ("port", Value::Int(port)),
        ("persistent", Value::Bool(false)),
        ("timeout", Value::Int(3)),
        ("read_write_timeout", Value::Int(0)),
        ("tcp_nodelay", Value::Bool(true)),
        ("database", Value::from("1")),
    ]);
    // Predis adds its own default connection parameters, which vary by
    // version.
    let parameters = only_keys_of(&expected, &parameters);
    assert_same_array(&expected, &parameters);
}

/// `testCreateConnectionWithAuthFromQueryString`, which
/// PredisTagAwareAdapterTest.php inherits.
pub fn create_connection_with_auth_from_query_string() {
    let parameters = connection_parameters(
        &format!("redis://{}/1?auth=p4ssw0rd", redis_host()),
        &options(&[("class", Value::from(PREDIS_CLIENT_CLASS))]),
    );
    assert_eq!(
        Some(&Value::from("p4ssw0rd")),
        parameters.get(&Key::from("password"))
    );
}

/// `testCreateConnectionWithAclAuthFromOptions`, which
/// PredisTagAwareAdapterTest.php inherits.
pub fn create_connection_with_acl_auth_from_options() {
    let mut auth = PhpArray::new();
    auth.push(Value::from("user")).unwrap();
    auth.push(Value::from("p4ssw0rd")).unwrap();
    let parameters = connection_parameters(
        &format!("redis://{}/1", redis_host()),
        &options(&[
            ("class", Value::from(PREDIS_CLIENT_CLASS)),
            ("auth", Value::Array(auth)),
        ]),
    );
    assert_eq!(
        Some(&Value::from("user")),
        parameters.get(&Key::from("username"))
    );
    assert_eq!(
        Some(&Value::from("p4ssw0rd")),
        parameters.get(&Key::from("password"))
    );
}

/// `testCreateConnectionWithAnInvalidAuthShape`, which
/// PredisTagAwareAdapterTest.php inherits.
pub fn create_connection_with_an_invalid_auth_shape() {
    let error = redis_trait::create_connection(
        &format!("redis://{}/1?auth[user]=u&auth[pass]=p", redis_host()),
        &options(&[("class", Value::from(PREDIS_CLIENT_CLASS))]),
    )
    .unwrap_err();
    let exception = Exception::of(&*error).expect("a cache exception");
    assert!(
        exception.instance_of("Symfony\\Component\\Cache\\Exception\\InvalidArgumentException")
    );
    assert_eq!(
        "Invalid Redis DSN: the \"auth\" parameter must be a string, or a list of exactly two elements for ACL, \"[username, password]\".",
        error.to_string()
    );
}

/// `testCreateSslConnection`, which PredisTagAwareAdapterTest.php
/// inherits.
pub fn create_ssl_connection() {
    let (host, port) = host_and_port();
    let parameters = connection_parameters(
        &format!("rediss://{}/1?ssl[verify_peer]=0", redis_host()),
        &options(&[
            ("class", Value::from(PREDIS_CLIENT_CLASS)),
            ("timeout", Value::Int(3)),
        ]),
    );
    let expected = options(&[
        ("scheme", Value::from("tls")),
        ("host", Value::from(host)),
        ("port", Value::Int(port)),
        (
            "ssl",
            Value::Array(options(&[("verify_peer", Value::Bool(false))])),
        ),
        ("persistent", Value::Bool(false)),
        ("timeout", Value::Int(3)),
        ("read_write_timeout", Value::Int(0)),
        ("tcp_nodelay", Value::Bool(true)),
        ("database", Value::from("1")),
    ]);
    // Predis adds its own default connection parameters, which vary by
    // version.
    let parameters = only_keys_of(&expected, &parameters);
    assert_same_array(&expected, &parameters);
}

/// The turn of a run of `acl_user_password_auth()`.
static ACL_TURN: Mutex<()> = Mutex::new(());

/// `testAclUserPasswordAuth`, which PredisTagAwareAdapterTest.php
/// inherits. The user is made with phpredis' `\Redis`, as upstream does;
/// the two classes' runs take turns (Rust runs the tests in parallel).
pub fn acl_user_password_auth() {
    if !redis_available() {
        return;
    }
    ACL_TURN.clear_poison();
    let _turn = ACL_TURN.lock().unwrap();

    let none = PhpArray::new();
    let connection =
        redis_trait::create_connection(&format!("redis://{}", redis_host()), &none).unwrap();
    let redis = connection.as_redis().unwrap();

    let info = redis.info(None).unwrap();
    let version = info
        .get(&Key::from("redis_version"))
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
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "predis", "on"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "predis", ">password"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "predis", "allkeys"]));
    assert_eq!(Value::Bool(true), acl(&["SETUSER", "predis", "+@all"]));

    let predis = redis_trait::create_connection(
        &format!("redis://predis:password@{}", redis_host()),
        &options(&[("class", Value::from(PREDIS_CLIENT_CLASS))]),
    )
    .unwrap();
    assert_eq!(PREDIS_CLIENT_CLASS, predis.class());
    let reply = predis
        .as_predis()
        .unwrap()
        .call(
            "SET",
            vec![
                Value::from("testAclUserPasswordAuth"),
                Value::from("value2"),
            ],
        )
        .unwrap();
    let predis::Response::Status(status) = reply else {
        panic!("a status reply was expected, got {reply:?}");
    };
    assert_eq!("OK", status.payload());

    assert_eq!(Value::Int(1), acl(&["DELUSER", "predis"]));
}

/// `testClearWithGlobCharactersInConnectionPrefix`, which
/// PredisTagAwareAdapterTest.php inherits.
pub fn clear_with_glob_characters_in_connection_prefix() {
    if !redis_available() {
        return;
    }
    let redis = RedisConnection::Predis(predis_client("prefix[ab]\\*?"));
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

/// The parameters of a connection that the client's `connections` option
/// makes to `host`.
fn node_parameters(dsn: &str, host: &str, port: i64) -> Parameters {
    let redis = redis_trait::create_connection(
        dsn,
        &options(&[
            ("class", Value::from(PREDIS_CLIENT_CLASS)),
            ("timeout", Value::Int(3)),
        ]),
    )
    .unwrap();
    let client = redis.as_predis().expect("a \\Predis\\Client");
    let description = options(&[("host", Value::from(host)), ("port", Value::Int(port))]);
    client
        .options()
        .connections()
        .unwrap()
        .create(&Value::Array(description))
        .unwrap()
        .parameters()
        .clone()
}

/// `testCreateSslSentinelConnection`, which `PredisTagAwareAdapterTest.php`
/// inherits: Predis builds the connections to the master and the replicas
/// returned by the sentinels with this factory.
pub fn create_ssl_sentinel_connection() {
    let master = node_parameters(
        "rediss:?host[localhost:26379]&redis_sentinel=mymaster&ssl[verify_peer]=0",
        "master",
        6380,
    );
    assert_eq!(Some("tls".to_owned()), master.string("scheme"));
    let ssl = options(&[("verify_peer", Value::Bool(false))]);
    assert_eq!(Some(&Value::Array(ssl)), master.get("ssl"));
}

/// `testCreateSslClusterConnection`, which `PredisTagAwareAdapterTest.php`
/// inherits: Predis builds the connections to the nodes it is redirected
/// to with this factory.
pub fn create_ssl_cluster_connection() {
    let node = node_parameters(
        "rediss:?host[localhost:7000]&redis_cluster=1&ssl[cafile]=ca.pem",
        "node",
        7001,
    );
    assert_eq!(Some("tls".to_owned()), node.string("scheme"));
    let ssl = options(&[("cafile", Value::from("ca.pem"))]);
    assert_eq!(Some(&Value::Array(ssl)), node.get("ssl"));
}

#[test]
fn testCreateSslSentinelConnection() {
    create_ssl_sentinel_connection();
}

#[test]
fn testCreateSslClusterConnection() {
    create_ssl_cluster_connection();
}

/// The client is the test's own: other tests use the shared one at the same
/// time.
#[test]
fn testShutdownResetDisconnects() {
    if !redis_available() {
        return;
    }
    let client = predis_client("prefix_");
    let namespace = format!("{CLASS}.shutdown");
    let redis = RedisConnection::Predis(client.clone());
    let cache = RedisAdapter::create(redis, namespace.as_bytes(), 0, None).unwrap();
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);
    assert!(client.is_connected());

    cache.reset();
    assert!(client.is_connected());

    cache.reset_with(true);
    assert!(!client.is_connected());

    assert_eq!(Value::from("bar"), cache.get_item(b"foo").unwrap().get());
}
