//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\ChoicesToValuesTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/ChoicesToValuesTransformer.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::choice_list::ChoiceListRef;
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;

/// `ChoicesToValuesTransformer`: an array of choices to their values in a
/// choice list, and back.
pub struct ChoicesToValuesTransformer {
    choice_list: ChoiceListRef,
}

impl std::fmt::Debug for ChoicesToValuesTransformer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChoicesToValuesTransformer")
            .finish_non_exhaustive()
    }
}

impl ChoicesToValuesTransformer {
    /// `new ChoicesToValuesTransformer($choiceList)`.
    pub const fn new(choice_list: ChoiceListRef) -> Self {
        Self { choice_list }
    }
}

impl DataTransformerInterface for ChoicesToValuesTransformer {
    fn transform(&self, array: &Value) -> Result<Value, Error> {
        match array {
            Value::Null => Ok(Value::Array(PhpArray::new())),
            Value::Array(array) => Ok(Value::Array(
                self.choice_list.get_values_for_choices(array)?,
            )),
            _ => Err(Error::transformation_failed("Expected an array.")),
        }
    }

    fn reverse_transform(&self, array: &Value) -> Result<Value, Error> {
        let array = match array {
            Value::Null => return Ok(Value::Array(PhpArray::new())),
            Value::Array(array) => array,
            _ => return Err(Error::transformation_failed("Expected an array.")),
        };

        let choices = self.choice_list.get_choices_for_values(array)?;

        if choices.len() != array.len() {
            return Err(Error::transformation_failed(
                "Could not find all matching choices for the given values.",
            ));
        }

        Ok(Value::Array(choices))
    }
}
