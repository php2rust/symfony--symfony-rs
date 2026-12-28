//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\StringToFloatTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/StringToFloatTransformer.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::numeric::{float_to_string, is_numeric, string_to_float};

use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::php::number_format;

/// `StringToFloatTransformer`: a numeric string and its float.
#[derive(Debug, Clone, Copy, Default)]
pub struct StringToFloatTransformer {
    scale: Option<i64>,
}

impl StringToFloatTransformer {
    /// `new StringToFloatTransformer($scale)`.
    pub const fn new(scale: Option<i64>) -> Self {
        Self { scale }
    }
}

impl DataTransformerInterface for StringToFloatTransformer {
    fn transform(&self, value: &Value) -> Result<Value, Error> {
        match value {
            Value::Null => Ok(Value::Null),
            Value::String(s) if is_numeric(s.as_bytes()) => {
                Ok(Value::Float(string_to_float(s.as_bytes())))
            }
            _ => Err(Error::transformation_failed("Expected a numeric string.")),
        }
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let float = match value {
            Value::Null => return Ok(Value::Null),
            Value::Int(i) => {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "PHP's (float) of an int rounds to the nearest float"
                )]
                let f = *i as f64;
                f
            }
            Value::Float(f) => *f,
            _ => return Err(Error::transformation_failed("Expected a numeric.")),
        };

        if let Some(scale) = self.scale.filter(|&scale| scale > 0) {
            let scale = usize::try_from(scale).unwrap_or(usize::MAX);
            return Ok(Value::string(number_format(float, scale, ".", "")));
        }

        Ok(Value::string(match value {
            Value::Int(i) => i.to_string(),
            _ => float_to_string(float),
        }))
    }
}
