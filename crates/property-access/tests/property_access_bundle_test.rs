//! Port of PropertyAccessBundleTest.php.
//!
//! Upstream: symfony/property-access Tests/PropertyAccessBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_property_access::bundle::PropertyAccessBundle;
use php2rs_rustfony_property_access::dependency_injection::{self, PropertyAccessorObject};
use php2rs_rustfony_property_access::{PathArg, PropertyAccessor, PropertyAccessorInterface as _};
use symfony_bundle_test::{TestKernel, get, public_aliases, registry, try_get};
use symfony_dependency_injection::class_metadata::ClassRegistry;
use symfony_dependency_injection::kernel::AbstractKernel;

fn classes(registry: &mut ClassRegistry) {
    symfony_cache::dependency_injection::register_classes(registry);
    symfony_property_info::dependency_injection::register_classes(registry);
    dependency_injection::register_classes(registry);
}

/// A booted `TestPropertyAccessKernel` with the bundle's `$config`.
fn boot(config: PhpArray) -> Arc<AbstractKernel<TestKernel>> {
    TestKernel::new(
        "Symfony\\Component\\PropertyAccess\\Tests\\TestPropertyAccessKernel",
        &registry(classes),
        || [Arc::new(PropertyAccessBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        container.extension("property_access", config.clone(), false)?;
        public_aliases(
            container,
            &[("test.property_accessor", "property_accessor")],
        )
    })
    .boot()
}

fn accessor(kernel: &Arc<AbstractKernel<TestKernel>>) -> Arc<PropertyAccessor> {
    PropertyAccessorObject::of(&get(kernel, "test.property_accessor")).unwrap()
}

/// `new PropertyAccessBundleSubject()`.
fn subject() -> Value {
    Value::new_object(GenericObject::new(
        "Symfony\\Component\\PropertyAccess\\Tests\\PropertyAccessBundleSubject",
        php_array!["foo" => "bar"],
    ))
}

#[test]
fn testPropertyAccessorIsRegisteredWithoutAnyCachePool() {
    let kernel = boot(PhpArray::new());

    try_get(&kernel, "cache.property_access").unwrap_err();
    assert_eq!(
        Value::from("bar"),
        accessor(&kernel)
            .get_value(&subject(), PathArg::from("foo"))
            .unwrap()
    );
}

#[test]
fn testConfigurationIsApplied() {
    let kernel = boot(php_array!["throw_exception_on_invalid_property_path" => false]);

    assert_eq!(
        Value::Null,
        accessor(&kernel)
            .get_value(&subject(), PathArg::from("unknown"))
            .unwrap()
    );
}
