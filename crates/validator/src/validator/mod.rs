//! Port of Symfony\Component\Validator\Validator: the validator
//! interfaces.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Validator/ValidatorInterface.php Validator/ContextualValidatorInterface.php Validator/LazyProperty.php

pub mod recursive_contextual_validator;
pub mod recursive_validator;
pub mod traceable_validator;
pub mod validator_object;

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::args::Parameter;
use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::constraint::ConstraintRef;
use crate::constraint_violation_list::ConstraintViolationList;
use crate::constraints::object_constraint::ObjectConstraint;
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::groups::Groups;
use crate::mapping::factory::MetadataFactoryInterface;

/// The `$constraints` argument (`Constraint|array`); PHP's `null` is
/// `Option::None`.
#[derive(Debug, Clone)]
pub enum Constraints {
    One(ConstraintRef),
    List(Vec<ConstraintRef>),
}

impl Constraints {
    /// `(array) $constraints`, as `validate()` normalizes them.
    pub fn to_list(&self) -> Vec<ConstraintRef> {
        match self {
            Self::One(one) => vec![one.clone()],
            Self::List(list) => list.clone(),
        }
    }
}

impl Constraints {
    /// The `$constraints` argument from a PHP value: a constraint (a
    /// [`ConstraintObject`]) or an array of them; `None` for `null`.
    ///
    /// # Errors
    ///
    /// An `UnexpectedTypeException` for any other value, or an array entry
    /// that is not a constraint.
    pub fn from_value(constraints: &Value) -> Result<Option<Self>, Error> {
        let one = |value: &Value, expected: &str| {
            ConstraintObject::constraint_of(value)
                .unwrap_or_else(|| Err(Error::unexpected_type(value, expected)))
        };
        match constraints {
            Value::Null => Ok(None),
            Value::Array(array) => array
                .values()
                .map(|value| one(value, crate::constraint::CLASS))
                .collect::<Result<Vec<_>, _>>()
                .map(|list| Some(Self::List(list))),
            other => one(other, "Symfony\\Component\\Validator\\Constraint|array")
                .map(|one| Some(Self::One(one))),
        }
    }
}

/// A constraint as a PHP value, for an expression's `values` (such as the
/// constraints `is_valid()` is given): it is the constraint's object.
#[derive(Debug, Clone)]
pub struct ConstraintObject(pub ConstraintRef);

impl ConstraintObject {
    /// The constraint as a [`Value`].
    pub fn value(constraint: ConstraintRef) -> Value {
        Value::new_object(Self(constraint))
    }

    /// A PHP array (a list) of constraints.
    pub fn list(constraints: &[ConstraintRef]) -> Value {
        Value::Array(PhpArray::list(constraints.iter().cloned().map(Self::value)))
    }

    /// The constraint that a value holds: one of a [`ConstraintObject`], or
    /// an object of an application's class that extends `Constraint`, whose
    /// methods can throw. `None` for any other value.
    pub fn constraint_of(value: &Value) -> Option<Result<ConstraintRef, Error>> {
        if let Some(constraint) = value.as_object()?.downcast_ref::<Self>() {
            return Some(Ok(constraint.0.clone()));
        }
        ObjectConstraint::of(value)
    }
}

impl PhpObject for ConstraintObject {
    fn class(&self) -> &str {
        self.0.class()
    }

    fn properties(&self) -> PhpArray {
        self.0.properties()
    }

    fn instance_of(&self, class: &str) -> bool {
        self.0.instance_of(class)
    }

    fn methods(&self) -> Vec<String> {
        self.0.methods()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        self.0.call_method(name, arguments)
    }

    fn method_parameters(&self, name: &str) -> Option<Vec<Parameter>> {
        self.0.method_parameters(name)
    }

    fn property(&self, name: &[u8]) -> Option<Value> {
        self.0.property(name)
    }
}

/// `==`: the same shape with equal constraints.
impl PartialEq for Constraints {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::One(a), Self::One(b)) => a.constraint_eq(&**b),
            (Self::List(a), Self::List(b)) => crate::constraint::constraints_eq(a, b),
            _ => false,
        }
    }
}

impl From<ConstraintRef> for Constraints {
    fn from(constraint: ConstraintRef) -> Self {
        Self::One(constraint)
    }
}

impl From<Vec<ConstraintRef>> for Constraints {
    fn from(constraints: Vec<ConstraintRef>) -> Self {
        Self::List(constraints)
    }
}

/// `ValidatorInterface`.
pub trait ValidatorInterface: MetadataFactoryInterface {
    /// `validate($value, $constraints, $groups)`. `#[track_caller]`: a
    /// validator that calls another one passes its caller on (see
    /// [`traceable_validator`]).
    #[track_caller]
    fn validate(
        &self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error>;

    /// `validateProperty($object, $propertyName, $groups)`.
    fn validate_property(
        &self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error>;

    /// `validatePropertyValue($objectOrClass, $propertyName, $value,
    /// $groups)`: `object_or_class` is an object or a class name.
    fn validate_property_value(
        &self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<ConstraintViolationList, Error>;

    /// `startContext($root)`: a validator with a new context.
    fn start_context(&self, root: Value) -> Box<dyn ContextualValidatorInterface>;

    /// `inContext($context)`: a validator that adds to `context`.
    fn in_context<'a>(
        &self,
        context: &'a mut ExecutionContext,
    ) -> Box<dyn ContextualValidatorInterface + 'a>;
}

/// `ContextualValidatorInterface`. PHP's methods return the validator for
/// chaining; here they return nothing (or an error).
pub trait ContextualValidatorInterface: Send {
    /// `atPath($path)`.
    fn at_path(&mut self, path: &str) -> Result<(), Error>;

    /// `validate($value, $constraints, $groups)`.
    fn validate(
        &mut self,
        value: &Value,
        constraints: Option<Constraints>,
        groups: Option<Groups>,
    ) -> Result<(), Error>;

    /// `validateProperty($object, $propertyName, $groups)`.
    fn validate_property(
        &mut self,
        object: &Object,
        property_name: &str,
        groups: Option<Groups>,
    ) -> Result<(), Error>;

    /// `validatePropertyValue($objectOrClass, $propertyName, $value,
    /// $groups)`.
    fn validate_property_value(
        &mut self,
        object_or_class: &Value,
        property_name: &str,
        value: &Value,
        groups: Option<Groups>,
    ) -> Result<(), Error>;

    /// `getViolations()`.
    fn get_violations(&self) -> ConstraintViolationList;
}

/// The getter of a [`LazyProperty`].
pub type LazyGetter = dyn Fn() -> Result<Value, Error> + Send + Sync;

/// `LazyProperty`: a getter's value, read when a constraint needs it.
#[derive(Clone)]
pub struct LazyProperty(Arc<LazyGetter>);

impl LazyProperty {
    pub fn new(getter: impl Fn() -> Result<Value, Error> + Send + Sync + 'static) -> Self {
        Self(Arc::new(getter))
    }

    /// `getPropertyValue()`.
    pub fn get_property_value(&self) -> Result<Value, Error> {
        (self.0)()
    }
}

impl fmt::Debug for LazyProperty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LazyProperty")
    }
}
