//! Port of Extension/Core/Type/ChoiceTypePerformanceTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ChoiceTypePerformanceTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::choice_type;

use super::base_type_test_case as base;

/// This test case is realistic in collection forms where each
/// row contains the same choice field.
///
/// `FormPerformanceTestCase::setMaxRunningTime(1)`: the test fails when it
/// runs longer than one second. `random_int(1, 400)` is replaced by a fixed
/// sequence of data in the same range.
#[test]
fn testSameChoiceFieldCreatedMultipleTimes() -> Result<(), Error> {
    let max_running_time = Duration::from_secs(1);
    let choices = PhpArray::list((1..=300_i64).map(Value::Int));

    let factory = base::factory();
    let start = Instant::now();
    for i in 0..100_i64 {
        factory.create(
            choice_type::CLASS,
            Value::Int(i * 4 % 400 + 1),
            arr!["choices" => choices.clone()],
        )?;
    }
    let time = start.elapsed();

    assert!(
        time <= max_running_time,
        "expected running time: <= {max_running_time:?} but was: {time:?}"
    );
    Ok(())
}
