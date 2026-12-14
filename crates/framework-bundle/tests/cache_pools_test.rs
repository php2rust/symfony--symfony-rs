//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\CachePoolsTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `CachePools`
//! test case (`functional_app`). The expected values are what PHP gave
//! (`cache_pools_runs` of `data/functional/CachePools.json`): the class of
//! each pool, the hits of `doTestCachePools()` and its `assertSame()`s of
//! the pools inside the `TagAwareAdapter`s. `testRedisCachePools` and
//! `testRedisCustomCachePools` need a Redis server at `REDIS_HOST` and are
//! skipped without one, as upstream's are; PHP recorded them on phpredis
//! (`data/functional/CachePoolsRedis.json`).
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CachePoolsTest.php
#![allow(non_snake_case)]

use php_value::{Key, PhpArray, Value, php_array};
use psr_cache::CacheItemInterface as _;
use serde_json::Value as Json;
use symfony_cache::dependency_injection::pool_of;
use symfony_cache::php_redis;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\CachePoolsTest";

/// `TagAwareAdapter::class`.
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";

/// What PHP gave for `doTestCachePools()` of the default config.
fn recorded() -> &'static Json {
    &data("CachePools").expect("recorded")["kernels"]["config.yml"]["cache_pools_runs"]
}

/// What PHP gave for `doTestCachePools()` of the Redis config `config`.
fn recorded_redis(config: &str) -> &'static Json {
    &data("CachePoolsRedis").expect("recorded")["kernels"][config]["cache_pools_runs"]
}

/// `skipIfRedisUnavailable()`: whether a Redis server answers at
/// `getenv('REDIS_HOST')` (an unset variable connects to nothing).
fn redis_available() -> bool {
    let Ok(host) = std::env::var("REDIS_HOST") else {
        eprintln!("REDIS_HOST is not set: the Redis tests are skipped");
        return false;
    };
    let (name, port) = host
        .split_once(':')
        .map_or((host.as_str(), 6379), |(h, p)| {
            (h, p.parse().unwrap_or(6379))
        });
    let connected = php_redis::Redis::new()
        .connect(php_redis::ConnectParams {
            host: name.to_owned(),
            port,
            timeout: 2.0,
            read_timeout: 0.0,
            auth: None,
        })
        .is_ok();
    if !connected {
        eprintln!("{host}: no Redis server; the Redis tests are skipped");
    }
    connected
}

/// `$container->get($id)` of the test container.
fn get(case: &Case, id: &str) -> Value {
    let Value::Object(container) = case.get_container().expect("getContainer") else {
        panic!("the test container is an object");
    };
    container
        .call_method("get", &[Value::from(id)])
        .expect("get()")
        .unwrap_or_else(|e| panic!("{id}: {e:?}"))
}

/// `((array) $pool)["\0TagAwareAdapter\0$name"]`.
fn private(pool: &Value, name: &str) -> Value {
    let object = pool.as_object().expect("an object");
    object
        .properties()
        .get(&Key::from_bytes(
            format!("\0{TAG_AWARE_ADAPTER}\0{name}").as_bytes(),
        ))
        .cloned()
        .unwrap_or_else(|| panic!("no property {name}"))
}

/// `doTestCachePools($options, $adapterClass)`, as values to compare
/// with [`recorded()`].
fn do_test_cache_pools(case: &Case, options: PhpArray, adapter_class: &str) -> Json {
    let mut options = options;
    options.insert("test_case", Value::from("CachePools"));
    case.boot_kernel(&options).expect("bootKernel");
    let mut classes = serde_json::Map::new();
    let mut services = std::collections::HashMap::new();
    for id in [
        "cache.pool1",
        "cache.pool2",
        "cache.pool4",
        "cache.pool5",
        "cache.pool6",
        "cache.pool7",
    ] {
        let pool = get(case, id);
        let object = pool.as_object().expect("an object");
        classes.insert(id.to_owned(), Json::from(object.class()));
        services.insert(id, pool);
    }
    let pool1_value = &services["cache.pool1"];
    assert!(
        pool1_value
            .as_object()
            .expect("an object")
            .instance_of(adapter_class)
    );
    let pool1 = pool_of(pool1_value).expect("a pool");
    let key = b"foobar";
    pool1.delete_item(key).expect("deleteItem");
    let mut item = pool1.get_item(key).expect("getItem");
    let mut hits = vec![item.is_hit()];
    item.set(Value::from("baz"));
    pool1.save(&item);
    let item = pool1.get_item(key).expect("getItem");
    hits.push(item.is_hit());
    let pool2 = pool_of(&services["cache.pool2"]).expect("a pool");
    pool2.save(&item);
    hits.push(pool2.get_item(key).expect("getItem").is_hit());

    let pool4 = &services["cache.pool4"];
    let pool5 = &services["cache.pool5"];
    let pool6 = &services["cache.pool6"];
    serde_json::json!({
        "classes": classes,
        "hits": hits,
        "pool4_tags_is_its_pool": private(pool4, "pool").identical(&private(pool4, "tags")),
        "pool5_tags_is_pool2": services["cache.pool2"].identical(&private(pool5, "tags")),
        "pool6_tags_is_pool4_pool": private(pool4, "pool").identical(&private(pool6, "tags")),
    })
}

#[test]
fn testCachePools() {
    with_test_case(CLASS, "testCachePools", |case| {
        let actual = do_test_cache_pools(
            case,
            PhpArray::new(),
            "Symfony\\Component\\Cache\\Adapter\\AdapterInterface",
        );
        assert_eq!(&actual, recorded());
        // assertNotInstanceof(TagAwareAdapter::class, $pool7)
        assert!(
            !get(case, "cache.pool7")
                .as_object()
                .expect("an object")
                .instance_of(TAG_AWARE_ADAPTER)
        );
    });
}

/// `RedisAdapter::class`.
const REDIS_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\RedisAdapter";

/// `doTestCachePools()` of a Redis config, with PHP's recording and the
/// last assertion.
fn redis_cache_pools(test: &str, root_config: &str, environment: &str) {
    if !redis_available() {
        return;
    }
    with_test_case(CLASS, test, |case| {
        let actual = do_test_cache_pools(
            case,
            php_array!["root_config" => root_config, "environment" => environment],
            REDIS_ADAPTER,
        );
        assert_eq!(&actual, recorded_redis(root_config));
        assert!(
            !get(case, "cache.pool7")
                .as_object()
                .expect("an object")
                .instance_of(TAG_AWARE_ADAPTER)
        );
    });
}

#[test]
fn testRedisCachePools() {
    redis_cache_pools("testRedisCachePools", "redis_config.yml", "redis_cache");
}

#[test]
fn testRedisCustomCachePools() {
    redis_cache_pools(
        "testRedisCustomCachePools",
        "redis_custom_config.yml",
        "custom_redis_cache",
    );
}
