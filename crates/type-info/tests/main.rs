//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

mod common;

mod array_shape_type_test;
mod backed_enum_type_test;
mod builtin_type_test;
mod collection_type_test;
mod enum_type_test;
mod generic_type_test;
mod intersection_type_test;
mod nullable_type_test;
mod object_shape_type_test;
mod object_type_test;
mod template_type_test;
mod type_factory_test;
mod type_test;
mod union_type_test;
