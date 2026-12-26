//! Port of Symfony\Component\Config\Definition\Builder\TreeBuilder.php:
//! the entry point of a configuration tree. It creates the root
//! definition and builds (once) the tree of nodes.
//!
//! `TreeBuilder<C>` names the root's class as upstream's `@template T`
//! does (`'array'` by default); a root of another class than `C` (a type
//! mapped to another class by a custom `NodeBuilder`) is refused when the
//! `TreeBuilder` is created, where PHP would fail at the first call the
//! root does not have.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/config Definition/Builder/TreeBuilder.php

use std::fmt;
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::definition::base_node::Node;
use crate::definition::builder::node_builder::NodeBuilder;
use crate::definition::builder::node_definition::{
    Def, Definition, IntoName, Parent, ParentHandle, class,
};
use crate::definition::exception::{Class, Error};
use crate::definition::scalar_node;
use crate::php::Msg;

pub const CLASS: &str = "Symfony\\Component\\Config\\Definition\\Builder\\TreeBuilder";

struct TreeState {
    tree: Option<Node>,
    root: Def,
}

impl Drop for TreeState {
    fn drop(&mut self) {
        self.root.collect_cycle();
    }
}

/// A `TreeBuilder` whose root definition is of class `C`.
pub struct TreeBuilder<C = class::Array> {
    inner: Arc<Mutex<TreeState>>,
    class: PhantomData<fn() -> C>,
}

impl<C> Clone for TreeBuilder<C> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            class: PhantomData,
        }
    }
}

impl<C> fmt::Debug for TreeBuilder<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TreeBuilder")
    }
}

impl<C> ParentHandle for TreeBuilder<C> {
    fn as_parent(&self) -> Parent {
        Parent::Object(CLASS.to_owned())
    }
}

impl TreeBuilder<class::Array> {
    /// `new TreeBuilder($name)`: an array root.
    pub fn new(name: impl IntoName) -> Result<Self, Error> {
        Self::with_type(name, "array", None)
    }

    /// `new TreeBuilder($name, 'array', $builder)`.
    pub fn with_builder(name: impl IntoName, builder: NodeBuilder) -> Result<Self, Error> {
        Self::with_type(name, "array", Some(builder))
    }
}

impl<C: class::Marker> TreeBuilder<C> {
    fn lock(&self) -> MutexGuard<'_, TreeState> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `new TreeBuilder($name, $type, $builder)`.
    pub fn with_type(
        name: impl IntoName,
        type_name: &str,
        builder: Option<NodeBuilder>,
    ) -> Result<Self, Error> {
        let builder = builder.unwrap_or_default();
        let root = builder.node(name, type_name)?;
        if !<C as class::Marker>::accepts(root.def.builtin()) {
            return Err(Error::new(
                Class::TypeError,
                format!(
                    "{CLASS}::getRootNode(): Return value must be of type {}, {} returned",
                    C::CLASS,
                    root.class()
                ),
            ));
        }
        root.def.set_parent(&Parent::Object(CLASS.to_owned()));
        Ok(Self {
            inner: Arc::new(Mutex::new(TreeState {
                tree: None,
                root: root.def,
            })),
            class: PhantomData,
        })
    }

    /// `getRootNode()`.
    pub fn get_root_node(&self) -> Definition<C, Self> {
        Definition::from_def(self.lock().root.clone(), self.clone())
    }

    /// `buildTree()`: the tree, built once.
    pub fn build_tree(&self) -> Result<Node, Error> {
        let (tree, root) = {
            let s = self.lock();
            (s.tree.clone(), s.root.clone())
        };
        if let Some(tree) = tree {
            return Ok(tree);
        }
        let tree = root.get_node(true)?;
        check_aliases(&tree, 0, &tree.get_path())?;
        self.lock().tree = Some(tree.clone());
        Ok(tree)
    }

    /// `setPathSeparator($separator)`: forgets the built tree.
    pub fn set_path_separator(&self, separator: impl AsRef<[u8]>) {
        let root = {
            let mut s = self.lock();
            s.tree = None;
            s.root.clone()
        };
        root.set_path_separator(separator.as_ref());
    }
}

/// `checkAliases()`: an "`alias_of`" attribute is for a direct child of a root
/// node that accepts arrays.
fn check_aliases(node: &Node, depth: usize, path: &[u8]) -> Result<(), Error> {
    if node.is_base_node() && node.has_attribute(b"alias_of") {
        if depth != 1 {
            return Err(Error::new(
                Class::InvalidDefinition,
                Msg::new("Only the direct children of a root node can declare an \"alias_of\" attribute, but \"")
                    .b(path)
                    .s("\" does."),
            ));
        }

        if node.is_instance_of(scalar_node::CLASS) {
            return Err(Error::new(
                Class::InvalidDefinition,
                Msg::new("The value of a node declaring an \"alias_of\" attribute is forwarded as the configuration of the aliased extension, so the node must accept arrays, but \"")
                    .b(path)
                    .s("\" does not."),
            ));
        }
    }

    if node.is_prototyped_array_node() {
        check_aliases(&node.get_prototype()?, 1 + depth, &[path, b"[]"].concat())?;
    } else if node.is_array_node() {
        for (_, child) in node.get_children()? {
            check_aliases(&child, 1 + depth, &child.get_path())?;
        }
    }
    Ok(())
}
