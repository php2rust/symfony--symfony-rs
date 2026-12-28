//! Port of Symfony\Component\HttpKernel\DependencyInjection\ConfigurableExtension.php:
//! an `Extension` whose `load()` processes the configs with its
//! configuration and hands the merged config to `loadInternal()`.
//!
//! A PHP subclass implements `loadInternal()` and may override
//! `getAlias()` and `getConfiguration()`. Here the subclass is a type
//! implementing [`ConfigurableExtensionSubclass`], which keeps the
//! [`Extension`] state it extends, wrapped in a [`ConfigurableExtension`].
//! `getConfiguration()` finds the `Configuration` class next to the
//! extension's through the container's class registry, as
//! `Extension::getConfiguration()` does; the subclass makes the instance
//! ([`ConfigurableExtensionSubclass::configuration`]).
//!
//! When there is no configuration, PHP's `processConfiguration(null,
//! ...)` is a `TypeError`; its message here stops before PHP's ", called
//! in <file> on line <line>".
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel DependencyInjection/ConfigurableExtension.php

use std::fmt;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::ConfigurationInterface;
use symfony_dependency_injection::container_builder::ContainerBuilder;
use symfony_dependency_injection::exception::{Error, ErrorKind, Result};
use symfony_dependency_injection::extension::{Extension, ExtensionInterface};

/// What a subclass of `ConfigurableExtension` implements.
pub trait ConfigurableExtensionSubclass: Send + Sync + 'static {
    /// The `Extension` it extends (its class and processed configs).
    fn extension(&self) -> &Extension;

    /// `loadInternal($mergedConfig, $container)`: configures the
    /// container according to the merged configuration.
    fn load_internal(
        &self,
        merged_config: PhpArray,
        container: &mut ContainerBuilder,
    ) -> Result<()>;

    /// `new Configuration()` of the `Configuration` class in the
    /// extension's namespace, `None` when there is no such class.
    fn configuration(&self) -> Option<Box<dyn ConfigurationInterface>> {
        None
    }

    /// `getAlias()`.
    fn get_alias(&self) -> Result<String> {
        self.extension().get_alias()
    }

    /// `getConfiguration($configs, $container)`: by default
    /// `Extension::getConfiguration()`.
    fn get_configuration(
        &self,
        _configs: &[Value],
        container: &mut ContainerBuilder,
    ) -> Result<Option<Box<dyn ConfigurationInterface>>> {
        match self.configuration() {
            Some(configuration) => self
                .extension()
                .get_configuration(container, move || configuration),
            None => Ok(None),
        }
    }
}

/// `abstract class ConfigurableExtension`, over the subclass `E`.
pub struct ConfigurableExtension<E> {
    subject: E,
}

impl<E> fmt::Debug for ConfigurableExtension<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigurableExtension")
            .finish_non_exhaustive()
    }
}

impl<E: ConfigurableExtensionSubclass> ConfigurableExtension<E> {
    pub fn new(subject: E) -> Self {
        Self { subject }
    }

    /// The subclass.
    pub fn subject(&self) -> &E {
        &self.subject
    }

    /// `getAlias()`, or what it throws.
    pub fn alias(&self) -> Result<String> {
        self.subject.get_alias()
    }
}

impl<E: ConfigurableExtensionSubclass> ExtensionInterface for ConfigurableExtension<E> {
    fn class(&self) -> &str {
        self.subject.extension().class()
    }

    /// `final load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        let Some(configuration) = self.subject.get_configuration(configs, container)? else {
            return Err(Error::new(
                ErrorKind::Other("TypeError".to_owned()),
                "Symfony\\Component\\DependencyInjection\\Extension\\Extension::processConfiguration(): Argument #1 ($configuration) must be of type Symfony\\Component\\Config\\Definition\\ConfigurationInterface, null given",
            ));
        };
        let merged = self
            .subject
            .extension()
            .process_configuration(configuration.as_ref(), configs)?;
        self.subject.load_internal(merged, container)
    }

    fn get_alias(&self) -> String {
        self.alias().unwrap_or_default()
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.subject.extension().get_processed_configs())
    }

    /// The class of `getConfiguration()`'s object: the `Configuration`
    /// class next to the extension's.
    fn get_configuration_class(
        &self,
        config: &[Value],
        container: &mut ContainerBuilder,
    ) -> Option<String> {
        self.subject
            .get_configuration(config, container)
            .ok()
            .flatten()?;
        let class = self.class();
        Some(match class.rfind('\\') {
            Some(i) => format!("{}\\Configuration", &class[..i]),
            None => format!("\\Configuration{class}"),
        })
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        self.subject.configuration()
    }
}
