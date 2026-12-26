//! The constants that the condition of a route can read.
//!
//! In PHP, `constant()` and `enum()` in a condition find every constant of
//! the application: the matcher gives them the pattern `*` and `*::*`. Rust
//! has no table of the constants of a program, so this module keeps one: it
//! starts with the constants of PHP's core and of `HttpFoundation`'s
//! `Request`, and an application adds its own with [`define`].
//!
//! Upstream: none

use std::sync::{LazyLock, PoisonError, RwLock};

use php_value::Value;
use php_value::constants::Registry;
use symfony_http_foundation::request::{CLASS as REQUEST, Request};

static CONSTANTS: LazyLock<RwLock<Registry>> = LazyLock::new(|| RwLock::new(initial()));

/// PHP's core constants and those of `Request`.
fn initial() -> Registry {
    let mut constants = Registry::with_core();
    for (name, value) in Request::INT_CONSTANTS {
        constants.define(format!("{REQUEST}::{name}"), Value::Int(value));
    }
    for method in [
        Request::METHOD_HEAD,
        Request::METHOD_GET,
        Request::METHOD_POST,
        Request::METHOD_PUT,
        Request::METHOD_PATCH,
        Request::METHOD_DELETE,
        Request::METHOD_PURGE,
        Request::METHOD_OPTIONS,
        Request::METHOD_TRACE,
        Request::METHOD_CONNECT,
        Request::METHOD_QUERY,
    ] {
        constants.define(format!("{REQUEST}::METHOD_{method}"), Value::from(method));
    }
    constants
}

/// Changes the constants that the conditions of the matchers made later can
/// read: `define(|constants| constants.define("App\\Foo::BAR", value))`.
pub fn define(change: impl FnOnce(&mut Registry)) {
    change(&mut CONSTANTS.write().unwrap_or_else(PoisonError::into_inner));
}

/// The constants now.
pub(crate) fn current() -> Registry {
    CONSTANTS
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}
