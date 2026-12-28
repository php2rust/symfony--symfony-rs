//! Port of `UidBundle.php`: the factories of UUIDs and ULIDs
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/uid UidBundle.php

mod remove_uuid47_transformer_pass;
pub mod services;
mod uid_config;

use php2rs_compatibility_tools::value::{PhpArray, Value, php_array};
pub use remove_uuid47_transformer_pass::RemoveUuid47TransformerPass;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::bundle_support::{BundleFiles, Classes, config, import};
use symfony_dependency_injection::compiler::{Pass, PassType};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer, lock};
use symfony_dependency_injection::{ContainerBuilder, Result};

/// `UidBundle::class`.
pub const UID_BUNDLE: &str = "Symfony\\Component\\Uid\\UidBundle";
const UID_VALUE_RESOLVER: &str =
    "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\UidValueResolver";
const UUID_V4: &str = "Symfony\\Component\\Uid\\UuidV4";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/uid",
    class_file: "UidBundle.php",
    configs: &[("Resources/config/uid.php", uid_config::configure)],
};

/// `class UidBundle extends AbstractBundle`: the subclass's methods;
/// [`UidBundle::bundle`] is `new UidBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct UidBundle;

impl UidBundle {
    /// `new UidBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(UID_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for UidBundle {
    fn configure(
        &self,
        definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        definition.root_node()
.can_be_disabled(None)?
.children()
.enum_node("default_uuid_version")?
.values(vec![Value::Int(7), Value::Int(6), Value::Int(4), Value::Int(1)])?
.default_value(Value::Int(7))?
.end()
.enum_node("name_based_uuid_version")?
.default_value(Value::Int(5))?
.values(vec![Value::Int(5), Value::Int(3)])?
.end()
.scalar_node("name_based_uuid_namespace")?
.cannot_be_empty()?
.end()
.enum_node("time_based_uuid_version")?
.values(vec![Value::Int(7), Value::Int(6), Value::Int(1)])?
.default_value(Value::Int(7))?
.end()
.scalar_node("time_based_uuid_node")?
.cannot_be_empty()?
.end()
.scalar_node("uuid47_secret")?
.info("A high-entropy secret used by the \"uuid47_transformer\" service. Defaults to the \"kernel.secret\" parameter; the service is not registered when neither is defined.")
.default_null()?
.end()
.end();
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for UidBundle {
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

        import(configurator, "Resources/config/uid.php")?;

        let option = |name: &str| config::get(config, name).clone();
        let mut container = lock(container);
        container
            .get_definition("uuid.factory")?
            .set_arguments(php_array![
                option("default_uuid_version"),
                option("time_based_uuid_version"),
                option("name_based_uuid_version"),
                UUID_V4,
                option("time_based_uuid_node"),
                option("name_based_uuid_namespace"),
            ]);

        if config::isset(config, "name_based_uuid_namespace") {
            container
                .get_definition("name_based_uuid.factory")?
                .set_arguments(php_array![option("name_based_uuid_namespace")]);
        }

        if config::isset(config, "uuid47_secret") {
            container
                .get_definition("uuid47_transformer")?
                .set_arguments(php_array![option("uuid47_secret")]);
        }

        if !Classes(container.class_registry()).class_exists(UID_VALUE_RESOLVER) {
            container.remove_definition("argument_resolver.uid");
        }
        Ok(())
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for UidBundle {
    fn build(&self, container: &mut ContainerBuilder) -> Result<()> {
        container.add_compiler_pass(
            Pass::new(RemoveUuid47TransformerPass),
            PassType::BeforeOptimization,
            0,
        )?;
        Ok(())
    }
}
