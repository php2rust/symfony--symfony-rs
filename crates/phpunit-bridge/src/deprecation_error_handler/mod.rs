//! The deprecation handler's parts that work without PHP's error handler:
//! its configuration (`SYMFONY_DEPRECATIONS_HELPER`), a deprecation and
//! where it comes from, and the groups that count them.
//!
//! Upstream: symfony/phpunit-bridge DeprecationErrorHandler.php

pub mod configuration;
pub mod deprecation;
pub mod deprecation_group;
pub mod deprecation_notice;
