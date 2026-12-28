//! Port of Symfony\Component\Form\Flow\FormFlowCursor.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/FormFlowCursor.php

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpObject, Thrown, Value};

use super::step_flow_builder::StepRef;
use super::step_flow_node::StepFlowNode;
use crate::exception::{Class, Error};

/// `FormFlowCursor::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\FormFlowCursor";

/// `FormFlowCursor`: the steps of a flow and the current one.
#[derive(Debug, Clone)]
pub struct FormFlowCursor {
    roots: Vec<StepFlowNode>,
    /// All nodes, in depth-first pre-order.
    nodes: Vec<StepFlowNode>,
    steps: Vec<String>,
    current_step: StepFlowNode,
    data: Value,
}

impl FormFlowCursor {
    /// `new FormFlowCursor($steps, $currentStep)` with step names.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without steps, or when the step is not
    /// one of the steps.
    pub fn new(steps: &[String], current_step: &str) -> Result<Self, Error> {
        Self::from_nodes(StepFlowNode::from_array(steps), current_step, Value::Null)
    }

    /// `new FormFlowCursor($steps, $currentStep, $data)` with step
    /// configs. The data is used to evaluate the skip conditions of the
    /// previous steps; with null, only groups are not navigable.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` without steps, or when the step is not
    /// one of the steps; `LogicException` for a group without steps.
    pub fn from_config(
        steps: &[(String, StepRef)],
        current_step: &str,
        data: Value,
    ) -> Result<Self, Error> {
        Self::from_nodes(StepFlowNode::from_config(steps)?, current_step, data)
    }

    fn from_nodes(
        roots: Vec<StepFlowNode>,
        current_step: &str,
        data: Value,
    ) -> Result<Self, Error> {
        let Some(first) = roots.first().cloned() else {
            return Err(Error::new(
                Class::InvalidArgument,
                "The $steps argument must be a list of step names or a list of step configs.",
            ));
        };

        let nodes: Vec<StepFlowNode> =
            std::iter::successors(Some(first.clone()), StepFlowNode::get_next_in_traversal)
                .collect();
        let cursor = Self {
            roots,
            steps: nodes
                .iter()
                .map(|node| node.get_name().to_owned())
                .collect(),
            nodes,
            current_step: first,
            data,
        };
        cursor.with_current_step(current_step)
    }

    /// `getSteps()`: the names of all steps in depth-first pre-order.
    pub fn get_steps(&self) -> &[String] {
        &self.steps
    }

    /// `getTotalSteps()`.
    pub const fn get_total_steps(&self) -> usize {
        self.steps.len()
    }

    /// `getStepIndex()`: the position of the current step among all steps.
    pub fn get_step_index(&self) -> usize {
        self.get_step_index_of(self.current_step.get_name())
    }

    /// `getStepIndexOf($name)`. As in PHP, 0 for an unknown step (`false`
    /// becomes an int).
    pub fn get_step_index_of(&self, name: &str) -> usize {
        self.steps
            .iter()
            .position(|step| step == name)
            .unwrap_or_default()
    }

    /// `getParentStep()`.
    pub fn get_parent_step(&self) -> Option<String> {
        self.current_step.get_parent().as_ref().map(name_of)
    }

    /// `getChildSteps()`.
    pub fn get_child_steps(&self) -> Vec<String> {
        self.current_step
            .get_children()
            .iter()
            .map(|node| node.get_name().to_owned())
            .collect()
    }

    /// `getFirstStep()`: the first navigable step.
    ///
    /// # Errors
    ///
    /// `LogicException` when there is none, and what a skip closure throws.
    pub fn get_first_step(&self) -> Result<&str, Error> {
        for node in &self.nodes {
            if self.is_navigable(node)? {
                return Ok(node.get_name());
            }
        }

        Err(no_visitable_step())
    }

    /// `getPreviousStep()`.
    pub fn get_previous_step(&self) -> Option<String> {
        self.current_step
            .get_previous_in_traversal()
            .as_ref()
            .map(name_of)
    }

    /// `getCurrentStep()`.
    pub fn get_current_step(&self) -> &str {
        self.current_step.get_name()
    }

    /// `withCurrentStep($step)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the step is not one of the steps.
    pub fn with_current_step(&self, step: &str) -> Result<Self, Error> {
        Ok(Self {
            current_step: self.get_step_node(step)?,
            ..self.clone()
        })
    }

    /// `getNextStep()`.
    pub fn get_next_step(&self) -> Option<String> {
        self.current_step
            .get_next_in_traversal()
            .as_ref()
            .map(name_of)
    }

    /// `getLastStep()`: the last step that is not a group.
    ///
    /// # Errors
    ///
    /// `LogicException` when there is none.
    pub fn get_last_step(&self) -> Result<&str, Error> {
        self.nodes
            .iter()
            .rev()
            .find(|node| !node.is_group())
            .map(StepFlowNode::get_name)
            .ok_or_else(no_visitable_step)
    }

    /// `isFirstStep()`.
    ///
    /// # Errors
    ///
    /// What a skip closure throws.
    pub fn is_first_step(&self) -> Result<bool, Error> {
        Ok(!self.can_move_back()?)
    }

    /// `isLastStep()`.
    pub fn is_last_step(&self) -> bool {
        !self.can_move_next()
    }

