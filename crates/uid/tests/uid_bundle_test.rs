//! Port of UidBundleTest.php.
//!
//! `testTheControllerArgumentResolverIsRegistered` creates the resolver
//! with the constructor that this test declares: the class belongs to
//! symfony/http-kernel, whose port depends on this crate.
//!
//! Upstream: symfony/uid Tests/UidBundleTest.php

#![expect(clippy::unwrap_used, reason = "a panic is a test failure")]

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use php2rs_rustfony_uid::Uuid;
use php2rs_rustfony_uid::bundle::{UidBundle, services};
use php2rs_rustfony_uid::factory::{
    NAME_BASED_UUID_FACTORY, NameBasedUuidFactory, TIME_BASED_UUID_FACTORY, TimeBasedUuidFactory,
    ULID_FACTORY, UUID_FACTORY, UlidFactory, UuidFactory,
};
use php2rs_rustfony_uid::uuid::UuidClass;
use php2rs_rustfony_uid::uuid47_transformer::Uuid47Transformer;
use symfony_bundle_test::{TestKernel, assert_instance_of, get, load, public_aliases, registry};
use symfony_dependency_injection::ContainerBuilder;
use symfony_dependency_injection::bundle_support::service::{Service, add_class};
use symfony_dependency_injection::kernel::{AbstractKernel, BundleInterface as _};

const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver";

/// `$this->boot($config, $secret)`.
fn boot(config: PhpArray, secret: Option<&'static str>) -> Arc<AbstractKernel<TestKernel>> {
    let registry = registry(|registry| {
        services::register_classes(registry);
        add_class(registry, UID_VALUE_RESOLVER, &[], |_| {
            Ok(Service::new(UID_VALUE_RESOLVER, ()).into_value())
        });
    });
    TestKernel::new(
        "Symfony\\Component\\Uid\\Tests\\TestUidKernel",
        &registry,
        || [Arc::new(UidBundle::bundle()) as _],
    )
    .with_configuration(move |container| {
        if let Some(secret) = secret {
            container.parameters().set("kernel.secret", secret)?;
        }

        let mut options = php_array!["name_based_uuid_namespace" => "dns"];
        options.union(&config);
        let transformer = secret.is_some() || config.contains_key(&"uuid47_secret".into());
        container.extension("uid", options, false)?;

        public_aliases(
            container,
            &[
                ("test.ulid.factory", "ulid.factory"),
                ("test.uuid.factory", "uuid.factory"),
                ("test.name_based_uuid.factory", "name_based_uuid.factory"),
                ("test.time_based_uuid.factory", "time_based_uuid.factory"),
                ("test.argument_resolver.uid", "argument_resolver.uid"),
            ],
        )?;

        if transformer {
            public_aliases(
                container,
                &[("test.uuid47_transformer", "uuid47_transformer")],
            )?;
        }
        Ok(())
    })
    .boot()
}

fn object<T: php2rs_compatibility_tools::value::PhpObject + Clone>(value: &Value) -> T {
    value
        .as_object()
        .and_then(|object| object.downcast_ref::<T>())
        .unwrap()
        .clone()
}

#[test]
fn testTheFactoriesAreRegistered() {
    let kernel = boot(php_array!["default_uuid_version" => 6], None);

    let ulids = get(&kernel, "test.ulid.factory");
    assert_instance_of(ULID_FACTORY, &ulids);
    assert!(object::<UlidFactory>(&ulids).create(None).is_ok());

    let factory = get(&kernel, "test.uuid.factory");
    assert_instance_of(UUID_FACTORY, &factory);
    assert_eq!(
        UuidClass::V6,
        object::<UuidFactory>(&factory).create().unwrap().class()
    );

    let time_based = get(&kernel, "test.time_based_uuid.factory");
    assert_instance_of(TIME_BASED_UUID_FACTORY, &time_based);
    assert_eq!(
        UuidClass::V7,
        object::<TimeBasedUuidFactory>(&time_based)
            .create(None)
            .unwrap()
            .class()
    );

    let name_based = get(&kernel, "test.name_based_uuid.factory");
    assert_instance_of(NAME_BASED_UUID_FACTORY, &name_based);
    assert_eq!(
        UuidClass::V5,
        object::<NameBasedUuidFactory>(&name_based)
            .create(b"symfony.com")
            .unwrap()
            .class()
    );
}

#[test]
fn testTheControllerArgumentResolverIsRegistered() {
    let kernel = boot(PhpArray::new(), None);

    assert_instance_of(
        UID_VALUE_RESOLVER,
        &get(&kernel, "test.argument_resolver.uid"),
    );
}

#[test]
fn testTheUuid47TransformerUsesTheConfiguredSecret() {
    let kernel = boot(php_array!["uuid47_secret" => "a-high-entropy-secret"], None);

    let transformer = get(&kernel, "test.uuid47_transformer");
    assert_instance_of(services::UUID47_TRANSFORMER, &transformer);
    let transformer = Service::<Uuid47Transformer>::of(&transformer).unwrap();

    let uuid = Uuid::new_of(UuidClass::V7, None).unwrap();
    assert_eq!(
        uuid,
        transformer
            .decode(&transformer.encode(&uuid).unwrap())
            .unwrap()
    );
}

#[test]
fn testTheUuid47TransformerFallsBackToTheKernelSecret() {
    let kernel = boot(PhpArray::new(), Some("a-high-entropy-secret"));

    assert_instance_of(
        services::UUID47_TRANSFORMER,
        &get(&kernel, "test.uuid47_transformer"),
    );
}

#[test]
fn testTheKernelBootsWithoutAKernelSecret() {
    let kernel = boot(PhpArray::new(), None);

    assert_instance_of(UUID_FACTORY, &get(&kernel, "test.uuid.factory"));
}

#[test]
fn testTheUuid47TransformerIsRemovedWithoutAnySecret() {
    let bundle = UidBundle::bundle();
    let mut container = ContainerBuilder::new();
    container.set_class_registry(registry(services::register_classes));
    bundle.build(&mut container).unwrap();
    let mut container = load(&bundle, &[Value::Array(PhpArray::new())], container).unwrap();
    container
        .get_compiler_pass_config()
        .set_removing_passes(Vec::new());
    container.compile(false).unwrap();

    assert!(container.has_definition("uuid.factory"));
    assert!(!container.has_definition("uuid47_transformer"));
    assert!(!container.has_alias(services::UUID47_TRANSFORMER));
}

#[test]
fn testNoServiceIsRegisteredWhenDisabled() {
    let container = load(
        &UidBundle::bundle(),
        &[Value::Array(php_array!["enabled" => false])],
        ContainerBuilder::new(),
    )
    .unwrap();

    assert!(!container.has_definition("uuid.factory"));
}
