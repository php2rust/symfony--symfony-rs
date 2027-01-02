//! Port of CacheBundleTest.php.
//!
//! An object that refers to itself keeps itself alive in PHP until the
//! garbage collector runs: here the test holds the pool holder during the
//! shutdown.
//!
//! Upstream: symfony/cache Tests/CacheBundleTest.php

use std::sync::{Arc, Mutex, PoisonError, Weak};

use php2rs_compatibility_tools::value::object::GenericObject;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_cache::bundle::CacheBundle;
use php2rs_rustfony_cache::dependency_injection::pdo_services::PdoAdapterObject;
use php2rs_rustfony_cache::dependency_injection::{pool_of, register_classes};
use php2rs_rustfony_cache::pdo_adapter::PdoAdapter;
use psr_cache::CacheItemInterface as _;
use symfony_bundle_test::{
    TestKernel, VarDir, assert_instance_of, get, public_aliases, registry as bundle_registry,
};
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::class_metadata::{
    ClassMetadata, ClassRegistry, MethodMetadata, ParameterMetadata,
};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, AbstractKernel, BundleInterface, KernelInterface as _,
};
use symfony_dependency_injection::loader::SharedContainer;
use symfony_dependency_injection::loader::configurator::{ContainerConfigurator, service};

const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";
const ARRAY_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\ArrayAdapter";
const CACHE_DATA_COLLECTOR: &str = "Symfony\\Component\\Cache\\DataCollector\\CacheDataCollector";
const FILESYSTEM_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\FilesystemAdapter";
const NULL_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\NullAdapter";
const PDO_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\PdoAdapter";
const POOL_HOLDER: &str = "Symfony\\Component\\Cache\\Tests\\SelfReferencingPoolHolder";
const PSR6_CACHE_CLEARER: &str = "Symfony\\Component\\HttpKernel\\CacheClearer\\Psr6CacheClearer";
const TAG_AWARE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TagAwareAdapter";
const TRACEABLE_ADAPTER: &str = "Symfony\\Component\\Cache\\Adapter\\TraceableAdapter";

type Kernel = Arc<AbstractKernel<TestKernel>>;

/// `class DefaultPoolsBundle extends AbstractBundle`.
#[derive(Debug)]
struct DefaultPoolsBundle;

impl AbstractBundleSubclass for DefaultPoolsBundle {}

impl ConfigurableInterface for DefaultPoolsBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        symfony_finder::embedded::embed("symfony/cache-test/DefaultPoolsBundle.php", b"")
            .into_bytes()
    }
}

impl ConfigurableExtensionInterface for DefaultPoolsBundle {
    fn prepend_extension(
        &self,
        _container: &ContainerConfigurator,
        _builder: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        container: &ContainerConfigurator,
        _builder: &SharedContainer,
    ) -> Result<()> {
        let services = container.services()?;
        for id in ["cache.acme", "cache.acme_taggable"] {
            services
                .set(Some(id), None)?
                .parent("cache.app")?
                .tag("cache.pool", PhpArray::new())?;
        }
        Ok(())
    }
}

/// `boot($config, ...$bundles)`.
fn boot(config: PhpArray, default_pools: bool) -> Kernel {
    TestKernel::new(
        "Symfony\\Component\\Cache\\Tests\\TestCacheKernel",
        &bundle_registry(register_classes),
        move || {
            let mut bundles: Vec<Arc<dyn BundleInterface>> = vec![Arc::new(CacheBundle::bundle())];
            if default_pools {
                bundles.push(Arc::new(AbstractBundle::new(
                    "Symfony\\Component\\Cache\\Tests\\DefaultPoolsBundle",
                    DefaultPoolsBundle,
                )));
            }
            bundles
        },
    )
    .without_debug()
    .with_configuration(move |container| {
        container.extension("cache", config.clone(), false)?;
        public_aliases(
            container,
            &[
                ("test.cache.app", "cache.app"),
                ("test.cache.system", "cache.system"),
                ("test.cache.app.taggable", "cache.app.taggable"),
                ("test.cache.global_clearer", "cache.global_clearer"),
            ],
        )
    })
    .boot()
}

