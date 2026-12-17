//! The tests whose fixture classes are objects that can change
//! ([`user_class`]), built as one binary.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod deep_clone_test;
mod hydrator_test;
mod instantiator_test;
mod user_class;
mod var_exporter_test;
