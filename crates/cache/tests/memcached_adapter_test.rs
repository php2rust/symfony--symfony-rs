//! MemcachedAdapterTest.php at symfony/cache: `new MemcachedAdapter($client,
//! $namespace, $defaultLifetime)` over `createConnection('memcached://'.
//! MEMCACHED_HOST)` (`['binary_protocol' => false]` for the shared client
//! of the pools without a default lifetime), with the AdapterTestCase.php
//! tests it inherits (`adapter_test_case`).
//!
//! `MEMCACHED_HOST` is `localhost` unless the environment sets it, as
//! upstream's phpunit.xml.dist does; without a server there the tests
//! that need one skip with a note on stderr, as upstream's
//! `setUpBeforeClass()` does. Each test has a namespace of its own (Rust
//! runs the tests in parallel on one server).
//!
//! Upstream: symfony/cache Tests/Adapter/MemcachedAdapterTest.php Tests/Adapter/AdapterTestCase.php

use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_cache::ResettableInterface;
use php2rs_rustfony_cache::memcached_adapter::{self, MemcachedAdapter};
use php2rs_rustfony_cache::php_memcached::{self as memcached, Memcached, Server};
use psr_cache::{CacheItemInterface, CacheItemPoolInterface};

use crate::adapter_test_case as cases;
use crate::redis_adapter_test::namespace;

/// `str_replace('\\', '.', __CLASS__)`.
const CLASS: &str = "Symfony.Component.Cache.Tests.Adapter.MemcachedAdapterTest";

/// `getenv('MEMCACHED_HOST')`.
pub fn memcached_host() -> String {
    std::env::var("MEMCACHED_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

/// `$options` of `createConnection()`.
pub fn options(pairs: &[(&str, Value)]) -> PhpArray {
    let mut options = PhpArray::new();
    for (k, v) in pairs {
        options.insert(*k, v.clone());
    }
    options
}

/// `self::$client`, and `setUpBeforeClass()`'s check that the server
/// answers: `None` without one.
fn shared_client() -> Option<Arc<Memcached>> {
    static CLIENT: OnceLock<Option<Arc<Memcached>>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let client = memcached_adapter::create_connection(
                &Value::from(format!("memcached://{}", memcached_host())),
                &options(&[("binary_protocol", Value::Bool(false))]),
            )
            .unwrap();
            client.get(b"foo");
            let code = client.get_result_code();
            if code != memcached::RES_SUCCESS && code != memcached::RES_NOTFOUND {
                eprintln!(
                    "Memcached error: {}; the Memcached tests are skipped",
                    client.get_result_message().to_lowercase()
                );
                return None;
            }
            Some(Arc::new(client))
        })
        .clone()
}

fn available() -> bool {
    shared_client().is_some()
}

/// `createCachePool($defaultLifetime, $testMethod, $namespace)`.
struct Case;

fn create_cache_pool(namespace: &[u8], default_lifetime: i64) -> MemcachedAdapter {
    let client = if default_lifetime == 0 {
        shared_client().unwrap()
    } else {
        Arc::new(
            memcached_adapter::create_connection(
                &Value::from(format!("memcached://{}", memcached_host())),
                &PhpArray::new(),
            )
            .unwrap(),
        )
    };
    MemcachedAdapter::create(client, namespace, default_lifetime, None).unwrap()
}

impl cases::Case for Case {
    type Pool = MemcachedAdapter;

    const LABEL: &'static str = "memcached";
    const TIME_SENSITIVE: bool = false;

    fn create(dir: &[u8], default_lifetime: i64) -> MemcachedAdapter {
        create_cache_pool(&namespace(CLASS, dir), default_lifetime)
    }
}

#[test]
fn testGet() {
    if available() {
        cases::test_get::<Case>();
    }
}

#[test]
fn testRecursiveGet() {
    if available() {
        cases::test_recursive_get::<Case>();
    }
}

#[test]
fn testDontSaveWhenAskedNotTo() {
    if available() {
        cases::test_dont_save_when_asked_not_to::<Case>();
    }
}

#[test]
fn testGetMetadata() {
    if available() {
        cases::test_get_metadata::<Case>();
    }
}

#[test]
fn testGetReportsFailedSaves() {
    if available() {
        cases::test_get_reports_failed_saves::<Case>();
    }
}

