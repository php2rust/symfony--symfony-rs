//! Port of Symfony\Component\Form\Extension\Core\DataMapper\RadioListMapper.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataMapper/RadioListMapper.php

use std::any::Any;

use php2rs_compatibility_tools::value::Value;

use crate::data_mapper_interface::DataMapperInterface;
use crate::exception::Error;
use crate::form_interface::FormRef;

/// `RadioListMapper`: the choice of an expanded single choice field to
/// its radio buttons, and back. The data is the value of the checked
/// button.
#[derive(Debug, Default, Clone, Copy)]
pub struct RadioListMapper;

impl DataMapperInterface for RadioListMapper {
    fn map_data_to_forms(&self, choice: &Value, radios: &[FormRef]) -> Result<(), Error> {
        if !matches!(choice, Value::String(_)) {
            return Err(Error::unexpected_type(choice, "string"));
        }

        for radio in radios {
            let value = radio.get_config().get_option("value", Value::Null);
            radio.set_data(Value::Bool(choice.identical(&value)))?;
        }
        Ok(())
    }

    fn map_forms_to_data(&self, radios: &[FormRef], choice: &mut Value) -> Result<(), Error> {
        if !matches!(choice, Value::Null | Value::String(_)) {
            return Err(Error::unexpected_type(choice, "null or string"));
        }

        *choice = Value::Null;

        for radio in radios {
            if radio.get_data()?.is_truthy() {
                if radio.get_name() == "placeholder" {
                    return Ok(());
                }

                *choice = radio.get_config().get_option("value", Value::Null);

                return Ok(());
            }
        }
        Ok(())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
