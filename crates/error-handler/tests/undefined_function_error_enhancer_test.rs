//! Port of Symfony\Component\ErrorHandler\Tests\ErrorEnhancer\UndefinedFunctionErrorEnhancerTest.php.
//!
//! The function `test_namespaced_function()` that upstream's test file
//! declares is defined in [`engine`]'s function table.
//!
//! Upstream: symfony/error-handler Tests/ErrorEnhancer/UndefinedFunctionErrorEnhancerTest.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_error_handler::engine;
use php2rs_rustfony_error_handler::error::{self, UNDEFINED_FUNCTION_ERROR};
use php2rs_rustfony_error_handler::error_enhancer::ErrorEnhancerInterface;
use php2rs_rustfony_error_handler::error_enhancer::undefined_function_error_enhancer::UndefinedFunctionErrorEnhancer;
use rstest::rstest;

#[rstest]
#[case::global_with_candidate(
    "Call to undefined function test_namespaced_function()",
    "Attempted to call undefined function \"test_namespaced_function\" from the global namespace.\nDid you mean to call \"\\symfony\\component\\errorhandler\\tests\\errorenhancer\\test_namespaced_function\"?"
)]
#[case::namespaced_with_candidate(
    "Call to undefined function Foo\\Bar\\Baz\\test_namespaced_function()",
    "Attempted to call undefined function \"test_namespaced_function\" from namespace \"Foo\\Bar\\Baz\".\nDid you mean to call \"\\symfony\\component\\errorhandler\\tests\\errorenhancer\\test_namespaced_function\"?"
)]
#[case::global(
    "Call to undefined function foo()",
    "Attempted to call undefined function \"foo\" from the global namespace."
)]
#[case::namespaced(
    "Call to undefined function Foo\\Bar\\Baz\\foo()",
    "Attempted to call undefined function \"foo\" from namespace \"Foo\\Bar\\Baz\"."
)]
fn testEnhance(#[case] original_message: &str, #[case] enhanced_message: &str) {
    error::register_classes();
    engine::define_function(
        "Symfony\\Component\\ErrorHandler\\Tests\\ErrorEnhancer\\test_namespaced_function",
    );
    let enhancer = UndefinedFunctionErrorEnhancer;

    let expected_line = line!();
    let error = enhancer
        .enhance(
            &Thrown::new("Error", original_message, 0)
                .with_property("file", Value::from(file!()))
                .with_property("line", Value::Int(i64::from(expected_line))),
        )
        .expect("an UndefinedFunctionError");

    assert!(error::instance_of(&error, UNDEFINED_FUNCTION_ERROR));
    // class names are case-insensitive and PHP do not return the same
    assert_eq!(
        enhanced_message.to_lowercase(),
        String::from_utf8_lossy(error.message.as_bytes()).to_lowercase()
    );
    assert_eq!(file!().as_bytes(), error::file(&error).as_bytes());
    assert_eq!(i64::from(expected_line), error::line(&error));
}
