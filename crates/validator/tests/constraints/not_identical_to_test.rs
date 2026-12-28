//! Port of NotIdenticalToTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NotIdenticalToTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_validator::constraints::abstract_comparison::ComparisonOptions;
use php2rs_rustfony_validator::constraints::comparisons::NotIdenticalTo;
use php2rs_rustfony_validator::exception::Error;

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