#[test]
fn testTheDefaultPoolsAreRegistered() {
    let kernel = boot(PhpArray::new(), false);

    assert_instance_of(FILESYSTEM_ADAPTER, &get(&kernel, "test.cache.app"));
    assert_instance_of(ADAPTER_INTERFACE, &get(&kernel, "test.cache.system"));
    assert_instance_of(TAG_AWARE_ADAPTER, &get(&kernel, "test.cache.app.taggable"));
    assert_instance_of(
        PSR6_CACHE_CLEARER,
        &get(&kernel, "test.cache.global_clearer"),
    );
}

#[test]
fn testAConfiguredPoolIsUsable() {
    let kernel = boot(
        php_array!["pools" => php_array![
            "cache.acme" => php_array!["adapters" => "cache.adapter.array", "public" => true],
        ]],
        false,
    );
    let pool = get(&kernel, "cache.acme");

    assert_instance_of(ARRAY_ADAPTER, &pool);

    let pool = pool_of(&pool).unwrap();
    let mut item = pool.get_item(b"foo").unwrap();
    item.set("bar".into());
    assert!(pool.save(&item));

    assert_eq!(Value::from("bar"), pool.get_item(b"foo").unwrap().get());
}

#[test]
fn testAConfiguredPoolReplacesThePoolRegisteredByAnotherBundle() {
    let kernel = boot(
        php_array!["pools" => php_array![
            "cache.acme" => php_array!["adapters" => "cache.adapter.array", "public" => true],
            "cache.acme_taggable" => php_array![
                "adapters" => "cache.adapter.array",
                "tags" => true,
                "public" => true,
            ],
        ]],
        true,
    );

    assert_instance_of(ARRAY_ADAPTER, &get(&kernel, "cache.acme"));
    assert_instance_of(TAG_AWARE_ADAPTER, &get(&kernel, "cache.acme_taggable"));
}

/// `AppServicesCacheKernel`.
#[test]
fn testAServiceOfTheAppReplacesTheConfiguredPool() {
    let kernel = TestKernel::new(
        "Symfony\\Component\\Cache\\Tests\\AppServicesCacheKernel",
        &bundle_registry(register_classes),
        || {
            let default_pools = AbstractBundle::new(
                "Symfony\\Component\\Cache\\Tests\\DefaultPoolsBundle",
                DefaultPoolsBundle,
            );
            let bundles: Vec<Arc<dyn BundleInterface>> =
                vec![Arc::new(CacheBundle::bundle()), Arc::new(default_pools)];
            bundles
        },
    )
    .without_debug()
    .with_configuration(|container| {
        let pools = php_array![
            "cache.acme" => php_array!["adapters" => "cache.adapter.array", "public" => true],
            "cache.acme_taggable" => php_array![
                "adapters" => "cache.adapter.array",
                "tags" => true,
                "public" => true,
            ],
        ];
        container.extension("cache", php_array!["pools" => pools], false)?;
        let services = container.services()?;
        services
            .set(Some("cache.acme"), Some(NULL_ADAPTER))?
            .public()?;
        let alias = services.alias("cache.acme_taggable", "cache.acme")?;
        let _ = alias.public();
        Ok(())
    })
    .boot();

    assert_instance_of(NULL_ADAPTER, &get(&kernel, "cache.acme"));
    assert_instance_of(NULL_ADAPTER, &get(&kernel, "cache.acme_taggable"));
}

#[test]
fn testTheEarlyExpirationHandlerIsDroppedWhenNoPoolUsesIt() {
    let kernel = boot(PhpArray::new(), false);

    assert!(
        !kernel
            .get_container()
            .unwrap()
            .has("cache.early_expiration_handler")
    );
}

/// The `PdoAdapter`s that a container made, in place of the reads of the
/// private properties that hold them.
type PdoAdapters = Arc<Mutex<Vec<Weak<PdoAdapter>>>>;

