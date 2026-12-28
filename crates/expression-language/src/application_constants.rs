//! The constants of the application, for the languages that give
//! `constant()` and `enum()` the patterns `*` and `*::*`.
//!
//! PHP finds every constant of a program by its name. Rust has no table of
//! them, so this module keeps one: it starts with the constants of PHP's
//! core, components add theirs, and an application adds its own with
//! [`define`].
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use php2rs_compatibility_tools::value::constants::Registry;

use crate::constant_function_provider::ConstantFunctionProvider;
use crate::syntax_error::Error;

static CONSTANTS: LazyLock<RwLock<Registry>> = LazyLock::new(|| RwLock::new(Registry::with_core()));

/// Changes the constants that the languages made later can read:
/// `define(|constants| constants.define("App\\Foo::BAR", value))`.
pub fn define(change: impl FnOnce(&mut Registry)) {
    change(&mut CONSTANTS.write().unwrap_or_else(PoisonError::into_inner));
}

/// The constants now.
pub fn current() -> Registry {
    CONSTANTS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// `new ConstantFunctionProvider(['*', '*::*'])`: every constant of the
/// application, as it is now.
///
/// # Errors
///
/// Those of [`ConstantFunctionProvider::new`].
pub fn provider() -> Result<ConstantFunctionProvider, Error> {
    ConstantFunctionProvider::new(&["*", "*::*"], Arc::new(current()))
}
