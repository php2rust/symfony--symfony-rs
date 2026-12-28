//! Port of Symfony\Component\Workflow\EventListener\ExpressionLanguage.php:
//! the security `ExpressionLanguage` with `is_granted()` (an optional
//! subject) and `is_valid()`.
//!
//! `is_valid()` calls the `validator` variable: a [`GuardValidatorObject`]
//! over a [`GuardValidator`], which is what the listener needs of
//! symfony/validator's `ValidatorInterface` (`count($validator->validate(
//! $object, null, $groups))`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/workflow EventListener/ExpressionLanguage.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, PhpString, Thrown, Value};
use symfony_expression_language::expression_function::{
    ExpressionFunction, ExpressionFunctionProvider,
};
use symfony_expression_language::expression_language::ExpressionLanguage as BaseExpressionLanguage;
use symfony_expression_language::syntax_error::Error as ExpressionError;
use symfony_security_core::authorization::authorization_checker::authorization_checker_of;
use symfony_security_core::authorization::expression_language::expression_language;

use crate::exception::Class;

/// `Symfony\Component\Validator\Validator\ValidatorInterface`.
const VALIDATOR_INTERFACE: &str = "Symfony\\Component\\Validator\\Validator\\ValidatorInterface";

/// What `is_valid()` needs of a validator.
pub trait GuardValidator: Send + Sync {
    /// `count($validator->validate($object, null, $groups))`.
    ///
    /// # Errors
    ///
    /// What the validator throws.
    fn violation_count(&self, object: &Value, groups: &Value) -> Result<usize, Thrown>;
}

/// A [`GuardValidator`] as the PHP value of the `validator` variable (an
/// object implementing `ValidatorInterface`).
pub struct GuardValidatorObject(pub Arc<dyn GuardValidator>);

impl std::fmt::Debug for GuardValidatorObject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GuardValidatorObject")
            .finish_non_exhaustive()
    }
}

impl GuardValidatorObject {
    /// The validator as a PHP value.
    pub fn value(validator: Arc<dyn GuardValidator>) -> Value {
        Value::new_object(Self(validator))
    }
}

impl PhpObject for GuardValidatorObject {
    fn class(&self) -> &'static str {
        VALIDATOR_INTERFACE
    }

    fn instance_of(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(VALIDATOR_INTERFACE)
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// The functions `ExpressionLanguage::registerFunctions()` adds after its
/// parent's.
struct Functions;

/// `$variables[$name]`, or null.
fn variable(variables: &PhpArray, name: &str) -> Value {
    variables.get(&name.into()).cloned().unwrap_or_default()
}

/// The argument at `index`, or its PHP default.
fn argument(arguments: &[Value], index: usize) -> Value {
    arguments.get(index).cloned().unwrap_or_default()
}

/// The compiled argument at `index`, or `'null'`.
fn compiled(arguments: &[PhpString], index: usize) -> String {
    arguments
        .get(index)
        .map_or_else(|| "null".to_owned(), |a| a.to_string_lossy().into_owned())
}

impl ExpressionFunctionProvider for Functions {
    fn functions(&self) -> Result<Vec<ExpressionFunction>, ExpressionError> {
        Ok(vec![
            ExpressionFunction::new(
                "is_granted",
                |arguments| {
                    Ok(PhpString::from(format!(
                        "$auth_checker->isGranted({}, {})",
                        compiled(arguments, 0),
                        compiled(arguments, 1)
                    )))
                },
                |variables, arguments| {
                    let checker = variable(variables, "auth_checker");
                    let Some(checker) = authorization_checker_of(&checker) else {
                        return Err(Thrown::new(
                            "Error",
                            format!(
                                "Call to a member function isGranted() on {}",
                                checker.debug_type()
                            ),
                            0,
                        )
                        .into());
                    };
                    checker
                        .is_granted(&argument(arguments, 0), &argument(arguments, 1), None)
                        .map(Value::Bool)
                        .map_err(|e| ExpressionError::from(e.to_thrown()))
                },
            ),
            ExpressionFunction::new(
                "is_valid",
                |arguments| {
                    Ok(PhpString::from(format!(
                        "(0 === count($validator->validate({}, null, {})))",
                        compiled(arguments, 0),
                        compiled(arguments, 1)
                    )))
                },
                |variables, arguments| {
                    let validator = variable(variables, "validator");
                    let Some(validator) = validator
                        .as_object()
                        .and_then(|o| o.downcast_ref::<GuardValidatorObject>())
                    else {
                        return Err(Thrown::new(
                            Class::Runtime.name(),
                            "\"is_valid\" cannot be used as the Validator component is not installed. Try running \"composer require symfony/validator\".",
                            0,
                        )
                        .into());
                    };
                    let count = validator
                        .0
                        .violation_count(&argument(arguments, 0), &argument(arguments, 1))?;
                    Ok(Value::Bool(count == 0))
                },
            ),
        ])
    }
}

/// `new ExpressionLanguage()`: the security expression language with the
/// workflow functions.
///
/// # Errors
///
/// What registering the functions throws.
pub fn new() -> Result<BaseExpressionLanguage, ExpressionError> {
    expression_language(None, &[&Functions])
}
