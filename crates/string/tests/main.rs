//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

#[macro_use]
mod common;

mod ascii_slugger_test;
mod builtins;
mod byte_string_test;
mod code_point_string_test;
mod encodings;
mod english_inflector_test;
mod french_inflector_test;
mod functions_test;
mod inflector_vectors;
mod lazy_string_object;
mod lazy_string_test;
mod lazy_string_vectors;
mod objects_by_name;
mod preg;
mod slugger_test;
mod spanish_inflector_test;
mod unicode;
mod unicode_string_test;
mod wordwrap;
