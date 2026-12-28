//! Port of `PropertyAccessBundle.php`: the property accessor service and its cache pool
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/property-access PropertyAccessBundle.php

mod property_access;
mod remove_property_access_cache_pass;

use php2rs_compatibility_tools::value::{PhpArray, php_array};
use symfony_cache::ArrayAdapter;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{
    ContainerBuilder, InvalidBehavior, Parameter, Reference, Result,
};

pub use self::remove_property_access_cache_pass::RemovePropertyAccessCachePass;
use crate::dependency_injection::CLASS;
use crate::property_accessor::{
    DISALLOW_MAGIC_METHODS, DO_NOT_THROW, MAGIC_CALL, MAGIC_GET, MAGIC_SET, THROW_ON_INVALID_INDEX,
    THROW_ON_INVALID_PROPERTY_PATH,
};

/// `PropertyAccessBundle::class`.
pub const PROPERTY_ACCESS_BUNDLE: &str = "Symfony\\Component\\PropertyAccess\\PropertyAccessBundle";
const ADAPTER_INTERFACE: &str = "Symfony\\Component\\Cache\\Adapter\\AdapterInterface";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/property-access",
    class_file: "PropertyAccessBundle.php",
    configs: &[(
        "Resources/config/property_access.php",
        property_access::configure,
    )],
};

/// `class PropertyAccessBundle extends AbstractBundle`: the subclass's methods;
/// [`PropertyAccessBundle::bundle`] is `new PropertyAccessBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PropertyAccessBundle;

impl PropertyAccessBundle {
    /// `new PropertyAccessBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(PROPERTY_ACCESS_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for PropertyAccessBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition
            .root_node()
            .info("Property access configuration")
            .can_be_disabled(None)?
            .children()
            .boolean_node("magic_call")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .boolean_node("magic_get")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .boolean_node("magic_set")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .boolean_node("throw_exception_on_invalid_index")?
            .resolves_at_compile_time(true)
            .default_false()?
            .end()
            .boolean_node("throw_exception_on_invalid_property_path")?
            .resolves_at_compile_time(true)
            .default_true()?
            .end()
            .boolean_node("wildcard_reads")?
            .info("Enables reading every element of a collection through a \"[*]\" wildcard.")
            .default_false()?
            .end()
            .end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for PropertyAccessBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()> {
        if !config::truthy(config, "enabled") {
            return Ok(());
        }

        import(configurator, "Resources/config/property_access.php")?;

        let flag = |key: &str, bit: i64| if config::truthy(config, key) { bit } else { 0 };
        let magic_methods = DISALLOW_MAGIC_METHODS
            | flag("magic_call", MAGIC_CALL)
            | flag("magic_get", MAGIC_GET)
            | flag("magic_set", MAGIC_SET);
        let throw = DO_NOT_THROW
            | flag("throw_exception_on_invalid_index", THROW_ON_INVALID_INDEX)
            | flag(
                "throw_exception_on_invalid_property_path",
                THROW_ON_INVALID_PROPERTY_PATH,
            );

        let mut container = lock(container);
        container
            .get_definition("property_accessor")?
            .replace_argument(0, magic_methods)?
            .replace_argument(1, throw)?
            .replace_argument(5, config::get(config, "wildcard_reads").clone())?;

        let cache = container.register("cache.property_access", Some(ADAPTER_INTERFACE))?;
        if container.get_parameter("kernel.debug")?.is_truthy() {
            cache.set_class(Some(ArrayAdapter::CLASS));
            cache.set_arguments(php_array![0, false]);
        } else {
            cache.set_factory(php_array![CLASS, "createCache"]);
            cache.set_arguments(php_array![
                "",
                0,
                Parameter::new("container.build_id"),
                Reference::with_behavior("logger", InvalidBehavior::Ignore),
            ]);
            cache.add_tag(
                "cache.pool",
                php_array!["clearer" => "cache.system_clearer"],
            );
            cache.add_tag("monolog.logger", php_array!["channel" => "cache"]);
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for PropertyAccessBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemovePropertyAccessCachePass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
