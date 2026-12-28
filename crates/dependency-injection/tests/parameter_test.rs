//! Tests/ParameterTest.php at symfony/dependency-injection 7e8d8611.
//! Names and assertions are PHPUnit's.
//!
//! Upstream: symfony/dependency-injection Tests/ParameterTest.php

use php2rs_rustfony_dependency_injection::Parameter;

#[test]
fn testConstructor() {
    let parameter = Parameter::new("foo");
    assert_eq!(
        "foo",
        parameter.to_string(),
        "__construct() sets the id of the parameter, which is used for the __toString() method"
    );
}
