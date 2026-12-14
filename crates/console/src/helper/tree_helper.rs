//! Port of Symfony\Component\Console\Helper\TreeHelper.php: renders a
//! tree of [`TreeNode`]s.
//!
//! PHP renders through a `RecursiveTreeIterator` over the helper (a
//! `RecursiveIterator`); here `render()` walks the tree depth first, node
//! before children, and asks the [`TreeStyle`] for each line's prefix. A
//! node met twice on the way (`SplObjectStorage`) is a cycle.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/TreeHelper.php

use std::collections::HashSet;

use php_value::PhpArray;

use super::tree_node::TreeNode;
use super::tree_style::TreeStyle;
use crate::exception::{ConsoleError, Result};
use crate::output::shared_output::SharedOutput;

/// `TreeHelper`.
#[derive(Debug)]
pub struct TreeHelper {
    output: SharedOutput,
    node: TreeNode,
    style: TreeStyle,
}

impl TreeHelper {
    /// `createTree($output, $root, $values, $style)`: `$root` `null` is a
    /// root with an empty value.
    pub fn create_tree(
        output: SharedOutput,
        root: Option<TreeNode>,
        values: &PhpArray,
        style: Option<TreeStyle>,
    ) -> Self {
        let node = root.unwrap_or_else(|| TreeNode::new(""));

        Self {
            output,
            node: TreeNode::from_values(values, Some(node)),
            style: style.unwrap_or_default(),
        }
    }

    /// `render()`.
    pub fn render(&self) -> Result<()> {
        self.output
            .with(|output| output.writeln(self.node.get_value()))?;

        let mut visited = HashSet::new();
        self.render_children(&self.node, &mut Vec::new(), &mut visited)
    }

    fn render_children(
        &self,
        node: &TreeNode,
        ancestors: &mut Vec<bool>,
        visited: &mut HashSet<*const ()>,
    ) -> Result<()> {
        let children = node.get_children();
        let count = children.len();
        for (index, child) in children.iter().enumerate() {
            if !visited.insert(child.id()) {
                return Err(ConsoleError::Other {
                    class: "LogicException".to_owned(),
                    message: format!("Cycle detected at node: \"{}\".", child.get_value()),
                });
            }

            let has_next = index + 1 < count;
            let line = format!(
                "{}{}",
                self.style.prefix(ancestors, has_next),
                child.get_value()
            );
            self.output.with(|output| output.writeln(&line))?;

            ancestors.push(has_next);
            let rendered = self.render_children(child, ancestors, visited);
            ancestors.pop();
            rendered?;
        }
        Ok(())
    }
}
