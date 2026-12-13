//! The feature test traits of `Tests/Normalizer/Features`, each a module
//! of functions that a normalizer test calls with its own normalizers.
//!
//! Upstream: none

pub mod attributes;
pub mod cacheable_object_attributes;
pub mod callbacks;
pub mod circular_reference;
pub mod constructor_arguments;
pub mod context_metadata;
pub mod filter_bool;
pub mod groups;
pub mod ignored_attributes;
pub mod max_depth;
pub mod object_to_populate;
pub mod skip_null_values;
pub mod skip_uninitialized_values;
pub mod type_enforcement;

use crate::declared;

/// `Tests\Normalizer\Features\$name::class`.
pub fn class(name: &str) -> String {
    declared::class(&format!("Normalizer\\Features\\{name}"))
}
