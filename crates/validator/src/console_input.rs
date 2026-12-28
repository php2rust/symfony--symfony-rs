//! The validator as console's `MapInputValueResolver` validator: the
//! console crate cannot depend on this crate (this crate depends on it for
//! its debug command), so it is given an [`InputValidator`] and this
//! module implements it.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_console::argument_resolver::value_resolver::map_input_value_resolver::{
    InputValidator, InputViolations,
};
use symfony_console::exception::{ConsoleError, Result};

use crate::groups::Groups;
use crate::validator::ValidatorInterface;

/// A `ValidatorInterface` as the resolver's validator.
#[derive(Clone)]
pub struct InputValidatorAdapter(pub Arc<dyn ValidatorInterface>);

impl std::fmt::Debug for InputValidatorAdapter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InputValidatorAdapter")
    }
}

fn console_error(error: &crate::exception::Error) -> ConsoleError {
    ConsoleError::Thrown(error.to_thrown())
}

impl InputValidator for InputValidatorAdapter {
    fn validate(&self, value: &Value, groups: Option<&[String]>) -> Result<InputViolations> {
        let groups = match groups {
            Some(groups) => Groups::from_value(&Value::Array(PhpArray::list(
                groups.iter().map(|g| Value::from(g.as_str())),
            )))
            .map_err(|e| console_error(&e))?,
            None => None,
        };
        let list = self
            .0
            .validate(value, None, groups)
            .map_err(|e| console_error(&e))?;
        Ok(InputViolations {
            list: Value::Array(PhpArray::list(
                list.iter().map(|v| v.get_message().to_value()),
            )),
            violations: list
                .iter()
                .map(|violation| {
                    (
                        violation.get_property_path().to_owned(),
                        violation
                            .get_message()
                            .to_php_string()
                            .to_string_lossy()
                            .into_owned(),
                    )
                })
                .collect(),
        })
    }
}
