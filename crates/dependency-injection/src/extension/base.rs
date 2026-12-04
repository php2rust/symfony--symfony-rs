//! Port of Symfony\Component\DependencyInjection\Extension\Extension.php
//! and ConfigurationExtensionInterface.php: what an extension that
//! extends `Extension` inherits.
//!
//! An extension is a Rust type that implements [`ExtensionInterface`]
//! (`super::ExtensionInterface`) and keeps an [`Extension`] for the
//! state and methods upstream's base class gives it: its
//! `getAlias()`, `getConfiguration()`, `processConfiguration()`,
//! `getProcessedConfigs()` and `isConfigEnabled()` delegate to it.
//!
//! `getConfiguration()` finds the `Configuration` class next to the
//! extension's class through the container's class registry, as
//! upstream does with reflection; the registry cannot build objects, so
//! the caller passes the closure that does `newInstance()`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Extension/Extension.php Extension/ConfigurationExtensionInterface.php

use std::sync::{Mutex, PoisonError};

use php_value::{Key, PhpArray, Value};
use symfony_config::definition::{ConfigurationInterface, Processor};

use crate::container::Container;
use crate::container_builder::ContainerBuilder;
use crate::exception::{Error, ErrorKind, Result};

/// `ConfigurationInterface::class`.
pub const CONFIGURATION_INTERFACE: &str =
    "Symfony\\Component\\Config\\Definition\\ConfigurationInterface";

/// The state and methods of the abstract class `Extension`.
#[derive(Debug, Default)]
pub struct Extension {
    class: String,
    processed_configs: Mutex<Vec<PhpArray>>,
}

impl Extension {
    /// The base of an extension whose class (`static::class`) is
    /// `class`.
    pub fn new(class: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            processed_configs: Mutex::default(),
        }
    }

    /// `static::class`.
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `getAlias()`: the class's base name without its "Extension"
    /// suffix, underscored (`AcmeHelloExtension` gives `acme_hello`).
    pub fn get_alias(&self) -> Result<String> {
        let Some(base) = self.class.strip_suffix("Extension") else {
            return Err(Error::bad_method_call(
                "This extension does not follow the naming convention; you must overwrite the getAlias() method.",
            ));
        };
        // substr(strrchr($className, '\\'), 1, -9): a class without a
        // namespace has no backslash, and strrchr() gives false.
        let base = base.rfind('\\').map_or("", |i| &base[i + 1..]);
        Ok(Container::underscore(base))
    }

    /// `getConfiguration($config, $container)`: an instance of the
    /// `Configuration` class in the extension's namespace when it exists
    /// and its constructor needs no argument, `null` otherwise.
    /// `new_instance` is `$class->newInstance()`.
    pub fn get_configuration(
        &self,
        container: &mut ContainerBuilder,
        new_instance: impl FnOnce() -> Box<dyn ConfigurationInterface>,
    ) -> Result<Option<Box<dyn ConfigurationInterface>>> {
        if self.class.contains('\0') {
            return Ok(None); // ignore anonymous classes
        }

        // substr_replace($class, '\Configuration', strrpos($class, '\\')):
        // a class without a namespace (strrpos() false, so offset 0)
        // becomes the class name prefixed.
        let class = match self.class.rfind('\\') {
            Some(i) => format!("{}\\Configuration", &self.class[..i]),
            None => format!("\\Configuration{}", self.class),
        };
        let Some(class) = container.get_reflection_class(Some(&class), true)? else {
            return Ok(None);
        };

        let registry = container.class_registry();
        if !registry.is_a(&class.name, CONFIGURATION_INTERFACE) {
            return Err(Error::logic(format!(
                "The extension configuration class \"{}\" must implement \"{CONFIGURATION_INTERFACE}\".",
                class.name
            )));
        }

        let required = registry
            .find_method(&class, "__construct")
            .map_or(0, |(_, constructor)| {
                constructor
                    .parameters
                    .iter()
                    .filter(|p| !p.is_optional)
                    .count()
            });
        Ok((required == 0).then(new_instance))
    }

    /// `processConfiguration($configuration, $configs)`: the configs
    /// processed by the configuration's tree, which
    /// `getProcessedConfigs()` then gives.
    pub fn process_configuration(
        &self,
        configuration: &dyn ConfigurationInterface,
        configs: &[PhpArray],
    ) -> Result<PhpArray> {
        let configs = PhpArray::list(configs.iter().cloned().map(Value::Array));
        let processed = Processor::new()
            .process_configuration(configuration, &configs)
            .map_err(|e| {
                Error::new(
                    ErrorKind::Other(e.class().name().to_string()),
                    String::from_utf8_lossy(e.get_message()).into_owned(),
                )
            })?;
        self.processed_configs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(processed.clone());
        Ok(processed)
    }

    /// `getProcessedConfigs()`: the configs `processConfiguration()`
    /// gave, which it then forgets.
    pub fn get_processed_configs(&self) -> Vec<PhpArray> {
        std::mem::take(
            &mut *self
                .processed_configs
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// `isConfigEnabled($container, $config)`: the resolved value of the
    /// config's "enabled" key, cast to bool.
    #[expect(clippy::unused_self, reason = "upstream's instance method")]
    pub fn is_config_enabled(
        &self,
        container: &ContainerBuilder,
        config: &PhpArray,
    ) -> Result<bool> {
        let Some(enabled) = config.get(&Key::from("enabled")) else {
            return Err(Error::invalid_argument(
                "The config array has no 'enabled' key.",
            ));
        };
        Ok(container
            .get_parameter_bag()
            .resolve_value(enabled, &[])?
            .is_truthy())
    }
}
