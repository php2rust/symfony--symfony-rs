//! Tests/Argument/AbstractArgumentTest.php at symfony/dependency-injection
//! 351e4d1b. Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/Argument/AbstractArgumentTest.php

use symfony_dependency_injection::argument::AbstractArgument;

#[test]
fn testAbstractArgumentGetters() {
    let argument = AbstractArgument::new("should be defined by Pass");
    assert_eq!("should be defined by Pass", argument.text());
}
