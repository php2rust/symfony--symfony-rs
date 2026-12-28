//! Upstream: none

mod discord_author_embed_object_test;
mod discord_embed_test;
mod discord_field_embed_object_test;
mod discord_footer_embed_object_test;

use php2rs_compatibility_tools::value::{PhpArray, Value};

/// `[$key => $value, ...]` of strings.
pub fn strings(entries: &[(&str, &str)]) -> PhpArray {
    PhpArray::from_iter(entries.iter().map(|(k, v)| (*k, Value::from(*v))))
}
