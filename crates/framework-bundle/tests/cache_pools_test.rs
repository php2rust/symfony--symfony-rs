//! Port of Symfony\Bundle\FrameworkBundle\Tests\Functional\CachePoolsTest.php.
//!
//! The kernel is upstream's functional `AppKernel` with the `CachePools`
//! test case (`functional_app`). The expected values are what PHP gave
//! (`cache_pools_runs` of `data/functional/CachePools.json`): the class of
//! each pool, the hits of `doTestCachePools()` and its `assertSame()`s of
//! the pools inside the `TagAwareAdapter`s. `testRedisCachePools` and
//! `testRedisCustomCachePools` need a Redis server: not ported.
//!
//! Upstream: symfony/framework-bundle Tests/Functional/CachePoolsTest.php
#![allow(non_snake_case)]

use php_value::{Key, Value, php_array};
use psr_cache::CacheItemInterface as _;
use serde_json::Value as Json;
use symfony_cache::dependency_injection::pool_of;

use super::functional_app::{Case, data, with_test_case};

const CLASS: &str = "Symfony\\Bundle\\FrameworkBundle\\Tests\\Functional\\CachePoolsTest";

/// `TagAwareAdapter::class`.
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";

/// What PHP gave for `doTestCachePools()` of the default config.
fn recorded() -> &'static Json {
    &data("CachePools").expect("recorded")["kernels"]["config.yml"]["cache_pools_runs"]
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

/// `doTestCachePools([], AdapterInterface::class)`, as values to compare
/// with [`recorded()`].
fn do_test_cache_pools(case: &Case) -> Json {
    case.boot_kernel(&php_array!["test_case" => "CachePools"])
        .expect("bootKernel");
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
            .instance_of("Symfony\\Component\\Cache\\Adapter\\AdapterInterface")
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
        let actual = do_test_cache_pools(case);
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
