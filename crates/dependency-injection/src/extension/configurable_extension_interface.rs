//! Port of Symfony\Component\DependencyInjection\Extension\ConfigurableExtensionInterface.php:
//! an extension that defines its configuration (`configure()`, from
//! `ConfigurableInterface`), prepends configuration to other extensions
//! and loads its services through a `ContainerConfigurator`.
//!
//! The `ContainerBuilder $container` these methods are given is the
//! [`SharedContainer`] the configurator fills. PHP configuration files the
//! extension imports are Rust ports ([`PhpFile`]) that
//! [`ConfigurableExtensionInterface::php_files`] gives, by path.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Extension/ConfigurableExtensionInterface.php

use php2rs_compatibility_tools::value::PhpArray;
use symfony_config::definition::ConfigurableInterface;

use crate::exception::Result;
use crate::loader::configurator::ContainerConfigurator;
use crate::loader::{PhpFile, SharedContainer};

/// `ConfigurableExtensionInterface::class`.
pub const CONFIGURABLE_EXTENSION_INTERFACE: &str =
    "Symfony\\Component\\DependencyInjection\\Extension\\ConfigurableExtensionInterface";

/// `ConfigurableExtensionInterface`.
pub trait ConfigurableExtensionInterface: ConfigurableInterface {
    /// `prependExtension($configurator, $container)`: allows an extension
    /// to prepend the extension configurations.
    fn prepend_extension(
        &self,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()>;

    /// `loadExtension($config, $configurator, $container)`: loads a
    /// specific configuration.
    fn load_extension(
        &self,
        config: &PhpArray,
        configurator: &ContainerConfigurator,
        container: &SharedContainer,
    ) -> Result<()>;

    /// The Rust ports of the PHP configuration files the extension
    /// imports, by path.
    fn php_files(&self) -> Vec<(String, PhpFile)> {
        Vec::new()
    }
}
