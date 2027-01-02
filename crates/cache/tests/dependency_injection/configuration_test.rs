//! Port of Symfony\Component\Cache\Tests\DependencyInjection\ConfigurationTest.php.
//!
//! Upstream: symfony/cache Tests/DependencyInjection/ConfigurationTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, json, php_array};
use php2rs_rustfony_cache::bundle::CacheBundle;
use rstest::rstest;
use symfony_bundle_test::assert_invalid_configuration;
use symfony_config::definition::dumper::JsonSchemaDumper;
use symfony_config::definition::{Configuration, ConfigurationInterface as _};
use symfony_yaml::schema::{SchemaValidator, SchemaValidatorInterface as _};

const CANNOT_BE_COMBINED: &str = "The \"cache.app\" and \"cache.default_provider\" options cannot be used together, the adapter is deduced from the DSN.";

/// `processConfiguration($this->configuration(), $configs)`.
fn process_all(configs: Vec<PhpArray>) -> Result<PhpArray, symfony_config::Error> {
    symfony_bundle_test::process(
        CacheBundle,
        "cache",
        configs.into_iter().map(Value::Array).collect(),
    )
}

/// `process($config)`.
fn process(config: PhpArray) -> Result<PhpArray, symfony_config::Error> {
    process_all(vec![config])
}

/// `$config[$name]`.
fn option(config: &PhpArray, name: &str) -> Value {
    config.get(&Key::from(name)).cloned().unwrap()
}

/// `$config['pools']`.
fn pools(config: &PhpArray) -> PhpArray {
    option(config, "pools").as_array().cloned().unwrap()
}

#[test]
fn testDefaultConfig() {
    assert_eq!(
        php_array![
            "prefix_seed" => "_%kernel.project_dir%.%kernel.container_class%",
            "app" => "cache.adapter.filesystem",
            "system" => "cache.adapter.system",
            "directory" => "%kernel.share_dir%/pools/app",
            "default_redis_provider" => "redis://localhost",
            "default_valkey_provider" => "valkey://localhost",
            "default_memcached_provider" => "memcached://localhost",
            "default_doctrine_dbal_provider" => "database_connection",
            "default_pdo_provider" => Value::Null,
            "default_mongodb_provider" => "mongodb://localhost/app",
            "pools" => PhpArray::new(),
        ],
        process(PhpArray::new()).unwrap()
    );
}

#[test]
fn testAppAndDefaultProviderCannotBeCombined() {
    assert_invalid_configuration(
        CANNOT_BE_COMBINED,
        process(php_array![
            "app" => "cache.adapter.redis",
            "default_provider" => "redis://localhost",
        ]),
    );
}

#[test]
fn testAppAndDefaultProviderCannotBeCombinedAcrossFiles() {
    assert_invalid_configuration(
        CANNOT_BE_COMBINED,
        process_all(vec![
            php_array!["app" => "cache.adapter.redis"],
            php_array!["default_provider" => "redis://localhost"],
        ]),
    );
}

#[test]
fn testAppSetToItsDefaultValueStillConflictsWithDefaultProvider() {
    assert_invalid_configuration(
        CANNOT_BE_COMBINED,
        process(php_array![
            "app" => "cache.adapter.filesystem",
            "default_provider" => "redis://localhost",
        ]),
    );
}

#[test]
fn testDefaultProviderAloneIsAllowed() {
    let config = process(php_array!["default_provider" => "redis://localhost"]).unwrap();

    assert_eq!(
        Value::from("redis://localhost"),
        option(&config, "default_provider")
    );
}

#[test]
fn testAppAloneIsAllowed() {
    let config = process(php_array!["app" => "cache.adapter.redis"]).unwrap();

    assert_eq!(Value::from("cache.adapter.redis"), option(&config, "app"));
}

#[test]
fn testAppAndSystemAreReservedPoolNames() {
    assert_invalid_configuration(
        "\"cache.app\" and \"cache.system\" are reserved names",
        process(php_array!["pools" => php_array![
            "cache.app" => php_array!["adapters" => php_array!["cache.adapter.array"]],
        ]]),
    );
}

#[test]
fn testPoolNamesWithDashesAreNotNormalized() {
    let config = process(php_array!["pools" => php_array![
        "cache.my-pool" => php_array!["adapters" => php_array!["cache.adapter.array"]],
        "my-other-pool" => Value::Null,
    ]])
    .unwrap();

    assert_eq!(
        vec![Key::from("cache.my-pool"), Key::from("my-other-pool")],
        pools(&config).keys().cloned().collect::<Vec<_>>()
    );
}

#[test]
fn testAdapterProvidersWithDashesAreNotNormalized() {
    let config = process(php_array!["pools" => php_array![
        "cache.pool" => php_array!["adapters" => php_array!["app.my-provider" => "cache.adapter.redis"]],
    ]])
    .unwrap();

    let pool = option(&pools(&config), "cache.pool")
        .as_array()
        .cloned()
        .unwrap();
    assert_eq!(
        Value::Array(php_array!["app.my-provider" => "cache.adapter.redis"]),
        option(&pool, "adapters")
    );
}

/// `provideConfigsForTheJsonSchema()`.
#[rstest]
#[case::names(
    php_array!["foo" => php_array!["adapters" => php_array!["cache.adapter.array", "cache.adapter.apcu"]]],
    true
)]
#[case::name_and_provider(
    php_array!["foo" => php_array!["adapters" => php_array![
        "cache.adapter.array",
        php_array!["name" => "cache.adapter.redis", "provider" => "redis://localhost"],
    ]]],
    true
)]
#[case::unknown_option_of_the_pool(
    php_array!["foo" => php_array!["adaptors" => PhpArray::new()]],
    false
)]
fn testTheJsonSchemaAcceptsTheDocumentedShapes(#[case] pools: PhpArray, #[case] valid: bool) {
    let tree = Configuration::new(Arc::new(CacheBundle), None, "cache")
        .get_config_tree_builder()
        .unwrap()
        .build_tree()
        .unwrap();
    let schema = JsonSchemaDumper::default()
        .dump(&tree, &PhpArray::new())
        .unwrap();
    let schema = json::encode(&Value::Array(schema), 0, 512).unwrap();
    let directory = tempfile::tempdir().unwrap();
    let schema_file = directory.path().join("schema.json");
    std::fs::write(&schema_file, schema.json.unwrap()).unwrap();

    let errors = SchemaValidator::new()
        .validate(
            &Value::Array(php_array!["pools" => pools]),
            &schema_file.to_string_lossy().into_owned().into(),
            None,
        )
        .unwrap();
    assert_eq!(valid, errors.is_empty(), "{errors:?}");
}
