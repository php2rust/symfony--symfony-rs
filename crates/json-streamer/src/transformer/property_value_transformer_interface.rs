//! Port of symfony/json-streamer Transformer/PropertyValueTransformerInterface.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/PropertyValueTransformerInterface.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_type_info::Type;

use crate::Result;

/// `PropertyValueTransformerInterface`: transforms a property value
/// before it is written, or after it is read.
pub trait PropertyValueTransformerInterface: Send + Sync {
    /// `transform($value, $options)`.
    fn transform(&self, value: &Value, options: &PhpArray) -> Result<Value>;

    /// `static getStreamValueType()`.
    fn stream_value_type(&self) -> Type;
}
