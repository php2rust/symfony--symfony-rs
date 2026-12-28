//! The integration tests, built as one binary: one link instead of one per
//! file. Each `tests/*.rs` file is a module.
//!
//! Upstream: none

#![allow(non_snake_case, reason = "the test names are PHPUnit's")]

/// A PHP array literal: `arr!["k" => v, ...]`.
macro_rules! arr {
    () => { php2rs_compatibility_tools::value::PhpArray::new() };
    ($($k:expr => $v:expr),+ $(,)?) => {{
        let mut array = php2rs_compatibility_tools::value::PhpArray::new();
        $(array.insert(php2rs_compatibility_tools::value::Key::from($k), php2rs_compatibility_tools::value::Value::from($v));)+
        array
    }};
}

mod csrf_token_manager_test;
mod delegating_csrf_token_manager_test;
mod mocks;
mod same_origin_csrf_listener_test;
mod same_origin_csrf_token_manager_test;
mod token_generator;
mod token_storage;
mod values_test;
