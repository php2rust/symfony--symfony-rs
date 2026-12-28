//! Tests/Exception/InvalidParameterTypeExceptionTest.php at
//! symfony/dependency-injection 7e8d8611. Names and assertions are
//! PHPUnit's. The `\ReflectionParameter` of each case is given as what
//! the exception reads from it: the declaring function (`Class::method`
//! or a function name), the 0-based position and the declared type.
//!
//! Upstream: symfony/dependency-injection Tests/Exception/InvalidParameterTypeExceptionTest.php

use php2rs_rustfony_dependency_injection::Error;
use rstest::rstest;

#[rstest]
#[case::static_method(
    "Symfony\\Component\\DependencyInjection\\Tests\\Exception\\MyClass::doSomething",
    "Invalid definition for service \"my_service\": argument 1 of \"Symfony\\Component\\DependencyInjection\\Tests\\Exception\\MyClass::doSomething()\" accepts \"array\", \"int\" passed."
)]
#[case::function(
    "Symfony\\Component\\DependencyInjection\\Tests\\Exception\\myFunction",
    "Invalid definition for service \"my_service\": argument 1 of \"Symfony\\Component\\DependencyInjection\\Tests\\Exception\\myFunction()\" accepts \"array\", \"int\" passed."
)]
fn testExceptionMessage(#[case] function: &str, #[case] expected_message: &str) {
    let exception = Error::invalid_parameter_type("my_service", "int", function, 0, "array");

    assert_eq!(expected_message, exception.message());
}
