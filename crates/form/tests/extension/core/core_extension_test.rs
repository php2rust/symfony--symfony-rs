//! Port of Extension/Core/CoreExtensionTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/CoreExtensionTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::core_extension::core_extension;
use php2rs_rustfony_form::extension::core::types::{
    country_type, currency_type, date_type, form_type, language_type, locale_type, timezone_type,
};
use php2rs_rustfony_form::form_builder_interface::BuilderChild;
use php2rs_rustfony_form::form_factory_builder::FormFactoryBuilder;
use php2rs_rustfony_form::form_factory_interface::FormFactoryInterface;
use php2rs_rustfony_form::forms;
use rstest::rstest;

use super::types::intl_type_test_case::assert_contains_choice;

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

#[rstest]
#[case(country_type::CLASS, "DE", "Allemagne", PhpArray::new())]
#[case(currency_type::CLASS, "EUR", "euro", PhpArray::new())]
#[case(language_type::CLASS, "de", "allemand", PhpArray::new())]
#[case(locale_type::CLASS, "de", "allemand", PhpArray::new())]
#[case(
    timezone_type::CLASS,
    "Asia/Tokyo",
    "heure du Japon (Tokyo)",
    arr!["intl" => true]
)]
fn testChoiceLabelsFollowTheDefaultLocale(
    #[case] type_: &str,
    #[case] code: &str,
    #[case] label: &str,
    #[case] options: PhpArray,
) -> Result<(), Error> {
    let factory = forms::create_form_factory();

    Locale::set_default("en");
    factory
        .create(type_, Value::Null, options.clone())?
        .create_view(None)?;

    Locale::set_default("fr");
    let view = factory
        .create(type_, Value::Null, options)?
        .create_view(None)?;
    let Value::Array(choices) = view.var("choices") else {
        panic!("no choices");
    };

    assert_contains_choice(&choices, code, label);
    Ok(())
}
