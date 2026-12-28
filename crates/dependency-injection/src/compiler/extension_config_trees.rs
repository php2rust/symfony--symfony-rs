//! Port of Symfony\Component\DependencyInjection\Compiler\ExtensionConfigTrees.php:
//! builds the configuration trees of the extensions once for the passes
//! that dump them.
//!
//! `is_subclass_of($bundle, BundleInterface::class)` and `new $bundle()`
//! go through the kernel's bundle classes (the container builder's
//! [`ContainerBuilder::bundle_classes`]).
//!
//! Upstream: symfony/dependency-injection Compiler/ExtensionConfigTrees.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_config::definition::Node;

use super::CompilerPassInterface;
use crate::container_builder::ContainerBuilder;
use crate::exception::Result;
use crate::extension::ExtensionInterface;
use crate::loader::from_config_error;

/// The configuration tree of one extension.
#[derive(Clone)]
pub struct ExtensionConfigTree {
    pub alias: String,
    pub extension: Arc<dyn ExtensionInterface>,
    pub tree: Node,
    /// The environments of the bundle of the extension, or `None` when no
    /// bundle declares it.
    pub envs: Option<PhpArray>,
}

/// `@internal final class ExtensionConfigTrees`. Copies are the same
/// object.
#[derive(Clone)]
pub struct ExtensionConfigTrees {
    bundles_definition: PhpArray,
    trees: Arc<Mutex<Option<Vec<ExtensionConfigTree>>>>,
}

impl fmt::Debug for ExtensionConfigTrees {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionConfigTrees")
            .field("bundles_definition", &self.bundles_definition)
            .finish_non_exhaustive()
    }
}

impl ExtensionConfigTrees {
    /// `new ExtensionConfigTrees($bundlesDefinition)`: the environments of
    /// each bundle class.
    pub fn new(bundles_definition: PhpArray) -> Self {
        Self {
            bundles_definition,
            trees: Arc::default(),
        }
    }

    /// `get($container)`: the trees, bundles first, then the other
    /// registered extensions.
    pub fn get(&self, container: &ContainerBuilder) -> Result<Vec<ExtensionConfigTree>> {
        let cached = self
            .trees
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(trees) = cached {
            return Ok(trees);
        }

        let mut trees = Vec::new();
        let mut registered_extensions: Vec<(String, Arc<dyn ExtensionInterface>)> = container
            .get_extensions()
            .iter()
            .map(|(alias, extension)| (alias.to_owned(), Arc::clone(extension)))
            .collect();
        let bundle_classes = container.bundle_classes().clone();
        for (bundle, envs) in self.bundles_definition.iter() {
            let bundle = String::from_utf8_lossy(&bundle.bytes()).into_owned();
            if !bundle_classes.exists(&bundle) {
                continue;
            }

            let Some(mut extension) = bundle_classes
                .instantiate(&bundle)?
                .get_container_extension()?
            else {
                continue;
            };

            let alias = extension.get_alias();
            if let Some(i) = registered_extensions.iter().position(|(a, _)| *a == alias) {
                extension = registered_extensions.remove(i).1;
            }

            if let Some(tree) = build_tree(&extension, container)? {
                trees.push(ExtensionConfigTree {
                    alias,
                    extension,
                    tree,
                    envs: Some(match envs {
                        Value::Array(envs) => envs.clone(),
                        _ => PhpArray::new(),
                    }),
                });
            }
        }

        for (alias, extension) in registered_extensions {
            if let Some(tree) = build_tree(&extension, container)? {
                trees.push(ExtensionConfigTree {
                    alias,
                    extension,
                    tree,
                    envs: None,
                });
            }
        }

        *self.trees.lock().unwrap_or_else(PoisonError::into_inner) = Some(trees.clone());
        Ok(trees)
    }
}

impl CompilerPassInterface for ExtensionConfigTrees {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\DependencyInjection\\Compiler\\ExtensionConfigTrees"
    }

    /// Releases the trees, once the passes that need them ran.
    fn process(&mut self, _container: &mut ContainerBuilder) -> Result<()> {
        let trees = self
            .trees
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        for tree in trees.unwrap_or_default() {
            tree.tree.collect_cycle();
        }
        Ok(())
    }
}

/// `buildTree($extension, $container)`: `None` for an extension without a
/// configuration or with an empty one.
fn build_tree(
    extension: &Arc<dyn ExtensionInterface>,
    container: &ContainerBuilder,
) -> Result<Option<Node>> {
    let Some(configuration) = extension.get_configuration(&[], container) else {
        return Ok(None);
    };

    let tree = configuration
        .build_config_tree()
        .map_err(|e| from_config_error(&e))?;

    if tree.is_array_node()
        && !tree.is_prototyped_array_node()
        && tree
            .get_children()
            .map_err(|e| from_config_error(&e))?
            .is_empty()
    {
        return Ok(None);
    }

    Ok(Some(tree))
}

/// `is_dir($dir) && is_writable($dir)`.
pub(super) fn is_writable_dir(dir: &str) -> bool {
    std::fs::metadata(dir).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
}
