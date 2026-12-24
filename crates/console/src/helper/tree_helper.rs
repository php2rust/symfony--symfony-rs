//! Port of Symfony\Component\Console\Helper\TreeHelper.php: renders a
//! tree of [`TreeNode`]s.
//!
//! PHP renders through a `RecursiveTreeIterator` over the helper (a
//! `RecursiveIterator`); here `render()` walks the tree depth first, node
//! before children, and asks the [`TreeStyle`] for each line's prefix. A
//! node met twice on the way (`SplObjectStorage`) is a cycle.
//!
//! The output is a [`TreeOutput`]: a shared output, a borrowed one (a
//! `SymfonyStyle`'s), or a section the helper owns.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/TreeHelper.php

use std::cell::RefCell;
use std::collections::HashSet;

use php2rs_compatibility_tools::value::PhpArray;

use super::tree_node::TreeNode;
use super::tree_style::TreeStyle;
use crate::exception::{ConsoleError, Result};
use crate::output::console_section_output::ConsoleSectionOutput;
use crate::output::output::OutputInterface;
use crate::output::shared_output::SharedOutput;

/// The output a [`TreeHelper`] renders to.
pub enum TreeOutput<'a> {
    /// An output held by other writers too.
    Shared(SharedOutput),
    /// An output borrowed for the helper's life.
    Borrowed(RefCell<&'a mut dyn OutputInterface>),
    /// A section of a `ConsoleOutput` (`$output->section()`).
    Section(Box<RefCell<ConsoleSectionOutput>>),
}

impl TreeOutput<'_> {
    /// Runs `f` on the output.
    fn with<R>(&self, f: impl FnOnce(&mut dyn OutputInterface) -> R) -> R {
        match self {
            Self::Shared(output) => output.with(f),
            Self::Borrowed(output) => f(&mut **output.borrow_mut()),
            Self::Section(section) => f(&mut *section.borrow_mut()),
        }
    }
}

impl std::fmt::Debug for TreeOutput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Shared(_) => "TreeOutput::Shared",
            Self::Borrowed(_) => "TreeOutput::Borrowed",
            Self::Section(_) => "TreeOutput::Section",
        })
    }
}

impl From<SharedOutput> for TreeOutput<'_> {
    fn from(output: SharedOutput) -> Self {
        Self::Shared(output)
    }
}

impl<'a> From<&'a mut dyn OutputInterface> for TreeOutput<'a> {
    fn from(output: &'a mut dyn OutputInterface) -> Self {
        Self::Borrowed(RefCell::new(output))
    }
}

impl From<ConsoleSectionOutput> for TreeOutput<'_> {
    fn from(section: ConsoleSectionOutput) -> Self {
        Self::Section(Box::new(RefCell::new(section)))
    }
}

/// `TreeHelper`.
#[derive(Debug)]
pub struct TreeHelper<'a> {
    output: TreeOutput<'a>,
    node: TreeNode,
    style: TreeStyle,
}

impl<'a> TreeHelper<'a> {
    /// `createTree($output, $root, $values, $style)`: `$root` `null` is a
    /// root with an empty value.
    pub fn create_tree(
        output: impl Into<TreeOutput<'a>>,
        root: Option<TreeNode>,
        values: &PhpArray,
        style: Option<TreeStyle>,
    ) -> Self {
        let node = root.unwrap_or_else(|| TreeNode::new(""));

        Self {
            output: output.into(),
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
