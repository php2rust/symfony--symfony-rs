//! Port of CompoundFormPerformanceTest.php.
//!
//! Upstream: symfony/form Tests/CompoundFormPerformanceTest.php

use std::time::{Duration, Instant};

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{
    birthday_type, choice_type, form_type, number_type, text_type,
};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::forms;

/// Create a compound form multiple times, as happens in a collection form.
///
/// `FormPerformanceTestCase::setMaxRunningTime(1)`: the test fails when it
/// runs longer than one second.
#[test]
fn testArrayBasedForm() -> Result<(), Error> {
    let max_running_time = Duration::from_secs(1);
    // FormIntegrationTestCase: Forms::createFormFactoryBuilder()->getFormFactory().
    let factory = forms::create_form_factory();
    let cities = PhpArray::list((1..=300_i64).map(Value::Int));

    let start = Instant::now();
    for _ in 0..40 {
        let builder = factory.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
        builder.add(
            BuilderChild::from("firstName"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add(
            BuilderChild::from("lastName"),
            Some(text_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add(
            BuilderChild::from("color"),
            Some(choice_type::CLASS),
            arr![
                "choices" => arr!["red" => "Red", "blue" => "Blue"],
                "required" => false,
            ],
        )?;
        builder.add(
            BuilderChild::from("age"),
            Some(number_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add(
            BuilderChild::from("birthDate"),
            Some(birthday_type::CLASS),
            PhpArray::new(),
        )?;
        builder.add(
            BuilderChild::from("city"),
            Some(choice_type::CLASS),
            // simulate 300 different cities
            arr!["choices" => cities.clone()],
        )?;
        let form = builder.get_form()?;

        // load the form into a view
        form.create_view(None)?;
    }
    let time = start.elapsed();

    assert!(
        time <= max_running_time,
        "expected running time: <= {max_running_time:?} but was: {time:?}"
    );
    Ok(())
}
