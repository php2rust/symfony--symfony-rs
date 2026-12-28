//! Port of TypeInfoBundleTest.php.
//!
//! Upstream: symfony/type-info Tests/TypeInfoBundleTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, php_array};
use php2rs_rustfony_type_info::Type;
use php2rs_rustfony_type_info::bundle::TypeInfoBundle;
use php2rs_rustfony_type_info::reflection::Subject;
use php2rs_rustfony_type_info::services::{self, TYPE_RESOLVER_INTERFACE, resolver_of};
use php2rs_rustfony_type_info::type_resolver::TypeResolverInterface;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, public_aliases, registry};
use symfony_dependency_injection::class_metadata::ClassMetadata;

use crate::common::{TestResult, class};

const DUMMY: &str = "Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\DummyWithConfiguredTypeAlias";

/// `$kernel->getContainer()->get('test.type_info.resolver')` of a booted
/// `TestTypeInfoKernel`.
fn resolver() -> Arc<dyn TypeResolverInterface> {
    let kernel = TestKernel::new(
        "Symfony\\Component\\TypeInfo\\Tests\\TestTypeInfoKernel",
        &registry(|registry| {
            services::register_classes(registry);
            // phpstan/phpdoc-parser is installed
            registry.add_class(ClassMetadata::class(
                "PHPStan\\PhpDocParser\\Parser\\PhpDocParser",
            ));
        }),
        || [Arc::new(TypeInfoBundle::bundle()) as _],
    )
    .with_configuration(|container| {
        container.extension(
            "type_info",
            php_array!["aliases" => php_array!["CustomAlias" => "int"]],
            false,
        )?;
        public_aliases(
            container,
            &[("test.type_info.resolver", "type_info.resolver")],
        )
    })
    .boot();
    let resolver = get(&kernel, "test.type_info.resolver");
    assert_instance_of(TYPE_RESOLVER_INTERFACE, &resolver);
    resolver_of(&resolver).expect("a type resolver")
}

#[test]
fn testResolverIsRegistered() -> TestResult {
    let resolver = resolver();
    let info = class(DUMMY);

    assert_eq!(
        Type::string(),
        resolver.resolve(&Subject::Property(info.get_property("name").unwrap()), None)?
    );
    Ok(())
}

#[test]
fn testTypeAliasesAreResolved() -> TestResult {
    let resolver = resolver();
    let info = class(DUMMY);

    assert_eq!(
        Type::int(),
        resolver.resolve(&Subject::Value(&Value::from("CustomAlias")), None)?
    );
    assert_eq!(
        Type::int(),
        resolver.resolve(
            &Subject::Property(info.get_property("customAlias").unwrap()),
            None
        )?
    );
    Ok(())
}
