//! Port of Symfony\Component\Form\Flow\StepFlowNode.php.
//!
//! PHP links the nodes with object references. Here all nodes of one
//! forest are in one shared list, in depth-first order, and a node is a
//! position in that list.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/StepFlowNode.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

use super::step_flow_builder::StepRef;
use crate::callable::Callable;
use crate::exception::{Class, Error};

/// `StepFlowNode::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\StepFlowNode";

/// The properties of one node; the links are positions in the forest.
#[derive(Debug)]
struct Data {
    name: String,
    skip: Option<Callable>,
    group: bool,
    parent: Option<usize>,
    children: Vec<usize>,
    previous_sibling: Option<usize>,
    next_sibling: Option<usize>,
}

/// `StepFlowNode`: a step in the tree of steps.
#[derive(Debug, Clone)]
pub struct StepFlowNode {
    forest: Arc<Vec<Data>>,
    index: usize,
}

impl StepFlowNode {
    /// `StepFlowNode::fromArray($steps)`.
    pub fn from_array(steps: &[String]) -> Vec<Self> {
        let last = steps.len().saturating_sub(1);
        let forest = steps
            .iter()
            .enumerate()
            .map(|(index, name)| Data {
                name: name.clone(),
                skip: None,
                group: false,
                parent: None,
                children: Vec::new(),
                previous_sibling: index.checked_sub(1),
                next_sibling: (index < last).then_some(index + 1),
            })
            .collect();
        Self::nodes(&Arc::new(forest), 0..steps.len())
    }

    /// `StepFlowNode::fromConfig($steps)`: a forest from ordered step
    /// configs.
    ///
    /// # Errors
    ///
    /// `LogicException` for a group without child steps.
    pub fn from_config(steps: &[(String, StepRef)]) -> Result<Vec<Self>, Error> {
        let mut forest = Vec::new();
        let roots = Self::add_level(&mut forest, steps, None)?;
        Ok(Self::nodes(&Arc::new(forest), roots))
    }

    /// Adds steps with one parent, each before its children, and gives
    /// their positions.
    fn add_level(
        forest: &mut Vec<Data>,
        steps: &[(String, StepRef)],
        parent: Option<usize>,
    ) -> Result<Vec<usize>, Error> {
        let mut level: Vec<usize> = Vec::with_capacity(steps.len());

        for (name, step) in steps {
            let index = forest.len();
            let previous = level.last().copied();
            if let Some(previous) = previous.and_then(|previous| forest.get_mut(previous)) {
                previous.next_sibling = Some(index);
            }
            let group = step.is_group();
            forest.push(Data {
                name: name.clone(),
                skip: step.get_skip(),
                group,
                parent,
                children: Vec::new(),
                previous_sibling: previous,
                next_sibling: None,
            });

            let children = step.get_steps();
            if !children.is_empty() {
                let children = Self::add_level(forest, &children, Some(index))?;
                if let Some(node) = forest.get_mut(index) {
                    node.children = children;
                }
            } else if group {
                return Err(Error::new(
                    Class::Logic,
                    format!("Step \"{name}\" is marked as group but has no child steps."),
                ));
            }

            level.push(index);
        }

        Ok(level)
    }

    /// The nodes at some positions.
    fn nodes(forest: &Arc<Vec<Data>>, positions: impl IntoIterator<Item = usize>) -> Vec<Self> {
        positions
            .into_iter()
            .map(|index| Self {
                forest: Arc::clone(forest),
                index,
            })
            .collect()
    }

    fn data(&self) -> &Data {
        &self.forest[self.index]
    }

    fn at(&self, index: usize) -> Self {
        Self {
            forest: Arc::clone(&self.forest),
            index,
        }
    }

    /// `getName()`.
    pub fn get_name(&self) -> &str {
        &self.data().name
    }

    /// `getParent()`.
    pub fn get_parent(&self) -> Option<Self> {
        self.data().parent.map(|index| self.at(index))
    }

    /// `getChildren()`.
    pub fn get_children(&self) -> Vec<Self> {
        Self::nodes(&self.forest, self.data().children.iter().copied())
    }

    /// `getNextSibling()`.
    pub fn get_next_sibling(&self) -> Option<Self> {
        self.data().next_sibling.map(|index| self.at(index))
    }

    /// `getPreviousSibling()`.
    pub fn get_previous_sibling(&self) -> Option<Self> {
        self.data().previous_sibling.map(|index| self.at(index))
    }

