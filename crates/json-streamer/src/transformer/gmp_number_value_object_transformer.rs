//! Port of symfony/json-streamer Transformer/GmpNumberValueObjectTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/GmpNumberValueObjectTransformer.php

use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};
use symfony_php_classes::gmp::Gmp;
use symfony_type_info::Type;

use super::ValueObjectTransformerInterface;
use crate::exception::Previous;
use crate::{Error, Result};

/// `GmpNumberValueObjectTransformer`: a `\GMP` to a string and back.
#[derive(Debug, Clone, Copy, Default)]
pub struct GmpNumberValueObjectTransformer;

impl ValueObjectTransformerInterface for GmpNumberValueObjectTransformer {
    fn transform(&self, object: &Value, _options: &PhpArray) -> Result<Value> {
        let number = object
            .as_object()
            .and_then(|object| object.downcast_ref::<Gmp>());
        let Some(number) = number else {
            return Err(Error::invalid_argument(
                "The native value must be an instance of \"\\GMP\".",
            ));
        };
        Ok(PhpObject::to_php_string(number).map_or(Value::Null, Value::String))
    }

    fn reverse_transform(&self, scalar: &Value, _options: &PhpArray) -> Result<Value> {
        if !matches!(scalar, Value::String(_) | Value::Int(_)) {
            return Err(Error::invalid_argument(
                "The JSON value must be a string or an integer.",
            ));
        }
        Gmp::new(scalar).map(Value::new_object).map_err(|error| {
            Error::invalid_argument(error.message.to_string_lossy())
                .with_previous(Previous::Thrown(error))
        })
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        Gmp::CLASS
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Transformer\\GmpNumberValueObjectTransformer"
    }
}
