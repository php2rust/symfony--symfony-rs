//! Port of symfony/json-streamer Transformer/ValueObjectTransformerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/ValueObjectTransformerInterface.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;

use crate::Result;

/// `ValueObjectTransformerInterface`: a value object written as a scalar
/// and read back from it.
pub trait ValueObjectTransformerInterface: Send + Sync {
    /// `transform($object, $options)`: the object's scalar.
    fn transform(&self, object: &Value, options: &PhpArray) -> Result<Value>;

    /// `reverseTransform($scalar, $options)`: the object.
    fn reverse_transform(&self, scalar: &Value, options: &PhpArray) -> Result<Value>;

    /// `static getStreamValueType()`: a builtin type.
    fn stream_value_type(&self) -> Type;

    /// `static getValueObjectClassName()`.
    fn value_object_class_name(&self) -> &'static str;

    /// `$transformer::class`, for messages.
    fn class(&self) -> &'static str;
}