    /// `isGroup()`.
    pub fn is_group(&self) -> bool {
        self.data().group
    }

    /// `getSkip()`.
    pub fn get_skip(&self) -> Option<Callable> {
        self.data().skip.clone()
    }

    /// `isGroupOrSkipped($data)`: a step is also skipped when one of its
    /// ancestors is.
    ///
    /// # Errors
    ///
    /// What a skip closure throws.
    pub fn is_group_or_skipped(&self, data: &Value) -> Result<bool, Error> {
        if self.is_group() {
            return Ok(true);
        }

        let mut node = Some(self.clone());
        while let Some(current) = node {
            if let Some(skip) = &current.data().skip
                && skip.call(std::slice::from_ref(data))?.is_truthy()
            {
                return Ok(true);
            }
            node = current.get_parent();
        }

        Ok(false)
    }

    /// `getNextInTraversal()`: the next node in depth-first pre-order.
    pub fn get_next_in_traversal(&self) -> Option<Self> {
        if let Some(child) = self.data().children.first() {
            return Some(self.at(*child));
        }

        let mut node = Some(self.clone());
        while let Some(current) = node {
            if let Some(next) = current.get_next_sibling() {
                return Some(next);
            }
            node = current.get_parent();
        }

        None
    }

    /// `getPreviousInTraversal()`: the previous node in depth-first
    /// pre-order.
    pub fn get_previous_in_traversal(&self) -> Option<Self> {
        self.get_previous_sibling().map_or_else(
            || self.get_parent(),
            |sibling| Some(sibling.get_deepest_last_descendant()),
        )
    }

    /// `getDeepestLastDescendant()`.
    fn get_deepest_last_descendant(&self) -> Self {
        let mut index = self.index;
        while let Some(last) = self.forest[index].children.last() {
            index = *last;
        }
        self.at(index)
    }

    /// The node as a PHP value.
    pub fn value(&self) -> Value {
        Value::new_object(self.clone())
    }

    /// The node of a value that holds one.
    pub fn of(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().cloned()
    }

    /// Nodes as a PHP list.
    pub(crate) fn list(nodes: &[Self]) -> Value {
        Value::from(PhpArray::list(nodes.iter().map(Self::value)))
    }
}

impl PartialEq for StepFlowNode {
    /// The same node (`===`).
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.forest, &other.forest) && self.index == other.index
    }
}

impl Eq for StepFlowNode {}

/// An optional node as a value.
fn optional(node: Option<StepFlowNode>) -> Value {
    node.map_or(Value::Null, |node| node.value())
}

impl PhpObject for StepFlowNode {
    fn class(&self) -> &str {
        CLASS
    }

    /// The links to the parent and the siblings are left out: they go
    /// back to this node.
    fn properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        for (name, value) in [
            ("children", Self::list(&self.get_children())),
            ("name", Value::from(self.get_name())),
            (
                "skip",
                self.get_skip().map_or(Value::Null, |skip| skip.to_value()),
            ),
            ("group", Value::Bool(self.is_group())),
        ] {
            properties.insert(format!("\0{CLASS}\0{name}").as_str(), value);
        }
        properties
    }

    fn methods(&self) -> Vec<String> {
        [
            "getName",
            "getParent",
            "getChildren",
            "getNextSibling",
            "getPreviousSibling",
            "isGroup",
            "getSkip",
            "isGroupOrSkipped",
            "getNextInTraversal",
            "getPreviousInTraversal",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getname" => Value::from(self.get_name()),
            "getparent" => optional(self.get_parent()),
            "getchildren" => Self::list(&self.get_children()),
            "getnextsibling" => optional(self.get_next_sibling()),
            "getprevioussibling" => optional(self.get_previous_sibling()),
            "isgroup" => Value::Bool(self.is_group()),
            "getskip" => self.get_skip().map_or(Value::Null, |skip| skip.to_value()),
            "isgrouporskipped" => {
                return Some(
                    self.is_group_or_skipped(arguments.first().unwrap_or(&Value::Null))
                        .map(Value::Bool)
                        .map_err(|e| e.to_thrown()),
                );
            }
            "getnextintraversal" => optional(self.get_next_in_traversal()),
            "getpreviousintraversal" => optional(self.get_previous_in_traversal()),
            _ => return None,
        }))
    }
}