#[test]
fn testExpiration() {
    if available() {
        cases::test_expiration::<Case>();
    }
}

#[test]
fn testNotUnserializable() {
    if available() {
        cases::test_not_unserializable::<Case>();
    }
}

#[test]
fn testWeirdDataMatchingMetadataWrappedValues() {
    if available() {
        cases::test_weird_data_matching_metadata_wrapped_values::<Case>();
    }
}

#[test]
fn testInvalidKeyWithoutAssertions() {
    if available() {
        cases::test_invalid_key_without_assertions::<Case>();
    }
}

#[test]
fn testNullByteInKey() {
    if available() {
        cases::test_null_byte_in_key::<Case>();
    }
}

#[test]
fn testNumericKeysWorkAfterMemoryLeakPrevention() {
    if available() {
        cases::test_numeric_keys_work_after_memory_leak_prevention::<Case>();
    }
}

#[test]
fn testErrorsDontInvalidate() {
    if available() {
        cases::test_errors_dont_invalidate::<Case>();
    }
}

#[test]
fn testNamespaces() {
    if available() {
        cases::test_namespaces::<Case>();
    }
}

#[test]
fn testDeleteItemsKeepsDeferredItemsWhenAKeyIsInvalid() {
    if available() {
        cases::test_delete_items_keeps_deferred_items_when_a_key_is_invalid::<Case>();
    }
}

#[test]
fn testOptions() {
    let client = memcached_adapter::create_connection(
        &Value::Array(PhpArray::new()),
        &options(&[
            ("libketama_compatible", Value::Bool(false)),
            ("distribution", Value::from("modula")),
            ("compression", Value::Bool(true)),
            ("serializer", Value::from("php")),
            ("hash", Value::from("md5")),
        ]),
    )
    .unwrap();

    assert_eq!(
        Value::Int(memcached::SERIALIZER_PHP),
        client.get_option(memcached::OPT_SERIALIZER)
    );
    assert_eq!(
        Value::Int(memcached::HASH_MD5),
        client.get_option(memcached::OPT_HASH)
    );
    assert_eq!(
        Value::Bool(true),
        client.get_option(memcached::OPT_COMPRESSION)
    );
    assert_eq!(
        Value::Int(0),
        client.get_option(memcached::OPT_LIBKETAMA_COMPATIBLE)
    );
    assert_eq!(
        Value::Int(memcached::DISTRIBUTION_MODULA),
        client.get_option(memcached::OPT_DISTRIBUTION)
    );
}

#[test]
fn testBadOptions() {
    for (name, value) in [
        ("hash", "zyx"),
        ("serializer", "zyx"),
        ("distribution", "zyx"),
    ] {
        let error = memcached_adapter::create_connection(
            &Value::Array(PhpArray::new()),
            &options(&[(name, Value::from(value))]),
        )
        .unwrap_err();
        let error = php2rs_rustfony_cache::marshaller::PhpException::of(&*error).unwrap();
        assert_eq!("Error", error.class);
        assert!(
            error.message.contains("Undefined constant Memcached::"),
            "{}",
            error.message
        );
    }
}

#[test]
fn testDefaultOptions() {
    assert!(MemcachedAdapter::is_supported());

    let client =
        memcached_adapter::create_connection(&Value::Array(PhpArray::new()), &PhpArray::new())
            .unwrap();

    assert_eq!(
        Value::Bool(true),
        client.get_option(memcached::OPT_COMPRESSION)
    );
    assert_eq!(
        Value::Int(1),
        client.get_option(memcached::OPT_BINARY_PROTOCOL)
    );
    assert_eq!(Value::Int(1), client.get_option(memcached::OPT_TCP_NODELAY));
    assert_eq!(
        Value::Int(1),
        client.get_option(memcached::OPT_LIBKETAMA_COMPATIBLE)
    );
}

#[test]
fn testOptionSerializer() {
    // Memcached::HAVE_JSON is true.
    let client = memcached_adapter::create_connection(
        &Value::Array(PhpArray::new()),
        &options(&[("serializer", Value::from("json"))]),
    )
    .unwrap();
    let error = MemcachedAdapter::create(Arc::new(client), b"", 0, None).unwrap_err();
    let error = php2rs_rustfony_cache::exception::Exception::of(&*error).unwrap();
    assert_eq!(php2rs_rustfony_cache::exception::Kind::Cache, error.kind);
    assert_eq!(
        "MemcachedAdapter: \"serializer\" option must be \"php\" or \"igbinary\".",
        error.message
    );
}

