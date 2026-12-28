//! The constants that the condition of a route can read.
//!
//! In PHP, `constant()` and `enum()` in a condition find every constant of
//! the application: the matcher gives them the pattern `*` and `*::*`. The
//! table is that of
//! [`symfony_expression_language::application_constants`], to which this
//! module adds the constants of `HttpFoundation`'s `Request`. An
//! application adds its own with [`define`].
//!
//! Upstream: none

use std::sync::Once;

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::constants::Registry;
use symfony_expression_language::application_constants;
use symfony_http_foundation::request::{CLASS as REQUEST, Request};

/// Adds the constants of `Request`, once.
fn add_request_constants() {
    static ADDED: Once = Once::new();
    ADDED.call_once(|| application_constants::define(request_constants));
}

fn request_constants(constants: &mut Registry) {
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
}

/// Changes the constants that the conditions of the matchers made later can
/// read: `define(|constants| constants.define("App\\Foo::BAR", value))`.
pub fn define(change: impl FnOnce(&mut Registry)) {
    add_request_constants();
    application_constants::define(change);
}

/// The constants now.
pub fn current() -> Registry {
    add_request_constants();
    application_constants::current()
}
