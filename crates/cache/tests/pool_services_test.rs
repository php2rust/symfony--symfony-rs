//! The pools of `pool_services` as container services.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_cache::dependency_injection::{pool_of, register_classes, tag_aware_pool_of};
use psr_cache::CacheItemInterface as _;
use symfony_dependency_injection::class_metadata::ClassRegistry;

fn new(class: &str, arguments: &PhpArray) -> Result<Value, String> {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = format!("Symfony\\Component\\Cache\\Adapter\\{class}");
    let class = registry.class(&class).expect("the class");
    let constructor = class.constructor.as_ref().expect("the constructor");
    constructor
        .call(arguments)
        .map_err(|e| format!("{}: {}", e.class(), e.message()))
}

fn call(pool: &Value, method: &str, arguments: &[Value]) -> Value {
    let object = pool.as_object().expect("an object");
    assert!(object.methods().iter().any(|m| m == method), "{method}()");
    object
        .call_method(method, arguments)
        .expect("the method")
        .expect("no exception")
}

#[test]
fn a_proxy_adapter_wraps_a_pool_made_here() {
    let array = new("ArrayAdapter", &PhpArray::new()).expect("a pool");
    let proxy = new("ProxyAdapter", &php_array![array, "ns", 10]).expect("a pool");
    let pool = pool_of(&proxy).expect("a pool");
    let mut item = pool.get_item(b"key").expect("an item");
    item.set(Value::Int(3));
    assert!(pool.save(&item));
    assert_eq!(
        call(&proxy, "hasItem", &[Value::from("key")]),
        Value::Bool(true)
    );
    assert_eq!(call(&proxy, "clear", &[]), Value::Bool(true));
    assert_eq!(
        call(&proxy, "hasItem", &[Value::from("key")]),
        Value::Bool(false)
    );
    assert!(tag_aware_pool_of(&proxy).is_none());
    assert_eq!(
        new("ProxyAdapter", &php_array![1]).expect_err("no pool"),
        "TypeError: Symfony\\Component\\Cache\\Adapter\\ProxyAdapter::__construct(): Argument #1 ($pool) must be of type Psr\\Cache\\CacheItemPoolInterface, int given"
    );
}

#[cfg(feature = "pdo")]
#[test]
fn a_tag_aware_pdo_pool_invalidates_tags() {
    let file = std::env::temp_dir().join(format!("sf-pool-services-{}", std::process::id()));
    let options = php_array!["db_table" => "pool", "db_tags_table" => "pool_tags"];
    let pool = new(
        "PdoTagAwareAdapter",
        &php_array![format!("sqlite:{}", file.display()), "ns", 0, options],
    )
    .expect("a pool");
    let object = pool.as_object().expect("an object");
    assert!(object.instance_of("Symfony\\Component\\Cache\\Adapter\\TagAwareAdapterInterface"));
    let adapter = pool_of(&pool).expect("a pool");
    let mut item = adapter.get_item(b"key").expect("an item");
    item.set(Value::Int(3));
    symfony_cache_contracts::ItemInterface::tag(&mut item, &Value::from("tag")).expect("a tag");
    assert!(adapter.save(&item));
    assert_eq!(
        call(&pool, "invalidateTags", &[php_array!["tag"].into()]),
        Value::Bool(true)
    );
    assert!(!adapter.has_item(b"key").expect("no exception"));
    let tag_aware = tag_aware_pool_of(&pool).expect("a tag-aware pool");
    assert!(tag_aware.invalidate_tags(&[b"tag"]).expect("no exception"));
    drop((adapter, tag_aware, pool));
    std::fs::remove_file(file).expect("the database");
}

#[cfg(feature = "redis")]
#[test]
fn a_tag_aware_redis_pool_needs_a_connection() {
    assert_eq!(
        new("RedisTagAwareAdapter", &php_array!["redis://localhost"]).expect_err("no connection"),
        "TypeError: Symfony\\Component\\Cache\\Adapter\\RedisTagAwareAdapter::__construct(): Argument #1 ($redis) must be of type Redis|Relay\\Relay|Relay\\Cluster|RedisArray|RedisCluster|Predis\\ClientInterface, string given"
    );
}

/// `AbstractAdapter::$method(...$arguments)`, as a container calls a
/// factory.
#[cfg(any(feature = "pdo", feature = "memcached", feature = "mongodb"))]
fn factory(method: &str, arguments: &PhpArray) -> Value {
    let mut registry = ClassRegistry::new();
    register_classes(&mut registry);
    let class = registry
        .class("Symfony\\Component\\Cache\\Adapter\\AbstractAdapter")
        .expect("the class");
    let method = class.methods.iter().find(|m| m.name == method);
    let implementation = method.and_then(|m| m.implementation.as_ref());
    implementation
        .expect("the factory")
        .call(arguments)
        .unwrap_or_else(|e| panic!("{}: {}", e.class(), e.message()))
}

#[cfg(feature = "pdo")]
#[test]
fn a_pdo_connection_is_a_service() {
    let connection = factory(
        "createConnection",
        &php_array!["sqlite::memory:", php_array!["lazy" => false]],
    );
    assert_eq!("PDO", connection.as_object().expect("an object").class());
    let pool = factory("createAdapter", &php_array![connection, "ns"]);
    let adapter = pool_of(&pool).expect("a pool");
    let mut item = adapter.get_item(b"key").expect("an item");
    item.set(Value::Int(3));
    assert!(adapter.save(&item));
    assert!(adapter.has_item(b"key").expect("no exception"));
}

/// These two connect when a pool uses them.
#[rstest::rstest]
#[cfg_attr(
    feature = "memcached",
    case("memcached://localhost", "Memcached", "MemcachedAdapter")
)]
#[cfg_attr(
    feature = "mongodb",
    case("mongodb://localhost/app", "MongoDB\\Collection", "MongoDbAdapter")
)]
#[cfg(any(feature = "memcached", feature = "mongodb"))]
fn a_connection_is_a_service(#[case] dsn: &str, #[case] class: &str, #[case] adapter: &str) {
    let connection = factory("createConnection", &php_array![dsn]);
    assert_eq!(class, connection.as_object().expect("an object").class());
    let pool = factory("createAdapter", &php_array![connection.clone(), "ns"]);
    assert!(pool_of(&pool).is_some());
    let pool = new(adapter, &php_array![connection, "ns"]).expect("a pool");
    assert!(pool_of(&pool).is_some());
}
