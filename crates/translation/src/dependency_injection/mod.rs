//! The compiler passes of symfony/translation (`DependencyInjection/*`),
//! behind the `dependency-injection` feature.
//!
//! Upstream: none

pub mod translator_pass;

pub use translator_pass::TranslatorPass;
