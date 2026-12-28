//! Port of Symfony\Component\Config\Definition\Configuration.php: the
//! configuration of a `ConfigurableInterface` subject, its tree defined
//! by the subject's `configure()`.
//!
//! The `?ContainerBuilder` is a [`ContainerFileTracker`] (see
//! `DefinitionFileLoader`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Configuration.php

use std::fmt;
use std::sync::Arc;

use crate::FileLocator;
use crate::definition::ConfigurableInterface;
use crate::definition::builder::TreeBuilder;
use crate::definition::configuration_interface::ConfigurationInterface;
use crate::definition::configurator::DefinitionConfigurator;
use crate::definition::exception::Error;
use crate::definition::loader::{ContainerFileTracker, DefinitionFileLoader};

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\Configuration";

/// `Configuration`.
pub struct Configuration {
    subject: Arc<dyn ConfigurableInterface>,
    container: Option<Arc<dyn ContainerFileTracker>>,
    alias: String,
}

impl fmt::Debug for Configuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Configuration")
            .field("alias", &self.alias)
            .finish_non_exhaustive()
    }
}

impl Configuration {
    /// `new Configuration($subject, $container, $alias)`.
    pub fn new(
        subject: Arc<dyn ConfigurableInterface>,
        container: Option<Arc<dyn ContainerFileTracker>>,
        alias: &str,
    ) -> Self {
        Self {
            subject,
            container,
            alias: alias.to_owned(),
        }
    }
}

impl ConfigurationInterface for Configuration {
    /// `getConfigTreeBuilder()`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error> {
        let tree_builder = TreeBuilder::with_type(self.alias.as_str(), "array", None)?;
        let file = self.subject.file_name();
        let loader = DefinitionFileLoader::new(
            tree_builder.clone(),
            Arc::new(FileLocator::new([
                php2rs_compatibility_tools::value::path::dirname(&file),
            ])),
            self.container.clone(),
        );
        for (path, definition) in self.subject.definition_files() {
            loader.register(path, definition);
        }
        let configurator = DefinitionConfigurator::new(tree_builder.clone(), loader, &file, &file);
        self.subject.configure(&configurator)?;

        Ok(tree_builder)
    }
}
