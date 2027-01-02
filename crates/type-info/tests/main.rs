//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a panic fails the test, as an exception does in PHPUnit"
)]

mod common;

mod array_shape_type_test;
mod backed_enum_type_test;
mod builtin_type_test;
mod by_name_recorded;
mod collection_type_test;
mod dependency_injection;
mod enum_type_test;
mod generic_type_test;
mod intersection_type_test;
mod nullable_type_test;
mod object_shape_type_test;
mod object_type_test;
mod php_doc_aware_reflection_type_resolver_test;
mod reflection_parameter_type_resolver_test;
mod reflection_property_type_resolver_test;
mod reflection_return_type_resolver_test;
mod reflection_type_resolver_test;
mod string_type_resolver_test;
mod template_type_test;
mod type_context_factory_test;
mod type_context_test;
mod type_factory_test;
mod type_info_bundle_test;
mod type_resolver_test;
mod type_test;
mod union_type_test;
