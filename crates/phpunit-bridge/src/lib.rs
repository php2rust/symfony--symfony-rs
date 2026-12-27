//! Port of the symfony/phpunit-bridge component: the parts that are not
//! PHPUnit's runner. `ClockMock`, `DnsMock` and `ClassExistsMock` replace
//! PHP functions for the current thread instead of in a test class's
//! namespace, and the deprecation handler's configuration, deprecations
//! and their grouping work on deprecations the caller collects. The parts
//! for HTTP recordings and for `DebugClassLoader`'s deprecations take the
//! test, or the trace, that PHPUnit gives them upstream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

#[cfg(feature = "http-client")]
pub mod attribute;
pub mod class_exists_mock;
pub mod clock_mock;
#[cfg(feature = "error-handler")]
pub mod debug_class_loader_issue_trigger_resolver;
pub mod deprecation_error_handler;
pub mod dns_mock;
#[cfg(feature = "http-client")]
pub mod extension;
#[cfg(feature = "http-client")]
pub mod http_recorder;
