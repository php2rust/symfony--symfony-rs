//! Tests/Argument/AbstractArgumentTest.php at symfony/dependency-injection
//! 7e8d8611. Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/AbstractArgumentTest.php

use php2rs_rustfony_dependency_injection::argument::AbstractArgument;

#[test]
fn testAbstractArgumentGetters() {
    let argument = AbstractArgument::new("should be defined by Pass");
    assert_eq!("should be defined by Pass", argument.text());
}
