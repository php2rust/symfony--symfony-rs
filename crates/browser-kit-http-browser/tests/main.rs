//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! `HttpBrowserTest` extends `AbstractBrowserTest`: the symfony-browser-kit
//! file that ports it is mounted here too, over `TestHttpClient`.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

#[path = "../../browser-kit/tests/abstract_browser_test.rs"]
mod abstract_browser_test;
mod http_browser_test;
#[path = "../../browser-kit/tests/support.rs"]
mod support;
mod test_http_client;

/// What the inherited tests call `TestClient`: `getBrowser()` gives a
/// `TestHttpClient` here.
mod test_client {
    pub use crate::test_http_client::{SetNextResponse, TestHttpClient as TestClient};
}

use support::{assert_equals, assert_same, at, text};
