//! The validators as PHP objects whose methods are called by name:
//! [`call_validator_method`] for the objects of a container, the validator
//! that `$context->getValidator()` gives ([`SharedValidatorObject`]), and
//! what its `inContext()` and `startContext()` give
//! ([`ContextualValidatorObject`]).
//!
//! Upstream: symfony/validator Validator/ValidatorInterface.php Validator/ContextualValidatorInterface.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Object, PhpArray, PhpObject, Thrown, Value};

use crate::constraint_violation_list::ListObject;
use crate::context::context_object::{ContextObject, SharedContext, lock, text};
use crate::exception::Error;
use crate::groups::Groups;
use crate::validator::{Constraints, ContextualValidatorInterface, ValidatorInterface};

/// The PHP class of a validator.
const VALIDATOR: &str = "Symfony\\Component\\Validator\\Validator\\RecursiveValidator";
/// The PHP class of a contextual validator.
const CONTEXTUAL_VALIDATOR: &str =
    "Symfony\\Component\\Validator\\Validator\\RecursiveContextualValidator";

/// The methods of a validator that can be called, as PHP spells them.
pub(crate) const VALIDATOR_METHODS: [&str; 5] = [
    "startContext",
    "inContext",
    "validate",
    "validateProperty",
    "validatePropertyValue",
];

const CONTEXTUAL_METHODS: [&str; 5] = [
    "atPath",
    "validate",
    "validateProperty",
    "validatePropertyValue",
    "getViolations",
];

fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or_default()
}

/// PHP's `TypeError` for argument `index` of `$class::$method()`.
fn type_error(class: &str, method: &str, index: usize, expected: &str, given: &Value) -> Error {
    Error::php(Thrown::new(
        "TypeError",
        format!(
            "{class}::{method}(): Argument #{} must be of type {expected}, {} given",
            index + 1,
            given.value_name()
        ),
        0,
    ))
}

fn object(class: &str, method: &str, arguments: &[Value]) -> Result<Object, Error> {
    let given = argument(arguments, 0);
    let object = given.as_object().cloned();
    object.ok_or_else(|| type_error(class, method, 0, "object", &given))
}

fn groups(arguments: &[Value], index: usize) -> Result<Option<Groups>, Error> {
    Groups::from_value(&argument(arguments, index))
}

/// `$validator->$name(...$arguments)` for a method of `ValidatorInterface`;
/// `None` for any other method.
pub fn call_validator_method(
    validator: &Arc<dyn ValidatorInterface>,
    name: &str,
    arguments: &[Value],
) -> Option<Result<Value, Thrown>> {
    let method = VALIDATOR_METHODS
        .iter()
        .find(|method| method.eq_ignore_ascii_case(name))?;
    Some(call(validator, method, arguments).map_err(|error| error.to_thrown()))
}

fn call(
    validator: &Arc<dyn ValidatorInterface>,
    method: &str,
    arguments: &[Value],
) -> Result<Value, Error> {
    let first = argument(arguments, 0);
    let violations = match method {
        "startContext" => {
            let started = validator.start_context(first);
            return Ok(ContextualValidatorObject::value(State::Started(started)));
        }
        "inContext" => {
            let context = ContextObject::of(&first).ok_or_else(|| {
                let expected = "Symfony\\Component\\Validator\\Context\\ExecutionContextInterface";
                type_error(VALIDATOR, method, 0, expected, &first)
            })?;
            return Ok(ContextualValidatorObject::value(State::In {
                validator: Arc::clone(validator),
                context,
                path: None,
            }));
        }
        "validate" => {
            let constraints = Constraints::from_value(&argument(arguments, 1))?;
            validator.validate(&first, constraints, groups(arguments, 2)?)?
        }
        "validateProperty" => validator.validate_property(
            &object(VALIDATOR, method, arguments)?,
            &text(&argument(arguments, 1)),
            groups(arguments, 2)?,
        )?,
        _ => validator.validate_property_value(
            &first,
            &text(&argument(arguments, 1)),
            &argument(arguments, 2),
            groups(arguments, 3)?,
        )?,
    };
    Ok(ListObject::value(violations))
}

/// The validator of a context as a PHP object.
#[derive(Clone)]
pub struct SharedValidatorObject(Arc<dyn ValidatorInterface>);