/// `getServerList()` as `['host' => ..., 'port' => ...]`.
fn hosts(client: &Memcached) -> Vec<(Vec<u8>, i64)> {
    client
        .get_server_list()
        .into_iter()
        .map(|s| (s.host, s.port))
        .collect()
}

#[test]
fn testServersSetting() {
    // memcached.use_sasl is off: the two DSNs with credentials are not
    // provided.
    for (dsn, host, port) in [
        ("memcached://127.0.0.1/50", "127.0.0.1", 11211),
        ("memcached://localhost:11222?weight=25", "localhost", 11222),
        (
            "memcached:///var/run/memcached.sock?weight=25",
            "/var/run/memcached.sock",
            0,
        ),
        (
            "memcached:///var/local/run/memcached.socket?weight=25",
            "/var/local/run/memcached.socket",
            0,
        ),
    ] {
        let client1 =
            memcached_adapter::create_connection(&Value::from(dsn), &PhpArray::new()).unwrap();
        let client2 = memcached_adapter::create_connection(
            &Value::Array(PhpArray::list([Value::from(dsn)])),
            &PhpArray::new(),
        )
        .unwrap();
        let client3 = memcached_adapter::create_connection(
            &Value::Array(PhpArray::list([Value::Array(PhpArray::list([
                Value::from(host),
                Value::Int(port),
            ]))])),
            &PhpArray::new(),
        )
        .unwrap();
        let expect = vec![(host.as_bytes().to_vec(), port)];
        assert_eq!(expect, hosts(&client1), "{dsn}");
        assert_eq!(expect, hosts(&client2), "{dsn}");
        assert_eq!(expect, hosts(&client3), "{dsn}");
    }
}

#[test]
fn testOptionsFromDsnWinOverAdditionallyPassedOptions() {
    let mut options = PhpArray::new();
    options.insert(memcached::OPT_RETRY_TIMEOUT, Value::Int(8));
    let client = memcached_adapter::create_connection(
        &Value::from("memcached://localhost:11222?retry_timeout=10"),
        &options,
    )
    .unwrap();

    assert_eq!(
        Value::Int(10),
        client.get_option(memcached::OPT_RETRY_TIMEOUT)
    );
}

#[test]
fn testOptionsFromDsnAndAdditionallyPassedOptionsAreMerged() {
    let mut options = PhpArray::new();
    options.insert(memcached::OPT_RETRY_TIMEOUT, Value::Int(8));
    let client = memcached_adapter::create_connection(
        &Value::from("memcached://localhost:11222?socket_recv_size=1&socket_send_size=2"),
        &options,
    )
    .unwrap();

    assert_eq!(
        Value::Int(1),
        client.get_option(memcached::OPT_SOCKET_RECV_SIZE)
    );
    assert_eq!(
        Value::Int(2),
        client.get_option(memcached::OPT_SOCKET_SEND_SIZE)
    );
    assert_eq!(
        Value::Int(8),
        client.get_option(memcached::OPT_RETRY_TIMEOUT)
    );
}

#[test]
fn testClear() {
    if available() {
        assert!(create_cache_pool(CLASS.as_bytes(), 0).clear());
    }
}

/// `getServerList()` with the types.
fn server_list(client: &Memcached) -> Vec<(Vec<u8>, i64, &'static str)> {
    client
        .get_server_list()
        .into_iter()
        .map(|s: Server| {
            let kind = s.kind();
            (s.host, s.port, kind)
        })
        .collect()
}

#[test]
fn testMultiServerDsn() {
    let dsn = "memcached:?host[localhost]&host[localhost:12345]&host[/some/memcached.sock:]=3";
    let client = memcached_adapter::create_connection(&Value::from(dsn), &PhpArray::new()).unwrap();
    assert_eq!(
        vec![
            (b"localhost".to_vec(), 11211, "TCP"),
            (b"localhost".to_vec(), 12345, "TCP"),
            (b"/some/memcached.sock".to_vec(), 0, "SOCKET"),
        ],
        server_list(&client)
    );

    let dsn = "memcached://localhost?host[foo.bar]=3";
    let client = memcached_adapter::create_connection(&Value::from(dsn), &PhpArray::new()).unwrap();
    assert_eq!(
        vec![
            (b"localhost".to_vec(), 11211, "TCP"),
            (b"foo.bar".to_vec(), 11211, "TCP")
        ],
        server_list(&client)
    );
}

