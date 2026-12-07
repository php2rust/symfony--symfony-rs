//! Port of Symfony\Component\DependencyInjection\Extension\AbstractExtension.php:
//! an extension that defines its configuration with `configure()` and
//! loads its services with `loadExtension()`, both given configurators.
//!
//! A PHP subclass overrides `configure()`, `prependExtension()`,
//! `loadExtension()` and maybe `getAlias()`. Here the subclass is a type
//! that implements [`ConfigurableExtensionInterface`] (its
//! `configure()`, `prepend_extension()`, `load_extension()`, and the
//! path of its class file), wrapped in an [`AbstractExtension`] with its
//! class name and, when it overrides `getAlias()`, its alias
//! ([`AbstractExtension::with_alias`]).
//!
//! `prepend()` and `load()` move the container into a
//! [`SharedContainer`] for the configurators, and back. `getConfiguration()`
//! through [`ExtensionInterface`] is given the container by reference and
//! cannot keep it: the `Configuration` it returns tracks no file; the
//! definition files it imports were tracked when `load()` processed the
//! same tree.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Extension/AbstractExtension.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php_value::PhpArray;
use symfony_config::definition::loader::ContainerFileTracker;
use symfony_config::definition::{ConfigurableInterface, Configuration, ConfigurationInterface};

use super::extension_trait::{ContainerTracker, execute_configurator_callback};
use super::{
    ConfigurableExtensionInterface, Extension, ExtensionInterface, PrependExtensionInterface,
};
use crate::container_builder::ContainerBuilder;
use crate::exception::Result;
use crate::loader::SharedContainer;

/// `Configuration::class`.
const CONFIGURATION: &str = "Symfony\\Component\\Config\\Definition\\Configuration";

/// The subclass as `Configuration`'s `ConfigurableInterface` subject.
struct Subject<E>(Arc<E>);

impl<E: ConfigurableExtensionInterface> ConfigurableInterface for Subject<E> {
    fn configure(
        &self,
        definition: &symfony_config::definition::DefinitionConfigurator,
    ) -> std::result::Result<(), symfony_config::Error> {
        self.0.configure(definition)
    }

    fn file_name(&self) -> Vec<u8> {
        self.0.file_name()
    }

    fn definition_files(
        &self,
    ) -> Vec<(Vec<u8>, symfony_config::definition::loader::DefinitionFile)> {
        self.0.definition_files()
    }
}

/// `abstract class AbstractExtension extends Extension`, over the
/// subclass `E`.
pub struct AbstractExtension<E> {
    base: Extension,
    alias: Option<String>,
    subject: Arc<E>,
}

impl<E> fmt::Debug for AbstractExtension<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AbstractExtension")
            .field("class", &self.base.class())
            .field("alias", &self.alias)
            .finish_non_exhaustive()
    }
}

impl<E: ConfigurableExtensionInterface + 'static> AbstractExtension<E> {
    /// The extension of class `class` (`static::class`), its methods
    /// `subject`'s.
    pub fn new(class: impl Into<String>, subject: E) -> Self {
        Self {
            base: Extension::new(class),
            alias: None,
            subject: Arc::new(subject),
        }
    }

    /// A subclass that overrides `getAlias()` to return `alias`.
    #[must_use]
    pub fn with_alias(mut self, alias: impl Into<String>) -> Self {
        self.alias = Some(alias.into());
        self
    }

    /// The subclass.
    pub fn subject(&self) -> &E {
        &self.subject
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    /// `getAlias()`: the overriding alias, or `Extension::getAlias()`.
    pub fn alias(&self) -> Result<String> {
        match &self.alias {
            Some(alias) => Ok(alias.clone()),
            None => self.base.get_alias(),
        }
    }

    /// `getConfiguration($config, $container)`: a `Configuration` of the
    /// subclass, under the alias.
    pub fn configuration(
        &self,
        container: Option<Arc<dyn ContainerFileTracker>>,
    ) -> Result<Configuration> {
        let subject: Arc<dyn ConfigurableInterface> = Arc::new(Subject(self.subject.clone()));
        Ok(Configuration::new(subject, container, &self.alias()?))
    }

    /// Runs `body` on the container as a [`SharedContainer`], then puts
    /// it back.
    fn with_shared(
        container: &mut ContainerBuilder,
        body: impl FnOnce(&SharedContainer) -> Result<()>,
    ) -> Result<()> {
        let shared = Arc::new(Mutex::new(std::mem::take(container)));
        let result = body(&shared);
        *container = match Arc::try_unwrap(shared) {
            Ok(mutex) => mutex.into_inner().unwrap_or_else(PoisonError::into_inner),
            Err(shared) => {
                let mut guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
                std::mem::take(&mut *guard)
            }
        };
        result
    }
}

impl<E: ConfigurableExtensionInterface + 'static> PrependExtensionInterface
    for AbstractExtension<E>
{
    /// `final prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        Self::with_shared(container, |shared| {
            execute_configurator_callback(
                shared,
                |configurator| self.subject.prepend_extension(configurator, shared),
                self.subject.as_ref(),
                true,
            )
        })
    }
}

impl<E: ConfigurableExtensionInterface + 'static> ExtensionInterface for AbstractExtension<E> {
    fn class(&self) -> &str {
        self.base.class()
    }

    /// `final load($configs, $container)`.
    fn load(&self, configs: &[PhpArray], container: &mut ContainerBuilder) -> Result<()> {
        Self::with_shared(container, |shared| {
            let tracker: Arc<dyn ContainerFileTracker> = Arc::new(ContainerTracker(shared.clone()));
            let configuration = self.configuration(Some(tracker))?;
            let config = self.base.process_configuration(&configuration, configs)?;
            execute_configurator_callback(
                shared,
                |configurator| self.subject.load_extension(&config, configurator, shared),
                self.subject.as_ref(),
                false,
            )
        })
    }

    fn get_alias(&self) -> String {
        self.alias().unwrap_or_default()
    }

    fn prepend(&self, container: &mut ContainerBuilder) -> Option<Result<()>> {
        Some(PrependExtensionInterface::prepend(self, container))
    }

    fn is_extension(&self) -> bool {
        true
    }

    fn get_processed_configs(&self) -> Option<Vec<PhpArray>> {
        Some(self.base.get_processed_configs())
    }

    fn get_configuration_class(
        &self,
        _config: &[PhpArray],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CONFIGURATION.to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[PhpArray],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        self.configuration(None)
            .ok()
            .map(|c| Box::new(c) as Box<dyn ConfigurationInterface>)
    }
}
