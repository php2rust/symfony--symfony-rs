//! Port of Extension/Core/CoreExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/CoreExtensionTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_form::exception::Error;
use symfony_form::extension::core::core_extension::core_extension;
use symfony_form::extension::core::types::{date_type, form_type};
use symfony_form::form_builder_interface::BuilderChild;
use symfony_form::form_factory_builder::FormFactoryBuilder;
use symfony_form::form_factory_interface::FormFactoryInterface;

#[test]
fn testTransformationFailuresAreConvertedIntoFormErrors() -> Result<(), Error> {
    let mut form_factory_builder = FormFactoryBuilder::new(false);
    let form_factory = form_factory_builder
        .add_extension(Arc::new(core_extension()))
        .get_form_factory();

    let builder = form_factory.create_builder(form_type::CLASS, Value::Null, PhpArray::new())?;
    builder.add(
        BuilderChild::from("foo"),
        Some(date_type::CLASS),
        arr!["widget" => "choice"],
    )?;
    let form = builder.get_form()?;
    form.submit(Value::from("foo"), true)?;

    assert!(!form.is_valid()?);
    Ok(())
}
