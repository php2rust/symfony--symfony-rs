//! Port of Extension/Validator/Constraints/FormValidatorPerformanceTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Validator/Constraints/FormValidatorPerformanceTest.php

use std::sync::Arc;
use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::extension::validator::validator_extension::validator_extension;
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryRef;
use symfony_validator::validation;

type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

/// `findClickedButton()` used to have an exponential number of calls.
///
/// `FormPerformanceTestCase::setMaxRunningTime(1)`: the test fails when it
/// runs longer than one second.
#[test]
fn testValidationPerformance() -> Result {
    let max_running_time = Duration::from_secs(1);
    let extension = validator_extension(validation::create_validator(), None, None, None)?;
    let factory: FormFactoryRef = FormFactoryBuilder::new(false)
        .add_extension(Arc::new(extension))
        .get_form_factory();

    let start = Instant::now();
    let builder = factory.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;

    for i in 0..40_i64 {
        builder.add(
            BuilderChild::Name(i.to_string()),
            Some(form_type::CLASS),
            PhpArray::new(),
        )?;

        let child = builder.get(&i.to_string())?;
        for name in ["a", "b", "c"] {
            child.add(BuilderChild::from(name), None, PhpArray::new())?;
        }
    }

    let form = builder.get_form()?;

    form.submit(Value::Null, true)?;
    let time = start.elapsed();

    assert!(
        time <= max_running_time,
        "expected running time: <= {max_running_time:?} but was: {time:?}"
    );
    Ok(())
}
