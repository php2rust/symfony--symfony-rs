//! Port of `RegisterFlysystemStoragesPassTest`.
//!
//! Upstream: symfony/flysystem-key-management Tests/DependencyInjection/RegisterFlysystemStoragesPassTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_flysystem_key_management::dependency_injection::RegisterFlysystemStoragesPass;
use symfony_dependency_injection::compiler::CompilerPassInterface as _;
use symfony_dependency_injection::{ContainerBuilder, Definition};

const TAG: &str = "key_management.flysystem";

/// The tag of the service `id` with these tags, after the pass.
#[track_caller]
fn assert_tag(expected: &PhpArray, id: &str, tags: &[(&str, PhpArray)]) {
    let mut container = ContainerBuilder::new();
    let definition = Definition::new(Some("stdClass"), php_array![]);
    for (name, attributes) in tags {
        definition.add_tag(name, attributes.clone());
    }
    let definition = container.set_definition(id, definition).unwrap();
    RegisterFlysystemStoragesPass
        .process(&mut container)
        .unwrap();

    assert_eq!(definition.tag(TAG), *expected);
}

/// `[['key' => $key]]`.
fn key(key: &str) -> PhpArray {
    php_array![Value::Array(php_array!["key" => key])]
}

fn storage() -> (&'static str, PhpArray) {
    ("flysystem.storage", php_array!["storage" => "keys.storage"])
}

#[test]
fn testAStorageBecomesReachableUnderTheNameTheBundleGaveIt() {
    assert_tag(&key("keys.storage"), "keys.storage", &[storage()]);
}

#[test]
fn testAStorageWithoutTheAttributeFallsBackToItsServiceId() {
    assert_tag(
        &key("app.storage"),
        "app.storage",
        &[("flysystem.storage", php_array![])],
    );
}

#[test]
fn testAStorageTaggedByHandIsLeftAlone() {
    assert_tag(
        &key("vault"),
        "keys.storage",
        &[storage(), (TAG, php_array!["key" => "vault"])],
    );
}

#[test]
fn testAContainerWithoutFlysystemIsLeftUntouched() {
    assert_tag(&php_array![], "app.service", &[]);
}
