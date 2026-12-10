//! Port of NotIdenticalToTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotIdenticalToTest.php

use php_value::{PhpArray, Value};
use symfony_validator::constraints::abstract_comparison::ComparisonOptions;
use symfony_validator::constraints::comparisons::NotIdenticalTo;
use symfony_validator::exception::Error;

#[test]
fn testArrayValueDoesNotTriggerDeprecation() -> Result<(), Error> {
    let constraint = NotIdenticalTo::new(ComparisonOptions {
        value: Value::Array(PhpArray::new()),
        ..ComparisonOptions::default()
    })?;
    assert!(constraint.value.identical(&Value::Array(PhpArray::new())));

    let list: PhpArray = (0_i64..).zip([1, 2, 3].map(Value::Int)).collect();
    let constraint = NotIdenticalTo::new(ComparisonOptions {
        value: Value::Array(list.clone()),
        ..ComparisonOptions::default()
    })?;
    assert!(constraint.value.identical(&Value::Array(list)));
    Ok(())
}

#[test]
fn testAttributes() {
    crate::common::comparison_attributes("NotIdenticalToDummy");
}
