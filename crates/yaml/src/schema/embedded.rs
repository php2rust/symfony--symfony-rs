//! JSON Schemas compiled into the program.
//!
//! A PHP application finds the schemas of its packages on disk in
//! `vendor/`. A converted application has no `vendor/`: the code that
//! resolves a file to such a schema embeds it here under an absolute
//! path, and the validator reads it as if it were a file at that path.
//!
//! Upstream: none

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

use php2rs_compatibility_tools::value::PhpString;

static SCHEMAS: RwLock<BTreeMap<Vec<u8>, &'static str>> = RwLock::new(BTreeMap::new());

/// Serves `contents` at the absolute path `path`, which it returns.
pub fn embed(path: &str, contents: &'static str) -> PhpString {
    SCHEMAS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(path.as_bytes().to_vec(), contents);
    PhpString::from(path)
}

/// The schema that is embedded at `path`.
#[must_use]
pub fn contents(path: &[u8]) -> Option<&'static str> {
    SCHEMAS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(path)
        .copied()
}
