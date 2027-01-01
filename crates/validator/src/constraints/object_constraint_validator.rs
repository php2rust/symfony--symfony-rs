//! The validator of an application's constraint when it is a PHP value
//! (`class CartItemAvailabilityValidator extends ConstraintValidator`): its
//! `validate($value, $constraint)` gets the context as a PHP object.
//!
//! Upstream: symfony/validator ConstraintValidator.php ConstraintValidatorInterface.php

use php2rs_compatibility_tools::value::{Object, Thrown, Value};

use crate::constraint::Constraint;
use crate::constraint_validator::ConstraintValidatorInterface;
use crate::context::context_object::with_context_object;
use crate::context::execution_context::ExecutionContext;
use crate::exception::{Class, Error};
use crate::validator::ConstraintObject;

/// `ConstraintValidatorInterface::class`.
pub const INTERFACE: &str = "Symfony\\Component\\Validator\\ConstraintValidatorInterface";

const UNEXPECTED_VALUE: &str = "Symfony\\Component\\Validator\\Exception\\UnexpectedValueException";

/// An object whose class implements `ConstraintValidatorInterface`.
#[derive(Debug, Clone)]
pub struct ObjectConstraintValidator(Object);

impl ObjectConstraintValidator {
    /// The validator that `value` is; `None` when its class does not
    /// implement the interface.
    pub fn of(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        object.instance_of(INTERFACE).then(|| Self(object.clone()))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<(), Error> {
        let result = self.0.call_method(method, arguments).unwrap_or_else(|| {
            let class = self.0.class();
            Err(Thrown::new(
                "Error",
                format!("Call to undefined method {class}::{method}()"),
                0,
            ))
        });
        result.map(drop).map_err(error)
    }
}

/// What the validator threw: the validator of the object makes a violation
/// of an `UnexpectedValueException`.
fn error(thrown: Thrown) -> Error {
    if !thrown.class.eq_ignore_ascii_case(UNEXPECTED_VALUE) {
        return Error::php(thrown);
    }
    let expected = thrown.object.as_ref().and_then(|object| {
        let expected = object.call_method("getExpectedType", &[])?;
        expected.ok()?.to_php_string()
    });
    let message = thrown.message.to_string_lossy().into_owned();
    let expected = expected.map_or_else(
        || {
            // `Expected argument of type "%s", "%s" given`
            let quoted = message.split('"').nth(1);
            quoted.unwrap_or_default().to_owned()
        },
        |expected| expected.to_string_lossy().into_owned(),
    );
    Error::new(Class::UnexpectedValue(expected), message)
}

impl ConstraintValidatorInterface for ObjectConstraintValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = ConstraintObject::value(constraint.clone_constraint());
        let has_context_method = self
            .0
            .methods()
            .iter()
            .any(|method| method.eq_ignore_ascii_case("validateInContext"));
        with_context_object(context, |context| {
            if has_context_method {
                return self.call("validateInContext", &[value.clone(), constraint, context]);
            }
            self.call("initialize", &[context])?;
            self.call("validate", &[value.clone(), constraint])
        })
    }
}
