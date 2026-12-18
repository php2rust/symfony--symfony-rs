//! Port of the symfony/phpunit-bridge component: the parts that are not
//! PHPUnit's runner. `ClockMock`, `DnsMock` and `ClassExistsMock` replace
//! PHP functions for the current thread instead of in a test class's
//! namespace, and the deprecation handler's configuration, deprecations
//! and their grouping work on deprecations the caller collects.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

#![forbid(unsafe_code)]

pub mod class_exists_mock;
pub mod clock_mock;
pub mod deprecation_error_handler;
pub mod dns_mock;
