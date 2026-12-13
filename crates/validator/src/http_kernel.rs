//! The validator as `RequestPayloadValueResolver`'s `ValidatorInterface`:
//! symfony/http-kernel's resolver cannot depend on this crate (this crate
//! depends on it for its data collector), so it is given a
//! [`PayloadValidator`] and this module implements it.
//!
//! Upstream: none

use std::any::Any;
use std::sync::Arc;

use php_value::Value;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::request_payload_value_resolver::{
    PayloadValidator, PayloadViolation, PayloadViolationList,
};

use crate::constraint::ConstraintRef;
use crate::constraint_violation::ConstraintViolation;
use crate::constraint_violation_list::ConstraintViolationList;
use crate::constraints::Common;
use crate::constraints::all::All;
use crate::constraints::composite::Nested;
use crate::exception::Error;
use crate::groups::Groups;
use crate::validator::{ConstraintObject, Constraints, ValidatorInterface};

/// A `ConstraintViolationList` the resolver fills.
#[derive(Debug, Clone, Default)]
pub struct ViolationList(pub ConstraintViolationList);

impl PayloadViolationList for ViolationList {
    fn count(&self) -> usize {
        self.0.count()
    }

    fn add(&mut self, violation: PayloadViolation) {
        self.0.push(ConstraintViolation::new(
            violation.message,
            Some(violation.template),
            violation.parameters,
            Value::Null,
            Some(violation.property_path),
            Value::Null,
        ));
    }

    fn add_all(&mut self, other: &dyn PayloadViolationList) {
        if let Some(other) = other.as_any().downcast_ref::<Self>() {
            self.0.add_all(&other.0);
        }
    }

    fn messages(&self) -> Vec<php_value::PhpString> {
        self.0
            .iter()
            .map(|violation| violation.get_message().to_php_string())
            .collect()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn throwable(error: Error) -> Throwable {
    Arc::new(error)
}

fn groups(groups: &Value) -> Result<Option<Groups>, Throwable> {
    Groups::from_value(groups).map_err(throwable)
}

fn constraints(constraints: &Value) -> Result<Option<Constraints>, Throwable> {
    Constraints::from_value(constraints).map_err(throwable)
}

/// `new ValidationFailedException($value, $violations)`.
pub fn validation_failed(value: &Value, violations: &dyn PayloadViolationList) -> Throwable {
    let list = violations
        .as_any()
        .downcast_ref::<ViolationList>()
        .map_or_else(ConstraintViolationList::default, |list| list.0.clone());
    throwable(Error::validation_failed(value.clone(), list))
}

/// `new Assert\All($constraints)`.
///
/// # Errors
///
/// What the constraint's constructor throws.
pub fn all(constraints: &Value) -> Result<Value, Throwable> {
    let nested_of = |value: &Value| match value {
        Value::Object(object) => object.downcast_ref::<ConstraintObject>().map_or_else(
            || Nested::Value(value.clone()),
            |c| Nested::Constraint(c.0.clone()),
        ),
        other => Nested::Value(other.clone()),
    };
    let nested = match constraints {
        Value::Array(array) => array.values().map(nested_of).collect(),
        other => vec![nested_of(other)],
    };
    let all = All::new(nested, Common::default()).map_err(throwable)?;
    let all: ConstraintRef = Arc::new(all);
    Ok(ConstraintObject::value(all))
}

/// A `ValidatorInterface` as the resolver's validator.
#[derive(Clone)]
pub struct PayloadValidatorAdapter(pub Arc<dyn ValidatorInterface>);

impl std::fmt::Debug for PayloadValidatorAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PayloadValidatorAdapter")
    }
}

impl PayloadValidator for PayloadValidatorAdapter {
    fn violation_list(&self) -> Box<dyn PayloadViolationList> {
        Box::new(ViolationList::default())
    }

    fn validate(
        &self,
        value: &Value,
        constraints_value: &Value,
        groups_value: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable> {
        let list = self
            .0
            .validate(
                value,
                constraints(constraints_value)?,
                groups(groups_value)?,
            )
            .map_err(throwable)?;
        Ok(Box::new(ViolationList(list)))
    }

    fn validate_at_path(
        &self,
        path: &str,
        value: &Value,
        constraints_value: &Value,
        groups_value: &Value,
    ) -> Result<Box<dyn PayloadViolationList>, Throwable> {
        let mut validator = self.0.start_context(Value::Null);
        validator.at_path(path).map_err(throwable)?;
        validator
            .validate(
                value,
                constraints(constraints_value)?,
                groups(groups_value)?,
            )
            .map_err(throwable)?;
        Ok(Box::new(ViolationList(validator.get_violations())))
    }

    fn all(&self, constraints: &Value) -> Result<Value, Throwable> {
        all(constraints)
    }

    fn validation_failed(&self, value: &Value, violations: &dyn PayloadViolationList) -> Throwable {
        validation_failed(value, violations)
    }
}
