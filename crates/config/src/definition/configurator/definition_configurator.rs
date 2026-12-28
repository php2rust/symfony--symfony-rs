//! Port of Symfony\Component\Config\Definition\Configurator\DefinitionConfigurator.php:
//! what a definition file or a `ConfigurableInterface` subject is given to
//! define a configuration tree: its root node, and imports of other
//! definition files.
//!
//! Upstream's `@template T` names the root's type; the trees built here
//! (by `Configuration` and the definition files it imports) have an
//! array root, as `Configuration` makes them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Configurator/DefinitionConfigurator.php

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Value;

use crate::Error;
use crate::definition::builder::{ArrayNodeDefinition, TreeBuilder};
use crate::definition::loader::DefinitionFileLoader;

pub const CLASS: &str =
    "Symfony\\Component\\Config\\Definition\\Configurator\\DefinitionConfigurator";

/// `DefinitionConfigurator`.
#[derive(Clone)]
pub struct DefinitionConfigurator {
    tree_builder: TreeBuilder,
    loader: Arc<DefinitionFileLoader>,
    path: Vec<u8>,
    file: Vec<u8>,
}

impl fmt::Debug for DefinitionConfigurator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DefinitionConfigurator")
            .field("path", &String::from_utf8_lossy(&self.path))
            .field("file", &String::from_utf8_lossy(&self.file))
            .finish_non_exhaustive()
    }
}

impl DefinitionConfigurator {
    /// `new DefinitionConfigurator($treeBuilder, $loader, $path, $file)`.
    pub fn new(
        tree_builder: TreeBuilder,
        loader: Arc<DefinitionFileLoader>,
        path: &[u8],
        file: &[u8],
    ) -> Self {
        Self {
            tree_builder,
            loader,
            path: path.to_vec(),
            file: file.to_vec(),
        }
    }

    /// `import($resource, $type, $ignoreErrors)`: imports definition
    /// files, relative to this one's directory.
    pub fn import(
        &self,
        resource: impl AsRef<[u8]>,
        r#type: Option<&[u8]>,
        ignore_errors: bool,
    ) -> Result<(), Error> {
        self.loader
            .set_current_dir(&php2rs_compatibility_tools::value::path::dirname(
                &self.path,
            ));
        self.loader.import(
            &Value::string(resource.as_ref().to_vec()),
            r#type,
            ignore_errors,
            Some(&self.file),
        )?;
        Ok(())
    }

    /// `rootNode()`.
    pub fn root_node(&self) -> ArrayNodeDefinition<TreeBuilder> {
        self.tree_builder.get_root_node()
    }

    /// What the container that the tree is made for knows of the
    /// application's classes (see `ContainerFileTracker::classes()`).
    pub fn classes(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        self.loader.classes()
    }

    /// `setPathSeparator($separator)`.
    pub fn set_path_separator(&self, separator: impl AsRef<[u8]>) {
        self.tree_builder.set_path_separator(separator);
    }
}
