//! Port of Symfony\Component\Validator\Validator\TraceableValidator.php:
//! a validator that forwards each call and records the `validate()` calls
//! for the profiler.
//!
//! PHP finds the caller with `debug_backtrace()`: the first frame outside
//! the validators. Here `ValidatorInterface::validate()` is
//! `#[track_caller]`, so a validator that calls another one passes its own
//! caller on, and the caller is the first code outside the validators, as
//! in PHP. Its file is the Rust source path (`file!()`), its line the line
//! of the call.
//!
//! Upstream: symfony/validator Validator/TraceableValidator.php

use std::panic::Location;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, Value};

use super::{ConstraintObject, Constraints, ContextualValidatorInterface, ValidatorInterface};
use crate::constraint_violation::ViolationObject;
use crate::constraint_violation_list::{ConstraintViolationList, ViolationRef};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::groups::{Group, Groups};
use crate::mapping::MetadataRef;
use crate::mapping::factory::MetadataFactoryInterface;

/// `$disabled`: when it returns true, calls are not recorded.
pub type Disabled = Box<dyn Fn() -> bool + Send + Sync>;

/// `'caller' => compact('name', 'file', 'line')`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// The file name, after the last `/` (`\` counts as `/`).
    pub name: String,
    pub file: String,
    pub line: u32,
}

impl Caller {
    fn of(location: &Location<'_>) -> Self {
        let file = location.file().to_owned();
        let normalized = file.replace('\\', "/");
        let name = normalized
            .rfind('/')
            .map_or(normalized.as_str(), |i| &normalized[i + 1..])
            .to_owned();
        Self {
            name,
            file,
            line: location.line(),
        }
    }
}

/// One recorded `validate()` call: `caller`, `context` (`value`,
/// `constraints`, `groups`) and `violations`.
#[derive(Debug, Clone)]
pub struct CollectedCall {
    pub caller: Caller,
    pub value: Value,
    pub constraints: Option<Constraints>,
    pub groups: Option<Groups>,
    /// `iterator_to_array($violations)`.
    pub violations: Vec<ViolationRef>,
}

/// One group as PHP passed it: a string or a `GroupSequence`.
fn group_value(group: &Group) -> Value {
    match group {
        Group::Name(name) => Value::from(name.as_str()),
        Group::Sequence(sequence) => Value::new_object(sequence.clone()),
    }
}

/// `$constraints` as PHP passed it: a constraint, an array of them or
/// `null`.
pub fn constraints_value(constraints: Option<&Constraints>) -> Value {
    match constraints {
        None => Value::Null,
        Some(Constraints::One(constraint)) => ConstraintObject::value(Arc::clone(constraint)),
        Some(Constraints::List(list)) => ConstraintObject::list(list),
    }
}

/// `$groups` as PHP passed it: a string, a `GroupSequence`, an array of
/// them or `null`.
pub fn groups_value(groups: Option<&Groups>) -> Value {
    match groups {
        None => Value::Null,
        Some(Groups::One(group)) => group_value(group),
        Some(Groups::List(list)) => Value::Array(PhpArray::list(list.iter().map(group_value))),
    }
}

impl CollectedCall {
    /// The call as the PHP array `getCollectedData()` holds.
    pub fn to_value(&self) -> Value {
        let mut caller = PhpArray::new();
        caller.insert("name", Value::from(self.caller.name.as_str()));
        caller.insert("file", Value::from(self.caller.file.as_str()));
        caller.insert("line", Value::Int(i64::from(self.caller.line)));

        let mut context = PhpArray::new();
        context.insert("value", self.value.clone());
        context.insert("constraints", constraints_value(self.constraints.as_ref()));
        context.insert("groups", groups_value(self.groups.as_ref()));

        let violations = PhpArray::list(
            self.violations
                .iter()
                .map(|violation| ViolationObject::value(Arc::clone(violation))),
        );

        let mut call = PhpArray::new();
        call.insert("caller", Value::Array(caller));
        call.insert("context", Value::Array(context));
        call.insert("violations", Value::Array(violations));
        Value::Array(call)
    }
}

/// `TraceableValidator`.
pub struct TraceableValidator {
    validator: Arc<dyn ValidatorInterface>,
    disabled: Option<Disabled>,
    collected_data: Mutex<Vec<CollectedCall>>,
}

impl std::fmt::Debug for TraceableValidator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TraceableValidator")
            .field("collected_data", &self.get_collected_data().len())
            .finish_non_exhaustive()
    }
}

impl TraceableValidator {
    /// `new TraceableValidator($validator, $disabled)`.
    pub fn new(validator: Arc<dyn ValidatorInterface>, disabled: Option<Disabled>) -> Self {
        Self {
            validator,
            disabled,
            collected_data: Mutex::new(Vec::new()),
        }
    }

    fn collected(&self) -> std::sync::MutexGuard<'_, Vec<CollectedCall>> {
        self.collected_data
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `getCollectedData()`.
    pub fn get_collected_data(&self) -> Vec<CollectedCall> {
        self.collected().clone()
    }

    /// `getCollectedData()` as the PHP array.
    pub fn collected_data_value(&self) -> Value {
        Value::Array(PhpArray::list(
            self.collected().iter().map(CollectedCall::to_value),
        ))
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.collected().clear();
    }
}

impl MetadataFactoryInterface for TraceableValidator {
    fn get_metadata_for(&self, value: &Value) -> Result<MetadataRef, Error> {
        self.validator.get_metadata_for(value)
    }

    fn has_metadata_for(&self, value: &Value) -> bool {
        self.validator.has_metadata_for(value)
    }
}

impl ValidatorInterface for TraceableValidator {
    #[track_caller]
    fn validate(
        &self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        let caller = Caller::of(Location::caller());
        let violations = self
            .validator
            .validate(value, constraints.clone(), groups.clone())?;

        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            return Ok(violations);
        }

        self.collected().push(CollectedCall {
            caller,
            value: value.clone(),
            constraints,
            groups,
            violations: violations.iter().cloned().collect(),
        });

        Ok(violations)
    }

    fn validate_property(
        &self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.validator
            .validate_property(object, property_name, groups)
    }

    fn validate_property_value(
        &self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error> {
        self.validator
            .validate_property_value(object_or_class, property_name, value, groups)
    }

    fn start_context(&self, root: Value) -> Box<dyn ContextualValidatorInterface> {
        self.validator.start_context(root)
    }

    fn in_context<'a>(
        &self,
        context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a> {
        self.validator.in_context(context)
    }
}
