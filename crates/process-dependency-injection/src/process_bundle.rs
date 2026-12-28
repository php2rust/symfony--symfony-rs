//! Port of `ProcessBundle.php`: the handler of the messages that run a process
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/process ProcessBundle.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::Error as ConfigError;
use symfony_config::definition::{ConfigurableInterface, DefinitionConfigurator};
use symfony_dependency_injection::Result;
use symfony_dependency_injection::bundle_support::{BundleFiles, import};
use symfony_dependency_injection::extension::ConfigurableExtensionInterface;
use symfony_dependency_injection::kernel::{
    AbstractBundle, AbstractBundleSubclass, RequiredBundle, SERVICES_BUNDLE,
};
use symfony_dependency_injection::loader::configurator::ContainerConfigurator;
use symfony_dependency_injection::loader::{PhpFile, SharedContainer};

/// `ProcessBundle::class`.
pub const PROCESS_BUNDLE: &str = "Symfony\\Component\\Process\\ProcessBundle";

/// The bundle's files.
const FILES: BundleFiles = BundleFiles {
    dir: "symfony/process",
    class_file: "ProcessBundle.php",
    configs: &[(
        "Resources/config/process.php",
        crate::process_config::configure,
    )],
};

/// `class ProcessBundle extends AbstractBundle`: the subclass's methods;
/// [`ProcessBundle::bundle`] is `new ProcessBundle()`.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessBundle;

impl ProcessBundle {
    /// `new ProcessBundle()`.
    pub fn bundle() -> AbstractBundle<Self> {
        AbstractBundle::new(PROCESS_BUNDLE, Self).with_path(FILES.embed())
    }

    /// The `#[RequiredBundle]` attributes.
    pub fn required_bundles() -> Vec<RequiredBundle> {
        vec![RequiredBundle::new(SERVICES_BUNDLE, false)]
    }
}

impl ConfigurableInterface for ProcessBundle {
    fn configure(
        &self,
        _definition: &DefinitionConfigurator,
    ) -> std::result::Result<(), ConfigError> {
        Ok(())
    }

    fn file_name(&self) -> Vec<u8> {
        FILES.file_name()
    }
}

impl ConfigurableExtensionInterface for ProcessBundle {
    fn prepend_extension(
        &self,
        _configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        Ok(())
    }

    fn load_extension(
        &self,
        _config: &PhpArray,
        configurator: &ContainerConfigurator,
        _container: &SharedContainer,
    ) -> Result<()> {
        import(configurator, "Resources/config/process.php")
    }

    fn php_files(&self) -> Vec<(String, PhpFile)> {
        FILES.php_files()
    }
}

impl AbstractBundleSubclass for ProcessBundle {}
