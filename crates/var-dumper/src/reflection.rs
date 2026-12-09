//! Where a class is declared: the file and start line that PHP's
//! `ReflectionClass::getFileName()` and `getStartLine()` give for a
//! user class. Rust classes have no PHP file, so an application or a test
//! registers the location it wants shown (the casters' `file` and `line`
//! attributes); an unregistered class has none, as an internal class.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

/// A class's declaring file and start line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassLocation {
    pub file: Vec<u8>,
    pub line: i64,
}

static LOCATIONS: RwLock<Option<HashMap<String, ClassLocation>>> = RwLock::new(None);

/// Records that `class` is declared at `file`:`line`.
pub fn register_class(class: &str, file: &[u8], line: i64) {
    LOCATIONS
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .get_or_insert_with(HashMap::new)
        .insert(
            class.trim_start_matches('\\').to_ascii_lowercase(),
            ClassLocation {
                file: file.to_vec(),
                line,
            },
        );
}

/// Where `class` is declared, when it was registered.
pub fn class_location(class: &str) -> Option<ClassLocation> {
    LOCATIONS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()?
        .get(&class.trim_start_matches('\\').to_ascii_lowercase())
        .cloned()
}