impl SharedValidatorObject {
    /// `validator` as a PHP value.
    pub fn value(validator: Arc<dyn ValidatorInterface>) -> Value {
        Value::new_object(Self(validator))
    }
}

impl fmt::Debug for SharedValidatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedValidatorObject")
            .finish_non_exhaustive()
    }
}

impl PhpObject for SharedValidatorObject {
    fn class(&self) -> &str {
        VALIDATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("Symfony\\Component\\Validator\\Validator\\ValidatorInterface")
    }

    fn methods(&self) -> Vec<String> {
        VALIDATOR_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        call_validator_method(&self.0, name, arguments)
    }
}

/// How a contextual validator was made.
enum State {
    /// `startContext()`: it has its own context.
    Started(Box<dyn ContextualValidatorInterface>),
    /// `inContext()`: it adds to a context that others use too.
    In {
        validator: Arc<dyn ValidatorInterface>,
        context: SharedContext,
        /// The argument of the last `atPath()`.
        path: Option<String>,
    },
}

/// A contextual validator as a PHP object.
#[derive(Clone)]
struct ContextualValidatorObject(Arc<Mutex<State>>);

impl ContextualValidatorObject {
    fn value(state: State) -> Value {
        Value::new_object(Self(Arc::new(Mutex::new(state))))
    }

    fn call(&self, method: &str, arguments: &[Value]) -> Result<Option<Value>, Error> {
        let mut state = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match &mut *state {
            State::Started(validator) => match method {
                "getViolations" => Ok(Some(ListObject::value(validator.get_violations()))),
                "atPath" => {
                    validator.at_path(&text(&argument(arguments, 0)))?;
                    Ok(None)
                }
                _ => validate(&mut **validator, method, arguments).map(|()| None),
            },
            State::In {
                validator,
                context,
                path,
            } => match method {
                "getViolations" => {
                    let violations = lock(context)?.get_violations().clone();
                    Ok(Some(ListObject::value(violations)))
                }
                "atPath" => {
                    *path = Some(text(&argument(arguments, 0)));
                    Ok(None)
                }
                _ => {
                    // A validator that runs now can read the context too.
                    let mut copy = lock(context)?.clone();
                    let mut contextual = validator.in_context(&mut copy);
                    if let Some(path) = path {
                        contextual.at_path(path)?;
                    }
                    let result = validate(&mut *contextual, method, arguments);
                    drop(contextual);
                    *lock(context)? = copy;
                    result.map(|()| None)
                }
            },
        }
    }
}

/// One of the three methods that validate.
fn validate(
    validator: &mut dyn ContextualValidatorInterface,
    method: &str,
    arguments: &[Value],
) -> Result<(), Error> {
    match method {
        "validate" => validator.validate(
            &argument(arguments, 0),
            Constraints::from_value(&argument(arguments, 1))?,
            groups(arguments, 2)?,
        ),
        "validateProperty" => validator.validate_property(
            &object(CONTEXTUAL_VALIDATOR, method, arguments)?,
            &text(&argument(arguments, 1)),
            groups(arguments, 2)?,
        ),
        _ => validator.validate_property_value(
            &argument(arguments, 0),
            &text(&argument(arguments, 1)),
            &argument(arguments, 2),
            groups(arguments, 3)?,
        ),
    }
}

impl fmt::Debug for ContextualValidatorObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ContextualValidatorObject")
            .finish_non_exhaustive()
    }
}

impl PhpObject for ContextualValidatorObject {
    fn class(&self) -> &str {
        CONTEXTUAL_VALIDATOR
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class.trim_start_matches('\\').eq_ignore_ascii_case(
            "Symfony\\Component\\Validator\\Validator\\ContextualValidatorInterface",
        )
    }

    fn methods(&self) -> Vec<String> {
        CONTEXTUAL_METHODS.map(str::to_owned).to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let method = CONTEXTUAL_METHODS
            .iter()
            .find(|method| method.eq_ignore_ascii_case(name))?;
        let result = self.call(method, arguments);
        // `return $this`
        let result = result.map(|value| value.unwrap_or_else(|| Value::new_object(self.clone())));
        Some(result.map_err(|error| error.to_thrown()))
    }
}
