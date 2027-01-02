//! Port of `CacheBundle.php`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/cache CacheBundle.php

mod cache_config;
mod console_config;
mod pools;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
use pools::{normalize_adapters, register_pools};
use symfony_config::Error as ConfigError;
use symfony_config::definition::builder::ExprType;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, import, tree};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

use crate::dependency_injection::{
    APP_SERVICES, CacheCollectorPass, CachePoolClearerPass, CachePoolPass, CachePoolPrunerPass,
};

/// `CacheBundle::class`.
pub const CACHE_BUNDLE: &str = "Symfony\\Component\\Cache\\CacheBundle";

const CONSOLE_BUNDLE: &str = "Symfony\\Component\\Console\\ConsoleBundle";
const CONSOLE_APPLICATION: &str = "Symfony\\Component\\Console\\Application";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/cache",
    class_file: "CacheBundle.php",
    configs: &[
        ("Resources/config/cache.php", cache_config::configure),
        ("Resources/config/console.php", console_config::configure),
    ],
};

/// `class CacheBundle extends AbstractBundle`: the subclass's methods;
/// [`CacheBundle::bundle`] is `new CacheBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CacheBundle;

impl CacheBundle {
    /// `new CacheBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(CACHE_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![
            RequiredBundle::new(SERVICES_BUNDLE, false),
            RequiredBundle::new(CONSOLE_BUNDLE, true),
        ]
    }
}

