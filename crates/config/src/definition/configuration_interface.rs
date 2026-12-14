//! Port of Symfony\Component\Config\Definition\ConfigurationInterface.php:
//! a configuration gives the `TreeBuilder` of its tree.
//!
//! A Rust `TreeBuilder` names the class of its root definition, and
//! `getConfigTreeBuilder()` returns one with an array root. A
//! configuration with a root of another class (`new TreeBuilder($name,
//! 'boolean')`) builds its tree in
//! [`ConfigurationInterface::build_config_tree`]; the processor and the
//! dumpers read the tree from there.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/ConfigurationInterface.php

use crate::definition::base_node::Node;
use crate::definition::builder::TreeBuilder;
use crate::definition::exception::Error;

/// `ConfigurationInterface`.
pub trait ConfigurationInterface {
    /// `getConfigTreeBuilder()`. Building the tree can fail where PHP
    /// throws, so it returns a `Result`.
    fn get_config_tree_builder(&self) -> Result<TreeBuilder, Error>;

    /// `getConfigTreeBuilder()->buildTree()`: overridden by a
    /// configuration whose root is not an array node.
    ///
    /// # Errors
    ///
    /// What building the tree throws.
    fn build_config_tree(&self) -> Result<Node, Error> {
        self.get_config_tree_builder()?.build_tree()
    }
}