#[test]
fn testKeyEncoding() {
    if !available() {
        return;
    }
    let reserved: &[u8] = b" \n\r\t\x0b\x0c\0";

    // random_int(0, PHP_INT_MAX): the process id and the time.
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let namespace = [
        reserved,
        format!("{}{nanos}", std::process::id()).as_bytes(),
    ]
    .concat();
    let pool = create_cache_pool(&namespace, 0);

    // 250 is Memcached's max key length, 7 bytes for prefix seed.
    let mut key = vec![b'%'; 250 - 7 - reserved.len() - namespace.len()];
    key.extend_from_slice(reserved);

    assert!(!pool.has_item(&key).unwrap());

    let mut item = pool.get_item(&key).unwrap();
    assert!(!item.is_hit());
    assert_eq!(key.as_slice(), item.get_key());

    assert!(pool.save(item.set(Value::from("foobar"))));

    assert!(pool.has_item(&key).unwrap());
    let item = pool.get_item(&key).unwrap();
    assert!(item.is_hit());
    assert_eq!(key.as_slice(), item.get_key());

    assert!(pool.delete_item(&key).unwrap());
    assert!(!pool.has_item(&key).unwrap());
}

/// `MemcachedAdapter::createConnection($dsn)`.
fn connection_of(query: &str) -> Result<memcached::Memcached, psr_cache::Throwable> {
    memcached_adapter::create_connection(
        &Value::from(format!("memcached://localhost:11222?{query}")),
        &PhpArray::new(),
    )
}

#[test]
fn testBooleanOptionsFromDsn() {
    let client = connection_of(
        "compression=true&libketama_compatible=true&tcp_nodelay=on&binary_protocol=yes&connect_timeout=500",
    )
    .unwrap();
    for (option, value) in [
        (memcached::OPT_COMPRESSION, Value::Bool(true)),
        (memcached::OPT_LIBKETAMA_COMPATIBLE, Value::Int(1)),
        (memcached::OPT_TCP_NODELAY, Value::Int(1)),
        (memcached::OPT_BINARY_PROTOCOL, Value::Int(1)),
        (memcached::OPT_CONNECT_TIMEOUT, Value::Int(500)),
    ] {
        assert_eq!(value, client.get_option(option), "{option}");
    }

    let client = connection_of("compression=false&libketama_compatible=0&tcp_nodelay=").unwrap();
    for (option, value) in [
        (memcached::OPT_COMPRESSION, Value::Bool(false)),
        (memcached::OPT_LIBKETAMA_COMPATIBLE, Value::Int(0)),
        (memcached::OPT_TCP_NODELAY, Value::Int(0)),
    ] {
        assert_eq!(value, client.get_option(option), "{option}");
    }
}

#[test]
fn testConstantNameOptionsFromDsn() {
    let client = connection_of("libketama_hash=md5&compression_type=zlib").unwrap();
    assert_eq!(
        Value::Int(memcached::HASH_MD5),
        client.get_option(memcached::OPT_LIBKETAMA_HASH)
    );
    let zlib = Value::Int(memcached::COMPRESSION_ZLIB);
    assert_eq!(zlib, client.get_option(memcached::OPT_COMPRESSION_TYPE));

    let client =
        connection_of(&format!("compression_type={}", memcached::COMPRESSION_ZLIB)).unwrap();
    assert_eq!(zlib, client.get_option(memcached::OPT_COMPRESSION_TYPE));
}

#[test]
fn testInvalidOptionsFromDsn() {
    for (query, name, kind) in [
        ("compression=ture", "compression", "a boolean"),
        (
            "libketama_compatible=2",
            "libketama_compatible",
            "a boolean",
        ),
        ("connect_timeout=1s", "connect_timeout", "an integer"),
        ("retry_timeout=", "retry_timeout", "an integer"),
        ("compression_type=foo", "compression_type", "an integer"),
    ] {
        assert_eq!(
            format!("Invalid Memcached DSN: parameter \"{name}\" must be {kind}."),
            connection_of(query).unwrap_err().to_string(),
            "{query}"
        );
    }
}

