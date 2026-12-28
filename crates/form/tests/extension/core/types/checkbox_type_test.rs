//! Port of Extension/Core/Type/CheckboxTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/CheckboxTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::CallbackTransformer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::{checkbox_type, form_type};
use php2rs_rustfony_form::form_interface::{Child, FormRef};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_exception;

const CASE: Case = Case::new(checkbox_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `$view->vars['checked']` after `setData($data)`.
fn checked(options: PhpArray, data: bool) -> Result<Value, Error> {
    let form = create(options)?;
    form.set_data(Value::Bool(data))?;
    Ok(form.create_view(None)?.var("checked"))
}

/// Submits `submitted` to a new checkbox and checks its model and view
/// data.
fn assert_submitted(
    options: PhpArray,
    submitted: Value,
    data: bool,
    view_data: &Value,
) -> Result<(), Error> {
    let form = create(options)?;
    form.submit(submitted, true)?;

    assert_identical(&Value::Bool(data), &form.get_data()?);
    assert_identical(view_data, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testDataIsFalseByDefault() -> Result<(), Error> {
    let form = create(PhpArray::new())?;

    assert_identical(&Value::Bool(false), &form.get_data()?);
    assert_identical(&Value::Bool(false), &form.get_norm_data()?);
    assert_identical(&Value::Null, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testPassValueToView() -> Result<(), Error> {
    let view = create(arr!["value" => "foobar"])?.create_view(None)?;

    assert_identical(&Value::from("foobar"), &view.var("value"));
    Ok(())
}

#[test]
fn testCheckedIfDataTrue() -> Result<(), Error> {
    assert_identical(&Value::Bool(true), &checked(PhpArray::new(), true)?);
    Ok(())
}

#[test]
fn testCheckedIfDataTrueWithEmptyValue() -> Result<(), Error> {
    assert_identical(&Value::Bool(true), &checked(arr!["value" => ""], true)?);
    Ok(())
}

#[test]
fn testNotCheckedIfDataFalse() -> Result<(), Error> {
    assert_identical(&Value::Bool(false), &checked(PhpArray::new(), false)?);
    Ok(())
}

#[test]
fn testSubmitWithValueChecked() -> Result<(), Error> {
    assert_submitted(
        arr!["value" => "foobar"],
        Value::from("foobar"),
        true,
        &Value::from("foobar"),
    )
}

#[test]
fn testSubmitWithRandomValueChecked() -> Result<(), Error> {
    assert_submitted(
        arr!["value" => "foobar"],
        Value::from("krixikraxi"),
        true,
        &Value::from("foobar"),
    )
}

#[test]
fn testSubmitWithValueUnchecked() -> Result<(), Error> {
    assert_submitted(arr!["value" => "foobar"], Value::Null, false, &Value::Null)
}

#[test]
fn testSubmitWithEmptyValueChecked() -> Result<(), Error> {
    assert_submitted(arr!["value" => ""], Value::from(""), true, &Value::from(""))
}

#[test]
fn testSubmitWithEmptyValueUnchecked() -> Result<(), Error> {
    assert_submitted(arr!["value" => ""], Value::Null, false, &Value::Null)
}

#[test]
fn testSubmitWithEmptyValueAndFalseUnchecked() -> Result<(), Error> {
    assert_submitted(arr!["value" => ""], Value::Bool(false), false, &Value::Null)
}

#[test]
fn testSubmitWithEmptyValueAndTrueChecked() -> Result<(), Error> {
    assert_submitted(
        arr!["value" => ""],
        Value::Bool(true),
        true,
        &Value::from(""),
    )
}

/// `provideCustomModelTransformerData()`.
const CUSTOM_MODEL_TRANSFORMER_DATA: [(&str, bool); 2] = [("checked", true), ("unchecked", false)];

#[test]
fn testCustomModelTransformer() -> Result<(), Error> {
    for (data, checked) in CUSTOM_MODEL_TRANSFORMER_DATA {
        // present a binary status field as a checkbox
        let transformer = CallbackTransformer::new(
            |value| {
                Ok(Value::Bool(
                    php2rs_compatibility_tools::value::compare::loose_equals(
                        value,
                        &Value::from("checked"),
                    ),
                ))
            },
            |value| {
                Ok(Value::from(if value.is_truthy() {
                    "checked"
                } else {
                    "unchecked"
                }))
            },
        );

        let builder =
            base::factory().create_builder(CASE.tested_type, Value::Null, PhpArray::new())?;
        builder.add_model_transformer(Arc::new(transformer), false)?;
        let form = builder.get_form()?;

        form.set_data(Value::from(data))?;
        let view = form.create_view(None)?;

        assert_identical(&Value::from(data), &form.get_data()?);
        assert_identical(&Value::Bool(checked), &form.get_norm_data()?);
        assert!(php2rs_compatibility_tools::value::compare::loose_equals(
            &view.var("checked"),
            &Value::Bool(checked)
        ));
    }
    Ok(())
}

/// `provideCustomFalseValues()`.
const CUSTOM_FALSE_VALUES: [&str; 3] = ["", "false", "0"];

#[test]
fn testCustomFalseValues() -> Result<(), Error> {
    for false_value in CUSTOM_FALSE_VALUES {
        let form = create(arr!["false_values" => list![false_value]])?;
        form.submit(Value::from(false_value), true)?;
        assert_identical(&Value::Bool(false), &form.get_data()?);
    }
    Ok(())
}

/// A form with the checked field `checkbox`, whose false value is `'0'`.
fn form_with_checkbox() -> Result<FormRef, Error> {
    let form = base::factory().create(
        form_type::CLASS,
        Value::from(arr!["checkbox" => true]),
        PhpArray::new(),
    )?;
    form.add(
        Child::Name("checkbox".to_owned()),
        Some(CASE.tested_type),
        &arr!["false_values" => list!["0"]],
    )?;
    Ok(form)
}

#[test]
fn testMissingCheckboxIsSubmittedWithItsFirstFalseValue() -> Result<(), Error> {
    let form = form_with_checkbox()?;

    form.submit(Value::from(PhpArray::new()), true)?;

    assert!(form.get("checkbox")?.is_synchronized());
    assert_identical(&Value::Bool(false), &form.get("checkbox")?.get_data()?);
    Ok(())
}

#[test]
fn testMissingCheckboxIsLeftUntouchedWhenMissingFieldsAreNotCleared() -> Result<(), Error> {
    let form = form_with_checkbox()?;

    form.submit(Value::from(PhpArray::new()), false)?;

    assert_identical(&Value::Bool(true), &form.get("checkbox")?.get_data()?);
    Ok(())
}

#[test]
fn testDontAllowNonArrayFalseValues() {
    let result = create(arr!["false_values" => "invalid"]);
    let message = result
        .as_ref()
        .err()
        .map_or_else(String::new, |error| error.message.clone());
    assert!(
        message.contains(
            "\"false_values\" with value \"invalid\" is expected to be of type \"array\""
        ),
        "{message}"
    );
    assert_exception(
        "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException",
        result.map(drop),
    );
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(
        &CASE,
        &Value::Bool(false),
        &Value::Bool(false),
        &Value::Null,
    )
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let form = create(arr!["empty_data" => "empty"])?;
    form.submit(Value::Null, true)?;

    // view data is transformed to the string true value
    assert_identical(&Value::from("1"), &form.get_view_data()?);
    assert_identical(&Value::Bool(true), &form.get_norm_data()?);
    assert_identical(&Value::Bool(true), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNullIsEmpty() -> Result<(), Error> {
    let form = create(PhpArray::new())?;

    form.submit(Value::Null, true)?;

    assert!(form.is_empty()?);
    Ok(())
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    base::test_pass_multipart_false_to_view(&CASE)
}
