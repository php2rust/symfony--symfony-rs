//! Port of Symfony\Component\Config\Definition\ConfigurableInterface.php:
//! something that defines its own configuration tree.
//!
//! `Configuration` finds the subject's class file with
//! `ReflectionObject::getFileName()` and imports definition files
//! relative to it; a Rust subject gives that path
//! ([`ConfigurableInterface::file_name`]) and the Rust ports of the
//! definition files it imports
//! ([`ConfigurableInterface::definition_files`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/ConfigurableInterface.php

use crate::Error;
use crate::definition::configurator::DefinitionConfigurator;
use crate::definition::loader::DefinitionFile;

/// `ConfigurableInterface`.
pub trait ConfigurableInterface: Send + Sync {
    /// `configure($definition)`: generates the configuration tree
    /// builder.
    fn configure(&self, definition: &DefinitionConfigurator) -> Result<(), Error>;

    /// `(new \ReflectionObject($this))->getFileName()`: the path of the
    /// PHP file that declares the subject's class.
    fn file_name(&self) -> Vec<u8>;

    /// The Rust ports of the PHP definition files `configure()` imports,
    /// by path.
    fn definition_files(&self) -> Vec<(Vec<u8>, DefinitionFile)> {
        Vec::new()
    }
}
