//! Port of ConfigurationTest.php.
//!
//! Upstream: symfony/semaphore Tests/DependencyInjection/ConfigurationTest.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_semaphore::bundle::SemaphoreBundle;
use rstest::rstest;
use symfony_bundle_test::process;

fn processed(config: impl Into<Value>) -> PhpArray {
    process(SemaphoreBundle, "semaphore", vec![config.into()]).unwrap()
}

#[rstest]
#[case(Value::Null, php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(PhpArray::new(), php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(true, php_array!["enabled" => true, "resources" => PhpArray::new()])]
#[case(false, php_array!["enabled" => false, "resources" => PhpArray::new()])]
#[case(php_array!["enabled" => false], php_array!["enabled" => false, "resources" => PhpArray::new()])]
#[case("redis://default", php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["foo" => "redis://foo", "bar" => "redis://bar"], php_array!["enabled" => true, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]])]
#[case(php_array!["default" => "redis://default"], php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["enabled" => false, 0 => "redis://default"], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["enabled" => false, "foo" => "redis://foo", "bar" => "redis://bar"], php_array!["enabled" => false, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]])]
#[case(php_array!["enabled" => false, "default" => "redis://default"], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["resources" => "redis://default"], php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]], php_array!["enabled" => true, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]])]
#[case(php_array!["resources" => php_array!["default" => "redis://default"]], php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resources" => "redis://default"], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]], php_array!["enabled" => false, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]])]
#[case(php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["resource" => php_array!["redis://default"]], php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["resource" => php_array!["redis://default", php_array!["name" => "foo", "value" => "redis://default"]]], php_array!["enabled" => true, "resources" => php_array!["default" => "redis://default", "foo" => "redis://default"]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "redis://default"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => "redis://default"]])]
#[case(php_array!["resource" => php_array![php_array!["name" => "foo", "value" => "redis://default"], php_array!["name" => "bar", "value" => "redis://default"]]], php_array!["enabled" => true, "resources" => php_array!["foo" => "redis://default", "bar" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resource" => php_array!["redis://default"]], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resource" => php_array!["redis://default", php_array!["name" => "foo", "value" => "redis://default"]]], php_array!["enabled" => false, "resources" => php_array!["default" => "redis://default", "foo" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "redis://default"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => "redis://default"]])]
#[case(php_array!["enabled" => false, "resource" => php_array![php_array!["name" => "foo", "value" => "redis://foo"], php_array!["name" => "bar", "value" => "redis://bar"]]], php_array!["enabled" => false, "resources" => php_array!["foo" => "redis://foo", "bar" => "redis://bar"]])]
fn testValidSemaphoreConfiguration(#[case] config: impl Into<Value>, #[case] expected: PhpArray) {
    // assertEquals() does not compare the order of the keys.
    let mut processed = processed(config);
    let mut expected = expected;
    for config in [&mut processed, &mut expected] {
        config.ksort();
    }
    assert_eq!(Value::Array(expected), Value::Array(processed));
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
