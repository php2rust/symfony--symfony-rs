//! Port of Symfony\Component\Form\Flow\FormFlowCursor.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Flow/FormFlowCursor.php

use php_value::{PhpArray, PhpObject, Thrown, Value};

use crate::exception::{Class, Error};

/// `FormFlowCursor::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Flow\\FormFlowCursor";

/// `FormFlowCursor`: the steps of a flow and the current one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormFlowCursor {
    steps: Vec<String>,
    current_step: String,
}

impl FormFlowCursor {
    /// `new FormFlowCursor($steps, $currentStep)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the step is not one of the steps.
    pub fn new(steps: Vec<String>, current_step: &str) -> Result<Self, Error> {
        if !steps.iter().any(|step| step == current_step) {
            return Err(Error::new(
                Class::InvalidArgument,
                format!(
                    "Step \"{current_step}\" does not exist. Available steps are: \"{}\".",
                    steps.join("\", \"")
                ),
            ));
        }
        Ok(Self {
            steps,
            current_step: current_step.to_owned(),
        })
    }

    /// `getSteps()`.
    pub fn get_steps(&self) -> &[String] {
        &self.steps
    }

    /// `getTotalSteps()`.
    pub fn get_total_steps(&self) -> usize {
        self.steps.len()
    }

    /// The position of the current step.
    fn position(&self) -> usize {
        self.steps
            .iter()
            .position(|step| *step == self.current_step)
            .unwrap_or_default()
    }

    /// `getStepIndex()`.
    pub fn get_step_index(&self) -> usize {
        self.position()
    }

    /// `getFirstStep()`.
    pub fn get_first_step(&self) -> &str {
        self.steps.first().map_or("", String::as_str)
    }

    /// `getPreviousStep()`.
    pub fn get_previous_step(&self) -> Option<&str> {
        let position = self.position().checked_sub(1)?;
        self.steps.get(position).map(String::as_str)
    }

    /// `getCurrentStep()`.
    pub fn get_current_step(&self) -> &str {
        &self.current_step
    }

    /// `withCurrentStep($step)`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` when the step is not one of the steps.
    pub fn with_current_step(&self, step: &str) -> Result<Self, Error> {
        Self::new(self.steps.clone(), step)
    }

    /// `getNextStep()`.
    pub fn get_next_step(&self) -> Option<&str> {
        self.steps.get(self.position() + 1).map(String::as_str)
    }

    /// `getLastStep()`.
    pub fn get_last_step(&self) -> &str {
        self.steps.last().map_or("", String::as_str)
    }

    /// `isFirstStep()`.
    pub fn is_first_step(&self) -> bool {
        self.position() == 0
    }

    /// `isLastStep()`.
    pub fn is_last_step(&self) -> bool {
        self.steps.len() == self.position() + 1
    }

    /// `canMoveBack()`.
    pub fn can_move_back(&self) -> bool {
        self.get_previous_step().is_some()
    }

    /// `canMoveNext()`.
    pub fn can_move_next(&self) -> bool {
        self.get_next_step().is_some()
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

/// An optional step as a value.
fn optional(step: Option<&str>) -> Value {
    step.map_or(Value::Null, Value::from)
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
        let mut properties = PhpArray::new();
        properties.insert(
            "\0Symfony\\Component\\Form\\Flow\\FormFlowCursor\0steps",
            Value::from(PhpArray::list(
                self.steps.iter().map(|step| Value::from(step.as_str())),
            )),
        );
        properties.insert(
            "\0Symfony\\Component\\Form\\Flow\\FormFlowCursor\0currentStep",
            Value::from(self.current_step.as_str()),
        );
        properties
    }

    fn methods(&self) -> Vec<String> {
        [
            "getSteps",
            "getTotalSteps",
            "getStepIndex",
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
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        Some(Ok(match name.to_ascii_lowercase().as_str() {
            "getsteps" => Value::from(PhpArray::list(
                self.steps.iter().map(|step| Value::from(step.as_str())),
            )),
            "gettotalsteps" => int(self.get_total_steps()),
            "getstepindex" => int(self.get_step_index()),
            "getfirststep" => Value::from(self.get_first_step()),
            "getpreviousstep" => optional(self.get_previous_step()),
            "getcurrentstep" => Value::from(self.get_current_step()),
            "withcurrentstep" => {
                let step = arguments
                    .first()
                    .and_then(Value::to_php_string)
                    .unwrap_or_default();
                return Some(
                    self.with_current_step(&step.to_string_lossy())
                        .map(|cursor| cursor.value())
                        .map_err(|e| e.to_thrown()),
                );
            }
            "getnextstep" => optional(self.get_next_step()),
            "getlaststep" => Value::from(self.get_last_step()),
            "isfirststep" => Value::Bool(self.is_first_step()),
            "islaststep" => Value::Bool(self.is_last_step()),
            "canmoveback" => Value::Bool(self.can_move_back()),
            "canmovenext" => Value::Bool(self.can_move_next()),
            _ => return None,
        }))
    }
}
