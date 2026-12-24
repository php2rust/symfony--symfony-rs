//! Port of Symfony\Component\VarDumper\Cloner\Cursor.php: the position of
//! a dumper in a cloned [`Data`](super::data::Data) structure.
//!
//! Upstream: symfony/var-dumper Cloner/Cursor.php

use php2rs_compatibility_tools::value::{PhpArray, Value};

use super::stub::Stub;

/// What a dumper is looking at.
#[expect(
    clippy::struct_excessive_bools,
    reason = "Cursor.php's public properties, one for one"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct Cursor {
    pub depth: i64,
    pub ref_index: i64,
    pub soft_ref_to: i64,
    pub soft_ref_count: i64,
    pub soft_ref_handle: i64,
    pub hard_ref_to: i64,
    pub hard_ref_count: i64,
    pub hard_ref_handle: i64,
    pub hash_type: i64,
    /// `string|int|null`.
    pub hash_key: Value,
    pub hash_key_is_binary: bool,
    pub hash_index: i64,
    pub hash_length: i64,
    pub hash_cut: i64,
    pub stop: bool,
    pub attr: PhpArray,
    pub skip_children: bool,
}

impl Cursor {
    pub const HASH_INDEXED: i64 = Stub::ARRAY_INDEXED;
    pub const HASH_ASSOC: i64 = Stub::ARRAY_ASSOC;
    pub const HASH_OBJECT: i64 = Stub::TYPE_OBJECT;
    pub const HASH_RESOURCE: i64 = Stub::TYPE_RESOURCE;
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            depth: 0,
            ref_index: 0,
            soft_ref_to: 0,
            soft_ref_count: 0,
            soft_ref_handle: 0,
            hard_ref_to: 0,
            hard_ref_count: 0,
            hard_ref_handle: 0,
            hash_type: 0,
            hash_key: Value::Null,
            hash_key_is_binary: false,
            hash_index: 0,
            hash_length: 0,
            hash_cut: 0,
            stop: false,
            attr: PhpArray::new(),
            skip_children: false,
        }
    }
}
