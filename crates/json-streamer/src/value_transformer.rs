//! The deprecated `ValueTransformer` namespace of symfony/json-streamer.
//!
//! PHP triggers each deprecation when the class is loaded; here it is
//! triggered once, the first time a transformer is made.
//!
//! Upstream: none

pub mod date_time_to_string_value_transformer;
pub mod string_to_date_time_value_transformer;
pub mod value_transformer_interface;

pub use date_time_to_string_value_transformer::DateTimeToStringValueTransformer;
pub use string_to_date_time_value_transformer::StringToDateTimeValueTransformer;
pub use value_transformer_interface::ValueTransformerInterface;
