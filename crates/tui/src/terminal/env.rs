//! What the terminal reads from PHP's environment: `getenv()` and
//! `putenv()`, for the current thread.
//!
//! PHP reads the process environment. Changing it is `unsafe` in Rust, so
//! `putenv()` writes an overlay that `getenv()` reads first, as the Console
//! and Dotenv crates do; it is per thread, so tests that set variables do
//! not see each other's.
//!
//! Upstream: none

use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    /// `putenv('NAME=value')` is `Some(value)`, `putenv('NAME')` is `None`.
    static OVERLAY: RefCell<HashMap<String, Option<Vec<u8>>>> = RefCell::new(HashMap::new());
}

/// `getenv($name)`: `None` is PHP's `false`.
#[must_use]
pub fn getenv(name: &str) -> Option<Vec<u8>> {
    OVERLAY
        .with(|overlay| overlay.borrow().get(name).cloned())
        .unwrap_or_else(|| std::env::var_os(name).map(|value| value.as_encoded_bytes().to_vec()))
}

/// `putenv("$name=$value")`, or `putenv($name)` with `None` to unset.
pub fn putenv(name: &str, value: Option<&str>) {
    OVERLAY.with(|overlay| {
        overlay.borrow_mut().insert(
            name.to_owned(),
            value.map(|value| value.as_bytes().to_vec()),
        );
    });
}
