//! Port of Symfony\Component\ErrorHandler\Tests\ErrorEnhancer\UndefinedMethodErrorEnhancerTest.php.
//!
//! `SplObjectStorage`'s methods are those of [`engine`]'s class table
//! (PHP 8.4).
//!
//! Upstream: symfony/error-handler Tests/ErrorEnhancer/UndefinedMethodErrorEnhancerTest.php

use php2rs_compatibility_tools::value::{Thrown, Value};
use php2rs_rustfony_error_handler::error::{self, UNDEFINED_METHOD_ERROR};
use php2rs_rustfony_error_handler::error_enhancer::ErrorEnhancerInterface;
use php2rs_rustfony_error_handler::error_enhancer::undefined_method_error_enhancer::UndefinedMethodErrorEnhancer;
use rstest::rstest;

#[rstest]
#[case::unknown(
    "Call to undefined method SplObjectStorage::what()",
    "Attempted to call an undefined method named \"what\" of class \"SplObjectStorage\"."
)]
#[case::empty(
    "Call to undefined method SplObjectStorage::()",
    "Attempted to call an undefined method named \"\" of class \"SplObjectStorage\"."
)]
#[case::one_candidate(
    "Call to undefined method SplObjectStorage::walid()",
    "Attempted to call an undefined method named \"walid\" of class \"SplObjectStorage\".\nDid you mean to call \"valid\"?"
)]
#[case::candidates(
    "Call to undefined method SplObjectStorage::offsetFet()",
    "Attempted to call an undefined method named \"offsetFet\" of class \"SplObjectStorage\".\nDid you mean to call e.g. \"offsetGet\", \"offsetSet\" or \"offsetUnset\"?"
)]
#[case::anonymous_class(
    "Call to undefined method class@anonymous::test()",
    "Attempted to call an undefined method named \"test\" of class \"class@anonymous\"."
)]
fn testEnhance(#[case] original_message: &str, #[case] enhanced_message: &str) {
    error::register_classes();
    let enhancer = UndefinedMethodErrorEnhancer;

    let expected_line = line!();
    let error = enhancer
        .enhance(
            &Thrown::new("Error", original_message, 0)
                .with_property("file", Value::from(file!()))
                .with_property("line", Value::Int(i64::from(expected_line))),
        )
        .expect("an UndefinedMethodError");

    assert!(error::instance_of(&error, UNDEFINED_METHOD_ERROR));
    assert_eq!(enhanced_message.as_bytes(), error.message.as_bytes());
    assert_eq!(file!().as_bytes(), error::file(&error).as_bytes());
    assert_eq!(i64::from(expected_line), error::line(&error));
}
