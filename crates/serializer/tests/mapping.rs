//! Tests of the mapping metadata.
//!
//! Upstream: none

mod attribute_metadata_test;
mod class_discriminator_from_class_metadata_test;
mod class_discriminator_mapping_test;
mod class_metadata_test;
mod factory;
mod loader;
pub mod test_class_metadata_factory;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

/// `[$key => $value, ...]` with string values.
pub fn strings(entries: &[(&str, &str)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from(*key), Value::from(*value));
    }
    array
}

/// `[$group => $context, ...]`.
pub fn contexts(entries: &[(&str, PhpArray)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (key, value) in entries {
        array.insert(Key::from(*key), Value::Array(value.clone()));
    }
    array
}

/// A group list.
pub fn groups(groups: &[&str]) -> Vec<String> {
    groups.iter().map(|g| (*g).to_owned()).collect()
}
