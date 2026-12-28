//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\BooleanToStringTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/BooleanToStringTransformer.php

use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::{Class, Error};

/// `BooleanToStringTransformer`: `true` is the given string, `false`
/// `null`; any of the false values is `false` again.
#[derive(Debug, Clone)]
pub struct BooleanToStringTransformer {
    true_value: PhpString,
    false_values: Vec<Value>,
}

impl BooleanToStringTransformer {
    /// `new BooleanToStringTransformer($trueValue)`: the false values are
    /// `[null]`.
    ///
    /// # Errors
    ///
    /// As [`Self::with_false_values`].
    pub fn new(true_value: impl Into<PhpString>) -> Result<Self, Error> {
        Self::with_false_values(true_value, vec![Value::Null])
    }

    /// `new BooleanToStringTransformer($trueValue, $falseValues)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when the true value is one of the
    /// false values.
    pub fn with_false_values(
        true_value: impl Into<PhpString>,
        false_values: Vec<Value>,
    ) -> Result<Self, Error> {
        let true_value = true_value.into();
        let as_value = Value::String(true_value.clone());
        if false_values.iter().any(|v| v.identical(&as_value)) {
            return Err(Error::new(
                Class::InvalidArgument,
                "The specified \"true\" value is contained in the false-values.",
            ));
        }
        Ok(Self {
            true_value,
            false_values,
        })
    }
}

impl DataTransformerInterface for BooleanToStringTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        match value {
            Value::Null | Value::Bool(false) => Ok(Value::Null),
            Value::Bool(true) => Ok(Value::String(self.true_value.clone())),
            _ => Err(Error::transformation_failed("Expected a Boolean.")),
        }
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        if self.false_values.iter().any(|v| v.identical(value)) {
            return Ok(Value::Bool(false));
        }

        if !matches!(value, Value::String(_)) {
            return Err(Error::transformation_failed("Expected a string."));
        }

        Ok(Value::Bool(true))
    }
}
