//! Port of Symfony\Component\Form\Extension\Core\DataMapper\CheckboxListMapper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataMapper/CheckboxListMapper.php

use std::any::Any;

use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::data_mapper_interface::DataMapperInterface;
use crate::exception::Error;
use crate::form_interface::FormRef;

/// `CheckboxListMapper`: the choices of an expanded multiple choice field
/// to its checkboxes, and back. The data is an array of the values of the
/// checked boxes.
#[derive(Debug, Default, Clone, Copy)]
pub struct CheckboxListMapper;

impl DataMapperInterface for CheckboxListMapper {
    fn map_data_to_forms(&self, choices: &Value, checkboxes: &[FormRef]) -> Result<(), Error> {
        let choices = match choices {
            Value::Null => PhpArray::new(),
            Value::Array(choices) => choices.clone(),
            _ => return Err(Error::unexpected_type(choices, "array")),
        };

        for checkbox in checkboxes {
            let value = checkbox.get_config().get_option("value", Value::Null);
            let checked = choices.values().any(|choice| choice.identical(&value));
            checkbox.set_data(Value::Bool(checked))?;
        }
        Ok(())
    }

    fn map_forms_to_data(&self, checkboxes: &[FormRef], choices: &mut Value) -> Result<(), Error> {
        if !matches!(choices, Value::Array(_)) {
            return Err(Error::unexpected_type(choices, "array"));
        }

        let mut values = Vec::new();

        for checkbox in checkboxes {
            if checkbox.get_data()?.is_truthy() {
                // construct an array of choice values
                values.push(checkbox.get_config().get_option("value", Value::Null));
            }
        }

        *choices = Value::Array(PhpArray::list(values));
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