    /// `canMoveBack()`.
    ///
    /// # Errors
    ///
    /// What a skip closure throws.
    pub fn can_move_back(&self) -> Result<bool, Error> {
        let mut node = self.current_step.get_previous_in_traversal();
        while let Some(previous) = node {
            if self.is_navigable(&previous)? {
                return Ok(true);
            }
            node = previous.get_previous_in_traversal();
        }

        Ok(false)
    }

    /// `canMoveNext()`.
    pub fn can_move_next(&self) -> bool {
        std::iter::successors(
            self.current_step.get_next_in_traversal(),
            StepFlowNode::get_next_in_traversal,
        )
        .any(|node| !node.is_group())
    }

    /// `getCurrentStepNode()`.
    pub const fn get_current_step_node(&self) -> &StepFlowNode {
        &self.current_step
    }

    /// `getStepNode($name)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the step is not one of the steps.
    pub fn get_step_node(&self, name: &str) -> Result<StepFlowNode, Error> {
        // the map of names keeps the last node of a name
        self.nodes
            .iter()
            .rfind(|node| node.get_name() == name)
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    Class::InvalidArgument,
                    format!(
                        "Step \"{name}\" does not exist. Available steps are: \"{}\".",
                        self.steps.join("\", \"")
                    ),
                )
            })
    }

    /// `getRootStepNodes()`.
    pub fn get_root_step_nodes(&self) -> &[StepFlowNode] {
        &self.roots
    }

    /// `isNavigable($node)`.
    fn is_navigable(&self, node: &StepFlowNode) -> Result<bool, Error> {
        if matches!(self.data, Value::Null) {
            return Ok(!node.is_group());
        }

        Ok(!node.is_group_or_skipped(&self.data)?)
    }

    /// The cursor as a PHP value.
    pub fn value(&self) -> Value {
        Value::new_object(self.clone())
    }

    /// The cursor of a value that holds one.
    pub fn of(value: &Value) -> Option<Self> {
        value.as_object()?.downcast_ref::<Self>().cloned()
    }
}

/// The name of a node.
fn name_of(node: &StepFlowNode) -> String {
    node.get_name().to_owned()
}

/// The exception when all steps are groups or skipped.
fn no_visitable_step() -> Error {
    Error::new(Class::Logic, "No visitable step found.")
}

/// An optional step as a value.
fn optional(step: Option<String>) -> Value {
    step.map_or(Value::Null, |step| Value::from(step.as_str()))
}

/// Step names as a PHP list.
fn names(steps: &[String]) -> Value {
    Value::from(PhpArray::list(
        steps.iter().map(|step| Value::from(step.as_str())),
    ))
}

/// A count as a PHP int.
fn int(count: usize) -> Value {
    Value::Int(i64::try_from(count).unwrap_or(i64::MAX))
}

impl PhpObject for FormFlowCursor {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        let mut step_map = PhpArray::new();
        for node in &self.nodes {
            step_map.insert(Key::from_bytes(node.get_name().as_bytes()), node.value());
        }

        let mut properties = PhpArray::new();
        for (name, value) in [
            ("roots", StepFlowNode::list(&self.roots)),
            ("stepMap", Value::Array(step_map)),
            ("steps", names(&self.steps)),
            ("currentStep", self.current_step.value()),
            ("data", self.data.clone()),
        ] {
            properties.insert(format!("\0{CLASS}\0{name}").as_str(), value);
        }
        properties
    }

    fn methods(&self) -> Vec<String> {
        [
            "getSteps",
            "getTotalSteps",
            "getStepIndex",
            "getStepIndexOf",
            "getParentStep",
            "getChildSteps",
            "getFirstStep",
            "getPreviousStep",
            "getCurrentStep",
            "withCurrentStep",
            "getNextStep",
            "getLastStep",
            "isFirstStep",
            "isLastStep",
            "canMoveBack",
            "canMoveNext",
            "getCurrentStepNode",
            "getStepNode",
            "getRootStepNodes",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let step = || {
            arguments
                .first()
                .and_then(Value::to_php_string)
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        let result = match name.to_ascii_lowercase().as_str() {
            "getsteps" => Ok(names(&self.steps)),
            "gettotalsteps" => Ok(int(self.get_total_steps())),
            "getstepindex" => Ok(int(self.get_step_index())),
            "getstepindexof" => Ok(int(self.get_step_index_of(&step()))),
            "getparentstep" => Ok(optional(self.get_parent_step())),
            "getchildsteps" => Ok(names(&self.get_child_steps())),
            "getfirststep" => self.get_first_step().map(Value::from),
            "getpreviousstep" => Ok(optional(self.get_previous_step())),
            "getcurrentstep" => Ok(Value::from(self.get_current_step())),
            "withcurrentstep" => self.with_current_step(&step()).map(|cursor| cursor.value()),
            "getnextstep" => Ok(optional(self.get_next_step())),
            "getlaststep" => self.get_last_step().map(Value::from),
            "isfirststep" => self.is_first_step().map(Value::Bool),
            "islaststep" => Ok(Value::Bool(self.is_last_step())),
            "canmoveback" => self.can_move_back().map(Value::Bool),
            "canmovenext" => Ok(Value::Bool(self.can_move_next())),
            "getcurrentstepnode" => Ok(self.current_step.value()),
            "getstepnode" => self.get_step_node(&step()).map(|node| node.value()),
            "getrootstepnodes" => Ok(StepFlowNode::list(&self.roots)),
            _ => return None,
        };
        Some(result.map_err(|e| e.to_thrown()))
    }
}
