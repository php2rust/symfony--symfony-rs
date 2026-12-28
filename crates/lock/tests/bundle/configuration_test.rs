//! Port of ConfigurationTest.php.
//!
//! Upstream: symfony/lock Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_lock::bundle::LockBundle;
use rstest::rstest;
use symfony_bundle_test::process;

fn advisory() -> PhpArray {
    php_array!["service_id" => "my_connection", "advisory" => true]
}

fn table_based() -> PhpArray {
    php_array!["service_id" => "my_connection", "advisory" => false]
}

fn processed(config: impl Into<Value>) -> PhpArray {
    process(LockBundle, "lock", vec![config.into()]).unwrap()
}

#[rstest]
#[case(Value::Null, php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(PhpArray::new(), php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(true, php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(false, php_array!["enabled" => false, "resources" => PhpArray::new()])]
#[case(php_array!["enabled" => true], php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(php_array!["enabled" => false], php_array!["enabled" => false, "resources" => PhpArray::new()])]
#[case("flock", php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["flock", "semaphore"], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["foo" => "flock", "bar" => "semaphore"], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["foo" => php_array!["flock", "semaphore"], "bar" => "semaphore"], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["default" => "flock"], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, 0 => "flock"], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, 0 => php_array!["flock", "semaphore"]], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["enabled" => false, "foo" => "flock", "bar" => "semaphore"], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "foo" => php_array!["flock", "semaphore"]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["enabled" => false, "default" => "flock"], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["resources" => "flock"], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["resources" => php_array!["flock", "semaphore"]], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["resources" => php_array!["foo" => "flock", "bar" => "semaphore"]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => "semaphore"]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["resources" => php_array!["default" => "flock"]], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, "resources" => "flock"], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["flock", "semaphore"]], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["foo" => "flock", "bar" => "semaphore"]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => "semaphore"]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["default" => "flock"]], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["resource" => php_array!["flock"]], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["resource" => php_array!["flock", php_array!["name" => "foo", "value" => "semaphore"]]], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock"], "foo" => php_array!["semaphore"]]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "flock"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock"]]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "foo", "value" => "semaphore"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "bar", "value" => "semaphore"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "foo", "value" => "semaphore"], php_array!["name" => "bar", "value" => "semaphore"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array!["flock"]], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array!["flock", php_array!["name" => "foo", "value" => "semaphore"]]], php_array!["enabled" => false, "resources" => php_array!["default" => php_array!["flock"], "foo" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "flock"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "foo", "value" => "semaphore"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock", "semaphore"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "bar", "value" => "semaphore"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "flock"], php_array!["name" => "foo", "value" => "semaphore"], php_array!["name" => "bar", "value" => "semaphore"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array!["flock", "semaphore"], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["service_id" => "my_connection"], php_array!["enabled" => true, "resources" => php_array!["default" => php_array![table_based()]]])]
#[case(advisory(), php_array!["enabled" => true, "resources" => php_array!["default" => php_array![advisory()]]])]
#[case(php_array!["advisory" => true, "service_id" => "my_connection"], php_array!["enabled" => true, "resources" => php_array!["default" => php_array![advisory()]]])]
#[case(php_array![advisory()], php_array!["enabled" => true, "resources" => php_array!["default" => php_array![advisory()]]])]
#[case(php_array!["flock", advisory()], php_array!["enabled" => true, "resources" => php_array!["default" => php_array!["flock", advisory()]]])]
#[case(php_array!["foo" => advisory()], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array![advisory()]]])]
#[case(php_array!["foo" => php_array![advisory()]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array![advisory()]]])]
#[case(php_array!["foo" => php_array!["flock", advisory()], "bar" => "semaphore"], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", advisory()], "bar" => php_array!["semaphore"]]])]
#[case(php_array!["resources" => advisory()], php_array!["enabled" => true, "resources" => php_array!["default" => php_array![advisory()]]])]
#[case(php_array!["resources" => php_array!["foo" => advisory()]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array![advisory()]]])]
#[case(php_array!["resources" => php_array!["foo" => php_array!["flock", advisory()]]], php_array!["enabled" => true, "resources" => php_array!["foo" => php_array!["flock", advisory()]]])]
#[case(php_array!["enabled" => false, "foo" => advisory()], php_array!["enabled" => false, "resources" => php_array!["foo" => php_array![advisory()]]])]
fn testValidLockConfiguration(#[case] config: impl Into<Value>, #[case] expected: PhpArray) {
    // assertEquals() does not compare the order of the keys.
    let mut processed = processed(config);
    let mut expected = expected;
    for config in [&mut processed, &mut expected] {
        config.ksort();
    }
    assert_eq!(Value::Array(expected), Value::Array(processed));
}

#[rstest]
#[case(
    php_array!["foo" => php_array!["advisory" => true]],
    r#"Invalid configuration for path "lock.resources.foo.0": A lock store must be a string or an array with a "service_id" string and an optional "advisory" boolean, got {"service_id":null,"advisory":true}."#,
)]
#[case(
    php_array!["foo" => php_array!["service_id" => "my_connection", "advisory" => "yes"]],
    r#"Invalid configuration for path "lock.resources.foo.0": A lock store must be a string or an array with a "service_id" string and an optional "advisory" boolean, got {"service_id":"my_connection","advisory":"yes"}."#,
)]
#[case(
    php_array!["foo" => php_array!["service_id" => "my_connection", "store" => "postgresql_advisory"]],
    r#"Invalid configuration for path "lock.resources.foo.0": A lock store must be a string or an array with a "service_id" string and an optional "advisory" boolean, got {"service_id":"my_connection","advisory":false,"store":"postgresql_advisory"}."#,
)]
fn testInvalidLockConfiguration(#[case] config: PhpArray, #[case] message: &str) {
    let e = process(LockBundle, "lock", vec![Value::Array(config)]).unwrap_err();

    assert_eq!(
        "Symfony\\Component\\Config\\Definition\\Exception\\InvalidConfigurationException",
        e.class().name()
    );
    assert!(e.to_string().contains(message), "{e}");
}

#[test]
fn testLockMergeConfigs() {
    let config = process(
        LockBundle,
        "lock",
        vec![
            Value::Array(php_array!["payload" => "flock"]),
            Value::Array(php_array!["payload" => "semaphore"]),
        ],
    )
    .unwrap();

    assert_eq!(
        php_array!["resources" => php_array!["payload" => php_array!["semaphore"]], "enabled" => true],
        config
    );
}

#[test]
fn testLockCanBeDisabled() {
    let processed = processed(php_array!["enabled" => false]);

    assert_eq!(
        Some(&Value::Bool(false)),
        processed.get(&Key::from("enabled"))
    );
}

#[test]
fn testResourceNamesWithDashesAreNotNormalized() {
    for config in [
        php_array!["my-resource" => "flock"],
        php_array!["resources" => php_array!["my-resource" => "flock"]],
    ] {
        let processed = processed(config);
        let resources = processed
            .get(&Key::from("resources"))
            .and_then(Value::as_array)
            .unwrap();
        assert_eq!(
            vec![&Key::from("my-resource")],
            resources.keys().collect::<Vec<_>>()
        );
    }
}
