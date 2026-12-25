//! Port of Symfony\Component\Console\Helper\TreeNode.php: a node of a
//! tree, with a value and children.
//!
//! PHP shares node objects: a node added to a parent can still be given
//! children, and a node can be its own ancestor (which `TreeHelper`
//! refuses when it renders). A [`TreeNode`] is a handle to the shared node.
//! A child is a node or a callable that gives nodes (PHP's generator
//! function), called each time the children are read.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/TreeNode.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// `callable(): iterable<TreeNode>`.
pub type ChildrenCallable = Arc<dyn Fn() -> Vec<TreeNode> + Send + Sync>;

/// A child given to `addChild()`.
#[derive(Clone)]
pub enum TreeChild {
    Node(TreeNode),
    Callable(ChildrenCallable),
}

impl TreeChild {
    /// A callable that gives the children.
    pub fn callable(callable: impl Fn() -> Vec<TreeNode> + Send + Sync + 'static) -> Self {
        Self::Callable(Arc::new(callable))
    }
}

impl From<TreeNode> for TreeChild {
    fn from(node: TreeNode) -> Self {
        Self::Node(node)
    }
}

impl From<&TreeNode> for TreeChild {
    fn from(node: &TreeNode) -> Self {
        Self::Node(node.clone())
    }
}

/// A string child: `new TreeNode($node)`.
impl From<&str> for TreeChild {
    fn from(value: &str) -> Self {
        Self::Node(TreeNode::new(value))
    }
}

impl From<String> for TreeChild {
    fn from(value: String) -> Self {
        Self::Node(TreeNode::new(&value))
    }
}

struct Node {
    value: String,
    children: Mutex<Vec<TreeChild>>,
}

/// `TreeNode`.
#[derive(Clone)]
pub struct TreeNode(Arc<Node>);

impl fmt::Debug for TreeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TreeNode").field(&self.0.value).finish()
    }
}

impl TreeNode {
    /// `new TreeNode($value)`.
    pub fn new(value: &str) -> Self {
        Self(Arc::new(Node {
            value: value.to_owned(),
            children: Mutex::new(Vec::new()),
        }))
    }

    /// `new TreeNode($value, $children)`.
    pub fn with_children(value: &str, children: impl IntoIterator<Item = TreeChild>) -> Self {
        let node = Self::new(value);
        for child in children {
            node.add_child(child);
        }
        node
    }

    /// `fromValues($nodes, $node)`: an iterable value (an array) is a node
    /// named by its key, with the value's children; any other value is a
    /// leaf of its PHP string.
    pub fn from_values(nodes: &PhpArray, node: Option<Self>) -> Self {
        let node = node.unwrap_or_else(|| Self::new(""));
        for (key, value) in nodes.iter() {
            if let Some(child) = value
                .as_object()
                .and_then(|object| object.downcast_ref::<Self>())
            {
                node.add_child(child.clone());
            } else if let Value::Array(values) = value {
                let child = Self::new(&String::from_utf8_lossy(&key.bytes()));
                Self::from_values(values, Some(child.clone()));
                node.add_child(child);
            } else {
                let value = value
                    .to_php_string()
                    .map_or_else(String::new, |value| value.to_string_lossy().into_owned());
                node.add_child(Self::new(&value));
            }
        }

        node
    }

    /// `getValue()`.
    pub fn get_value(&self) -> &str {
        &self.0.value
    }

    /// `addChild($node)`: returns the node itself.
    pub fn add_child(&self, node: impl Into<TreeChild>) -> &Self {
        self.0
            .children
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(node.into());

        self
    }

    /// `getChildren()`: the nodes, with each callable's nodes in its
    /// place.
    pub fn get_children(&self) -> Vec<Self> {
        let children = self
            .0
            .children
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut nodes = Vec::new();
        for child in children {
            match child {
                TreeChild::Callable(callable) => nodes.extend(callable()),
                TreeChild::Node(node) => nodes.push(node),
            }
        }
        nodes
    }

    /// `count()`.
    pub fn count(&self) -> usize {
        self.get_children().len()
    }

    /// `$a === $b`: the same node.
    pub fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// The node's identity, for `SplObjectStorage`.
    pub(super) fn id(&self) -> *const () {
        Arc::as_ptr(&self.0).cast()
    }
}

/// `__toString()`.
/// `Symfony\Component\Console\Helper\TreeNode` among the values of
/// [`TreeNode::from_values`].
impl PhpObject for TreeNode {
    fn class(&self) -> &'static str {
        "Symfony\\Component\\Console\\Helper\\TreeNode"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl fmt::Display for TreeNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.value)
    }
}
