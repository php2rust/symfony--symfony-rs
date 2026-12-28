//! Port of Symfony\Component\DependencyInjection\Kernel\BundleExtension.php:
//! the container extension of an `AbstractBundle`, whose configuration,
//! `prependExtension()` and `loadExtension()` are the bundle's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dependency-injection Kernel/BundleExtension.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::loader::ContainerFileTracker;
use symfony_config::definition::{ConfigurableInterface, Configuration, ConfigurationInterface};

use crate::container_builder::ContainerBuilder;
use crate::exception::Result;
use crate::extension::extension_trait::{
    ContainerTracker, execute_configurator_callback, with_shared,
};
use crate::extension::{
    ConfigurableExtensionInterface, Extension, ExtensionInterface, PrependExtensionInterface,
};

/// `BundleExtension::class`.
pub const CLASS: &str = "Symfony\\Component\\DependencyInjection\\Kernel\\BundleExtension";

/// `Configuration::class`.
const CONFIGURATION: &str = "Symfony\\Component\\Config\\Definition\\Configuration";

/// `BundleExtension`.
pub struct BundleExtension {
    base: Extension,
    subject: Arc<dyn ConfigurableExtensionInterface>,
    alias: String,
}

impl fmt::Debug for BundleExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BundleExtension")
            .field("alias", &self.alias)
            .finish_non_exhaustive()
    }
}

impl BundleExtension {
    /// `new BundleExtension($subject, $alias)`.
    pub fn new(subject: Arc<dyn ConfigurableExtensionInterface>, alias: &str) -> Self {
        Self {
            base: Extension::new(CLASS),
            subject,
            alias: alias.to_owned(),
        }
    }

    /// The `Extension` base.
    pub const fn base(&self) -> &Extension {
        &self.base
    }

    /// `getConfiguration($config, $container)`: a `Configuration` of the
    /// subject under the alias.
    pub fn configuration(&self, container: Option<Arc<dyn ContainerFileTracker>>) -> Configuration {
        let subject: Arc<dyn ConfigurableInterface> = self.subject.clone();
        Configuration::new(subject, container, &self.alias)
    }
}

impl PrependExtensionInterface for BundleExtension {
    /// `prepend($container)`.
    fn prepend(&self, container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| {
            execute_configurator_callback(
                shared,
                |configurator| self.subject.prepend_extension(configurator, shared),
                self.subject.as_ref(),
                true,
            )
        })
    }
}

impl ExtensionInterface for BundleExtension {
    fn class(&self) -> &str {
        CLASS
    }

    /// `load($configs, $container)`.
    fn load(&self, configs: &[Value], container: &mut ContainerBuilder) -> Result<()> {
        with_shared(container, |shared| {
            let tracker: Arc<dyn ContainerFileTracker> = Arc::new(ContainerTracker(shared.clone()));
            let config = self
                .base
                .process_configuration(&self.configuration(Some(tracker)), configs)?;
            execute_configurator_callback(
                shared,
                |configurator| self.subject.load_extension(&config, configurator, shared),
                self.subject.as_ref(),
                false,
            )
        })
    }

    /// `getAlias()`.
    fn get_alias(&self) -> String {
        self.alias.clone()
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
        _config: &[Value],
        _container: &mut ContainerBuilder,
    ) -> Option<String> {
        Some(CONFIGURATION.to_owned())
    }

    fn get_configuration(
        &self,
        _config: &[Value],
        _container: &ContainerBuilder,
    ) -> Option<Box<dyn ConfigurationInterface>> {
        Some(Box::new(self.configuration(None)))
    }
}
