//! Tests/Loader/Configurator/AppReferenceTest.php at
//! symfony/dependency-injection 7e8d8611. `assertSame()` of arrays
//! compares keys, order and values.
//!
//! Upstream: symfony/dependency-injection Tests/Loader/Configurator/AppReferenceTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_dependency_injection::loader::configurator::AppReference;

/// `array_replace_recursive($base, $replacement)`.
fn array_replace_recursive(base: &PhpArray, replacement: &PhpArray) -> PhpArray {
    let mut out = base.clone();
    for (k, v) in replacement.iter() {
        let merged = match (out.get(k), v) {
            (Some(Value::Array(a)), Value::Array(b)) => Value::Array(array_replace_recursive(a, b)),
            _ => v.clone(),
        };
        out.insert(k.clone(), merged);
    }
    out
}

/// `assertSame()` of two arrays.
#[track_caller]
fn assert_same(expected: &PhpArray, actual: &PhpArray) {
    assert!(
        Value::Array(expected.clone()).identical(&Value::Array(actual.clone())),
        "expected {expected:?}, got {actual:?}"
    );
}

fn defaults() -> PhpArray {
    php_array!["_defaults" => php_array!["autowire" => true, "autoconfigure" => true]]
}

#[test]
fn testConfigWithBasicServices() {
    let config = php_array![
        "services" => php_array![
            "App\\" => php_array!["resource" => "../src/"],
            "my_service" => php_array!["class" => "MyClass"],
        ],
    ];

    let result = AppReference::config(config.clone());

    let config = array_replace_recursive(&php_array!["services" => defaults()], &config);

    assert_same(&config, &result);
}

#[test]
fn testConfigWithWhenEnv() {
    let config = php_array![
        "services" => php_array![
            "App\\" => php_array!["resource" => "../src/"],
        ],
        "when@dev" => php_array![
            "services" => php_array![
                "dev_service" => php_array!["class" => "DevClass"],
            ],
        ],
    ];

    let result = AppReference::config(config.clone());

    let config = array_replace_recursive(
        &php_array![
            "services" => defaults(),
            "when@dev" => php_array!["services" => defaults()],
        ],
        &config,
    );

    assert_same(&config, &result);
}

#[test]
fn testConfigWithoutServices() {
    let config = php_array![
        "parameters" => php_array!["app.name" => "My App"],
        "framework" => php_array!["secret" => "secret"],
    ];

    let result = AppReference::config(config.clone());

    assert_same(&config, &result);
}

#[test]
fn testConfigWithExistingDefaults() {
    let config = php_array![
        "services" => php_array![
            "_defaults" => php_array!["autowire" => false, "autoconfigure" => false],
            "App\\" => php_array!["resource" => "../src/"],
        ],
        "when@dev" => php_array![
            "services" => php_array![
                "_defaults" => php_array!["autowire" => false, "autoconfigure" => false],
                "dev_service" => php_array!["class" => "DevClass"],
            ],
        ],
    ];

    let result = AppReference::config(config.clone());

    assert_same(&config, &result);
}

#[test]
fn testConfigWithWhenEnvWithoutServices() {
    let config = php_array![
        "services" => php_array![
            "App\\" => php_array!["resource" => "../src/"],
        ],
        "when@dev" => php_array![
            "parameters" => php_array!["app.debug" => true],
        ],
    ];

    let result = AppReference::config(config.clone());

    let config = array_replace_recursive(&php_array!["services" => defaults()], &config);

    assert_same(&config, &result);
}
