//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\ChoiceToValueTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/ChoiceToValueTransformer.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::choice_list::ChoiceListRef;
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php;

/// `ChoiceToValueTransformer`: a choice to its value in a choice list,
/// and back.
pub struct ChoiceToValueTransformer {
    choice_list: ChoiceListRef,
}

impl std::fmt::Debug for ChoiceToValueTransformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChoiceToValueTransformer")
            .finish_non_exhaustive()
    }
}

impl ChoiceToValueTransformer {
    /// `new ChoiceToValueTransformer($choiceList)`.
    pub const fn new(choice_list: ChoiceListRef) -> Self {
        Self { choice_list }
    }
}

/// `current($array)`: the first value, or `false`.
fn current(array: &PhpArray) -> Value {
    array.values().next().cloned().unwrap_or(Value::Bool(false))
}

impl DataTransformerInterface for ChoiceToValueTransformer {
    fn transform(&self, choice: &Value) -> Result<Value, Error> {
        let values = self
            .choice_list
            .get_values_for_choices(&PhpArray::list([choice.clone()]))?;
        Ok(Value::String(php::string_cast(&current(&values))?))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let value = match value {
            Value::Null => None,
            Value::String(value) => Some(value),
            _ => return Err(Error::transformation_failed("Expected a string or null.")),
        };

        let string = value.cloned().unwrap_or_default();
        let choices = self
            .choice_list
            .get_choices_for_values(&PhpArray::list([Value::String(string.clone())]))?;

        if choices.len() != 1 {
            if string.as_bytes().is_empty() {
                return Ok(Value::Null);
            }

            return Err(Error::transformation_failed(format!(
                "The choice \"{}\" does not exist or is not unique.",
                string.to_string_lossy()
            )));
        }

        Ok(current(&choices))
    }
}
