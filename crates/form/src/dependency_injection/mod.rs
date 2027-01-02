//! The `DependencyInjection` namespace: [`FormPass`], which gives the
//! `form.extension` service the tagged types, type extensions and
//! guessers; [`services`], the form services of a booted container and
//! their constructors.
//!
//! Upstream: none

#[cfg(feature = "data-collector")]
pub mod data_collector_services;
mod form_pass;
mod helper_classes;
pub mod services;

pub use form_pass::FormPass;
pub use services::register_classes;
