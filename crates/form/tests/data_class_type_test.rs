//! Port of DataClassTypeTest.php.
//!
//! Upstream: symfony/form Tests/DataClassTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::data_class_type::DataClassType;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::form_type;
use php2rs_rustfony_form::form_type_interface::FormTypeInterface;
use php2rs_rustfony_form::forms;
use symfony_options_resolver::OptionsResolver;

use crate::common::assert_same;

/// `setUp()`: `$this->type`.
fn set_up() -> DataClassType {
    DataClassType::new(
        "App\\SomeData",
        "App\\ParentType",
        "some_data",
        DataClassType::fields_from_array(
            &arr!["foo" => list![Value::Null, arr!["label" => "Foo"]]],
        ),
        arr!["label" => "Bar"],
    )
}

#[test]
fn testGetParent() {
    assert_eq!(Some("App\\ParentType".to_owned()), set_up().get_parent());
}

#[test]
fn testConfigureOptions() -> Result<(), Box<dyn std::error::Error>> {
    let resolver = OptionsResolver::new();
    set_up().configure_options(&resolver)?;

    assert_same(
        &arr!["label" => "Bar", "data_class" => "App\\SomeData"],
        &resolver.resolve(&PhpArray::new())?,
    );
    Ok(())
}

/// The mocked builder is a real one: the added field shows its name, type
/// and options.
#[test]
fn testBuildForm() -> Result<(), Error> {
    let builder = forms::create_form_factory().create_builder(
        form_type::CLASS,
        Value::Null,
        PhpArray::new(),
    )?;

    set_up().build_form(&*builder, &PhpArray::new())?;

    assert_eq!(1, builder.count()?);
    let foo = builder.get("foo")?;
    assert_eq!(Value::from("Foo"), foo.get_option("label", Value::Null));
    Ok(())
}

#[test]
fn testGetBlockPrefix() {
    assert_eq!("some_data", set_up().get_block_prefix());
}

#[test]
fn testGetDataClass() {
    assert_eq!("App\\SomeData", set_up().get_data_class());
}