impl ConfigurableInterface for CacheBundle {
    #[expect(
        clippy::too_many_lines,
        reason = "one upstream method, kept in its order"
    )]
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
        .root_node()
    // "app" is checked before normalization so that setting it explicitly is told apart from
    // its default value, and after merging so that the two options cannot come from two files
    .before_normalization()
    .if_array()
    .then(reject_app_and_default_provider)
    .end()?
    .validate()
    .if_true_with(|v| tree::isset(v, "default_provider") && !tree::get(v, "app").is_some_and(|app| *app == Value::from("cache.adapter.filesystem")))
    .then_invalid("The \"cache.app\" and \"cache.default_provider\" options cannot be used together, the adapter is deduced from the DSN.")
    .end()?
    .children()
    .scalar_node("prefix_seed")?
    .resolves_at_compile_time(true)
    .info("Used to namespace cache keys when using several apps with the same shared backend.")
    .default_value(Value::from("_%kernel.project_dir%.%kernel.container_class%"))?
    .example("my-application-name/%kernel.environment%")?
    .end()
    .scalar_node("app")?
    .resolves_at_compile_time(true)
    .info("App related cache pools configuration. Cannot be combined with \"default_provider\".")
    .default_value(Value::from("cache.adapter.filesystem"))?
    .end()
    .scalar_node("system")?
    .resolves_at_compile_time(true)
    .info("System related cache pools configuration.")
    .default_value(Value::from("cache.adapter.system"))?
    .end()
    .scalar_node("directory")?
    .default_value(Value::from("%kernel.share_dir%/pools/app"))?
    .end()
    .scalar_node("default_provider")?
    .info("DSN of the backend to use for \"cache.app\"; the adapter is deduced from it. Replaces \"app\", which cannot be set alongside it.")
    .example("%env(APP_CACHE_DSN)%")?
    .end()
    .scalar_node("default_psr6_provider")?
    .end()
    .scalar_node("default_redis_provider")?
    .default_value(Value::from("redis://localhost"))?
    .end()
    .scalar_node("default_valkey_provider")?
    .default_value(Value::from("valkey://localhost"))?
    .end()
    .scalar_node("default_memcached_provider")?
    .default_value(Value::from("memcached://localhost"))?
    .end()
    .scalar_node("default_doctrine_dbal_provider")?
    .default_value(Value::from("database_connection"))?
    .end()
    .scalar_node("default_pdo_provider")?
    .default_null()?
    .end()
    .scalar_node("default_mongodb_provider")?
    .default_value(Value::from("mongodb://localhost/app"))?
    .end()
    .array_node("pools", Some("pool"))?
    .normalize_keys(false)
    .use_attribute_as_key("name", true)
    .array_prototype()?
    .validate()
    .if_true_with(|v| tree::isset(v, "provider") && tree::get(v, "adapters").and_then(Value::as_array).is_some_and(|a| a.len() > 1))
    .then_invalid("Pool cannot have a \"provider\" while more than one adapter is defined")
    .end()?
    .children()
    .array_node("adapters", Some("adapter"))?
    .normalize_keys(false)
    .perform_no_deep_merging()
    .info("One or more adapters to chain for creating the pool, defaults to \"cache.app\".")
    .accept_and_wrap(&[ExprType::String], None)?
    .before_normalization()
    .if_array()
    .then(normalize_adapters)
    .end()?
    .prototype("scalar")?
    .resolves_at_compile_time(true)
    // normalize_adapters() accepts arrays with the "name" and the "provider" of an adapter
    .attribute("_json_schema_accepted_types", php_array!["array"])
    .end()
    .end()
    .scalar_node("tags")?
    .resolves_at_compile_time(true)
    .default_null()?
    .end()
    .boolean_node("public")?
    .resolves_at_compile_time(true)
    .default_false()?
    .end()
    .scalar_node("default_lifetime")?
    .info("Default lifetime of the pool.")
    .example("\"300\" for 5 minutes expressed in seconds, \"PT5M\" for five minutes expressed as ISO 8601 time interval, or \"5 minutes\" as a date expression")?
    .end()
    .scalar_node("provider")?
    .info("Overwrite the setting from the default provider for this adapter.")
    .end()
    .scalar_node("early_expiration_message_bus")?
    .resolves_at_compile_time(true)
    .example("\"messenger.default_bus\" to send early expiration events to the default Messenger bus.")?
    .end()
    .scalar_node("clearer")?
    .resolves_at_compile_time(true)
    .end()
    .scalar_node("marshaller")?
    .resolves_at_compile_time(true)
    .info("The marshaller service to use for this pool.")
    .end()
    .end()
    .end()
    .validate()
    .if_true_with(|v| tree::isset(v, "cache.app") || tree::isset(v, "cache.system"))
    .then_invalid("\"cache.app\" and \"cache.system\" are reserved names")
    .end()?
    .end()
    .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for CacheBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        // no extension is loaded yet, so these are the services of the app: CachePoolPass keeps the ones that replace a configured pool
        let mut container = lock(container);
        let services = PhpArray::list(container.get_service_ids().into_iter().map(Value::from));
        container
            .register(APP_SERVICES, None)?
            .set_abstract(true)
            .add_argument(services);
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        import(configurator, "Resources/config/cache.php")?;

        let console = Classes(lock(container).class_registry()).class_exists(CONSOLE_APPLICATION);
        if console {
            import(configurator, "Resources/config/console.php")?;
        }
        register_pools(&mut lock(container), config)
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for CacheBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(Pass::new(CachePoolPass), PassType::BeforeOptimization, 32)?;
        container.add_compiler_pass(Pass::new(CachePoolClearerPass), PassType::AfterRemoving, 0)?;
        container.add_compiler_pass(Pass::new(CachePoolPrunerPass), PassType::AfterRemoving, 0)?;

        if container.get_parameter("kernel.debug")?.is_truthy() {
            container.add_compiler_pass(
                Pass::new(CacheCollectorPass),
                PassType::BeforeRemoving,
                0,
            )?;
        }
        Ok(())
    }
}

/// The two options exclude each other in one file.
fn reject_app_and_default_provider(v: Value) -> std::result::Result<Value, ConfigError> {
    if tree::isset(&v, "app") && tree::isset(&v, "default_provider") {
        return Err(tree::invalid_configuration(
            "The \"cache.app\" and \"cache.default_provider\" options cannot be used together, the adapter is deduced from the DSN.",
        ));
    }
    Ok(v)
}