/// Makes the registry's constructor of `PdoAdapter` tell what it creates.
fn record_pdo_adapters(registry: &mut ClassRegistry, adapters: &PdoAdapters) {
    let class = registry.class(PDO_ADAPTER).unwrap();
    let new = class.constructor.clone().unwrap();
    let adapters = Arc::clone(adapters);
    registry.add_class((*class).clone().with_constructor(move |arguments| {
        let value = new.call(arguments)?;
        let object = value.as_object().unwrap();
        let adapter = &object.downcast_ref::<PdoAdapterObject>().unwrap().0;
        adapters
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::downgrade(adapter));
        Ok(value)
    }));
}

/// `new ShutdownCacheKernel($this->varDir)`, booted.
fn shutdown_kernel(adapters: &PdoAdapters) -> Kernel {
    let registry = bundle_registry(|registry| {
        register_classes(registry);
        record_pdo_adapters(registry, adapters);
        registry.add_class(
            ClassMetadata::class(POOL_HOLDER)
                .with_method(MethodMetadata::public("__construct").with_parameters(vec![
                    ParameterMetadata::new("pool", Some("Psr\\Cache\\CacheItemPoolInterface")),
                ]))
                .with_constructor(|arguments| {
                    let pool = arguments.get(&Key::Int(0)).cloned().unwrap_or_default();
                    Ok(Value::new_object(GenericObject::new(
                        POOL_HOLDER,
                        php_array!["pool" => pool],
                    )))
                }),
        );
    });
    let var_dir = Arc::new(VarDir::new());
    let dir = var_dir.path();
    std::fs::create_dir_all(format!("{dir}/var")).unwrap();

    TestKernel::new(
        "Symfony\\Component\\Cache\\Tests\\ShutdownCacheKernel",
        &registry,
        || [Arc::new(CacheBundle::bundle()) as _],
    )
    .in_dir(&var_dir)
    .with_configuration(move |container| {
        let chained = format!("sqlite:{dir}/var/chain.db");
        container.extension(
            "cache",
            php_array!["pools" => php_array![
                "cache.pdo" => php_array![
                    "adapters" => "cache.adapter.pdo",
                    "provider" => format!("sqlite:{dir}/var/cache.db"),
                ],
                "cache.chain" => php_array!["adapters" => PhpArray::from_iter([
                    (Key::Int(0), Value::from("cache.adapter.array")),
                    (chained.as_str().into(), Value::from("cache.adapter.pdo")),
                ])],
            ]],
            false,
        )?;

        let services = container.services()?;
        services.set(Some("data_collector.cache"), Some(CACHE_DATA_COLLECTOR))?;
        for (id, pool) in [
            ("test.pool_holder", "cache.pdo"),
            ("test.chain_holder", "cache.chain"),
        ] {
            services
                .set(Some(id), Some(POOL_HOLDER))?
                .args(php_array![service(pool)])?
                .public()?;
        }
        Ok(())
    })
    .boot()
}

#[track_caller]
fn assert_shutdown_closes_the_connection(holder_id: &str) {
    let adapters = PdoAdapters::default();
    let kernel = shutdown_kernel(&adapters);
    let holder = get(&kernel, holder_id);
    let pool_value = holder.as_object().unwrap().property(b"pool").unwrap();
    assert_instance_of(TRACEABLE_ADAPTER, &pool_value);
    let pool = pool_of(&pool_value).unwrap();
    let mut item = pool.get_item(b"foo").unwrap();
    item.set("bar".into());
    assert!(pool.save(&item));

    let adapter = {
        let adapters = adapters.lock().unwrap_or_else(PoisonError::into_inner);
        assert_eq!(1, adapters.len());
        adapters[0].upgrade().unwrap()
    };
    let connection = adapter.get_connection().unwrap().downgrade();
    drop(adapter);
    assert!(connection.upgrade().is_some());

    kernel.shutdown().unwrap();

    assert!(connection.upgrade().is_none());
    drop(holder);
}

#[test]
fn testShutdownClosesTheConnectionsOfPoolsInAReferenceCycle() {
    assert_shutdown_closes_the_connection("test.pool_holder");
}

#[test]
fn testShutdownClosesTheConnectionsOfChainedPools() {
    assert_shutdown_closes_the_connection("test.chain_holder");
}
