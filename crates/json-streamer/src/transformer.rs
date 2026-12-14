//! The Transformer namespace of symfony/json-streamer: transformers of
//! property values and of value objects.
//!
//! Upstream: none

pub mod date_interval_value_object_transformer;
pub mod date_time_value_object_transformer;
pub mod date_time_zone_value_object_transformer;
pub mod property_value_transformer_interface;
pub mod value_object_transformer_interface;

pub use date_interval_value_object_transformer::DateIntervalValueObjectTransformer;
pub use date_time_value_object_transformer::DateTimeValueObjectTransformer;
pub use date_time_zone_value_object_transformer::DateTimeZoneValueObjectTransformer;
use php_value::{Key, PhpArray, Value};
pub use property_value_transformer_interface::PropertyValueTransformerInterface;
pub use value_object_transformer_interface::ValueObjectTransformerInterface;

/// `$options[$key] ?? null`, `null` left out.
pub(crate) fn option<'a>(options: &'a PhpArray, key: &str) -> Option<&'a Value> {
    options.get(&Key::from(key)).filter(|v| !v.is_null())
}

/// `sprintf('at position %d: %s', $pos, $message)` of each error.
pub(crate) fn format_date_time_errors<'a>(
    errors: impl IntoIterator<Item = (&'a usize, &'a String)>,
) -> Vec<String> {
    errors
        .into_iter()
        .map(|(position, message)| format!("at position {position}: {message}"))
        .collect()
}
