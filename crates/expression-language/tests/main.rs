//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module; the shared helpers are
//! compiled once here.
//!
//! Upstream: none

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    non_snake_case,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]

mod common;

mod constant_function_provider;
mod expression_function;
mod expression_language;
mod lexer;
mod node_arguments_node;
mod node_array_node;
mod node_binary_node;
mod node_conditional_node;
mod node_constant_node;
mod node_function_node;
mod node_get_attr_node;
mod node_name_node;
mod node_node;
mod node_null_coalesced_name_node;
mod node_unary_node;
mod parser;
mod php;
mod properties;
mod serialized_parsed_expression;