#[test]
fn testLongKeyWithSlashInHashedId() {
    if !available() {
        return;
    }
    let pool = cases::create_cache_pool::<Case>("testLongKeyWithSlashInHashedId");
    let key = [b'a'; 300];
    let mut item = pool.get_item(&key).unwrap();
    item.set(Value::from("foobar"));
    assert!(pool.save(&item));

    let item = pool.get_items(&[&key]).unwrap().pop().unwrap();
    assert!(item.is_hit());
    assert_eq!(Value::from("foobar"), item.get());
}

/// The client is asked if it is connected, where upstream's counts the calls
/// of `quit()`.
#[test]
fn testShutdownResetClosesTheConnections() {
    if !available() {
        return;
    }
    let client = Arc::new(
        memcached_adapter::create_connection(
            &Value::from(format!("memcached://{}", memcached_host())),
            &PhpArray::new(),
        )
        .unwrap(),
    );
    let namespace = format!("{CLASS}.shutdown");
    let cache = MemcachedAdapter::create(client.clone(), namespace.as_bytes(), 0, None).unwrap();
    let mut item = cache.get_item(b"foo").unwrap();
    item.set(Value::from("bar"));
    cache.save(&item);

    cache.reset();
    assert!(client.is_connected());

    cache.reset_with(true);
    assert!(!client.is_connected());

    assert_eq!(Value::from("bar"), cache.get_item(b"foo").unwrap().get());
}

#[test]
fn testClearWithClientPrefixPreservesUnrelatedKeys() {
    let Some(shared) = shared_client() else {
        return;
    };
    let client = memcached_adapter::create_connection(
        &Value::from(format!("memcached://{}", memcached_host())),
        &options(&[("binary_protocol", Value::Bool(false))]),
    )
    .unwrap();
    let id = std::process::id();
    let prefix = Value::from(format!("pool{id}"));
    client
        .set_option(memcached::OPT_PREFIX_KEY, &prefix)
        .unwrap();
    let pool = MemcachedAdapter::create(Arc::new(client), b"", 0, None).unwrap();
    let key = format!("unrelated{id}");
    assert!(shared.set(key.as_bytes(), &Value::from("saved"), 60));

    assert!(pool.clear());
    let kept = shared.get(key.as_bytes());
    shared.delete(key.as_bytes());
    assert_eq!(Some(Value::from("saved")), kept);
}

#[test]
fn testMultiServerDsnWithOptions() {
    let dsn = "memcached:?host[localhost]&host[localhost:12345]&retry_timeout=10&prefix_key=app_";
    let mut options = PhpArray::new();
    options.insert(memcached::OPT_RETRY_TIMEOUT, Value::Int(8));
    options.insert(memcached::OPT_CONNECT_TIMEOUT, Value::Int(500));
    let client = memcached_adapter::create_connection(&Value::from(dsn), &options).unwrap();

    assert_eq!(2, client.get_server_list().len());
    for (option, expected) in [
        (memcached::OPT_RETRY_TIMEOUT, Value::Int(10)),
        (memcached::OPT_PREFIX_KEY, Value::from("app_")),
        (memcached::OPT_CONNECT_TIMEOUT, Value::Int(500)),
    ] {
        assert_eq!(expected, client.get_option(option), "{option}");
    }
}

#[test]
fn testMultiServerDsnFollowedByAnotherDsn() {
    let servers = PhpArray::list([
        Value::from("memcached:?host[localhost]&host[localhost:12345]"),
        Value::from("memcached://127.0.0.1"),
    ]);
    let client =
        memcached_adapter::create_connection(&Value::Array(servers), &PhpArray::new()).unwrap();

    let servers: Vec<_> = server_list(&client)
        .into_iter()
        .map(|(host, port, _)| format!("{}:{port}", String::from_utf8_lossy(&host)))
        .collect();
    assert_eq!(
        ["127.0.0.1:11211", "localhost:11211", "localhost:12345"],
        servers[..]
    );
}
