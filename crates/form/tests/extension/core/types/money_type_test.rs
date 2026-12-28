//! Port of Extension/Core/Type/MoneyTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! `IntlTestHelper::requireFullIntl()` passes and sets the default locale
//! to `en`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/MoneyTypeTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::money_type;

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_exception;

const CASE: Case = Case::new(money_type::CLASS);

/// `setUp()`.
fn set_up() {
    Locale::set_default("en");
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `$form->createView()->vars[$name]`.
fn view_var(form: &FormRef, name: &str) -> Result<Value, Error> {
    Ok(form.create_view(None)?.var(name))
}

/// `$form->createView()->vars['attr'][$name]`.
fn attr(form: &FormRef, name: &str) -> Result<Value, Error> {
    Ok(match view_var(form, "attr")? {
        Value::Array(attr) => attr.get(&Key::from(name)).cloned().unwrap_or_default(),
        _ => Value::Null,
    })
}

/// The `money_pattern` view variable in `locale` with `options`.
fn money_pattern(locale: &str, options: PhpArray) -> Result<Value, Error> {
    set_up();
    Locale::set_default(locale);
    view_var(&create(options)?, "money_pattern")
}

#[test]
fn testPassMoneyPatternToView() -> Result<(), Error> {
    assert_identical(
        &Value::from("{{ widget }} €"),
        &money_pattern("de_DE", PhpArray::new())?,
    );
    Ok(())
}

#[test]
fn testMoneyPatternWorksForYen() -> Result<(), Error> {
    assert_identical(
        &Value::from("¥ {{ widget }}"),
        &money_pattern("en_US", arr!["currency" => "JPY"])?,
    );
    Ok(())
}

// https://github.com/symfony/symfony/issues/5458
#[test]
fn testPassDifferentPatternsForDifferentCurrencies() -> Result<(), Error> {
    assert_identical(
        &Value::from("{{ widget }} £"),
        &money_pattern("de_DE", arr!["currency" => "GBP"])?,
    );
    assert_identical(
        &Value::from("{{ widget }} €"),
        &money_pattern("de_DE", arr!["currency" => "EUR"])?,
    );
    Ok(())
}

#[test]
fn testMoneyPatternWorksForLocalesWithNonAsciiDigits() -> Result<(), Error> {
    assert_identical(
        &Value::from("€ {{ widget }}"),
        &money_pattern("fa_IR", PhpArray::new())?,
    );
    Ok(())
}

#[test]
fn testMoneyPatternIgnoresDirectionalMarks() -> Result<(), Error> {
    assert_identical(
        &Value::from("{{ widget }} €"),
        &money_pattern("he_IL", PhpArray::new())?,
    );
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    set_up();
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testMoneyPatternWithoutCurrency() -> Result<(), Error> {
    set_up();
    let form = create(arr!["currency" => false])?;
    assert_identical(
        &Value::from("{{ widget }}"),
        &view_var(&form, "money_pattern")?,
    );
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    set_up();
    let (empty_data, expected_data) = (Value::from("10.00"), Value::Float(10.0));
    let form = create(arr!["empty_data" => empty_data.clone()])?;
    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

/// `setData($data)`, then `assertSame($expected, createView()->vars['value'])`.
#[track_caller]
fn assert_view_value(options: PhpArray, data: Value, expected: &str) -> Result<(), Error> {
    let form = create(options)?;
    form.set_data(data)?;
    assert_identical(&Value::from(expected), &view_var(&form, "value")?);
    Ok(())
}

#[test]
fn testDefaultFormattingWithDefaultRounding() -> Result<(), Error> {
    set_up();
    assert_view_value(arr!["scale" => 0], Value::from("12345.54321"), "12346")
}

#[test]
fn testDefaultFormattingWithSpecifiedRounding() -> Result<(), Error> {
    set_up();
    assert_view_value(
        arr!["scale" => 0, "rounding_mode" => i64::from(NumberFormatter::ROUND_DOWN)],
        Value::from("12345.54321"),
        "12345",
    )
}

#[test]
fn testHtml5EnablesSpecificFormatting() -> Result<(), Error> {
    set_up();
    Locale::set_default("de_CH");
    let form = create(arr!["html5" => true, "scale" => 2])?;
    form.set_data(Value::from("12345.6"))?;

    assert_identical(&Value::from("12345.60"), &view_var(&form, "value")?);
    assert_identical(&Value::from("number"), &view_var(&form, "type")?);
    Ok(())
}

#[test]
fn testHtml5AddsStepAttributeIfNotSet() -> Result<(), Error> {
    set_up();
    let form = create(arr!["html5" => true])?;
    assert_identical(&Value::from("any"), &attr(&form, "step")?);

    let form = create(arr!["html5" => false, "scale" => 2])?;
    assert_identical(&Value::from("decimal"), &attr(&form, "inputmode")?);

    let form = create(arr!["html5" => false, "scale" => 0])?;
    assert_identical(&Value::from("numeric"), &attr(&form, "inputmode")?);
    Ok(())
}

#[test]
fn testHtml5DoesNotOverrideUserProvidedStep() -> Result<(), Error> {
    set_up();
    let form = create(arr!["html5" => true, "attr" => arr!["step" => "0.01"]])?;
    assert_identical(&Value::from("0.01"), &attr(&form, "step")?);

    let form = create(arr!["html5" => false, "scale" => 2])?;
    assert_identical(&Value::from("decimal"), &attr(&form, "inputmode")?);
    Ok(())
}

/// `submit($text)`, then `assertSame($expected, $form->getData())`.
#[track_caller]
fn assert_submitted_data(options: PhpArray, text: &str, expected: &Value) -> Result<(), Error> {
    set_up();
    let form = create(options)?;
    form.submit(Value::from(text), true)?;
    assert_identical(expected, &form.get_data()?);
    Ok(())
}

#[test]
fn testDefaultInput() -> Result<(), Error> {
    assert_submitted_data(
        arr!["divisor" => 100],
        "12345.67",
        &Value::Float(1_234_567.0),
    )
}

#[test]
fn testIntegerInput() -> Result<(), Error> {
    assert_submitted_data(
        arr!["divisor" => 100, "input" => "integer"],
        "12345.67",
        &Value::Int(1_234_567),
    )
}

#[test]
fn testIntegerInputWithoutDivisor() -> Result<(), Error> {
    assert_submitted_data(
        arr!["input" => "integer"],
        "1234567",
        &Value::Int(1_234_567),
    )
}

#[test]
fn testDefaultFormattingWithScaleAndStringInput() -> Result<(), Error> {
    set_up();
    assert_view_value(
        arr!["scale" => 2, "input" => "string"],
        Value::from("12345.67890"),
        "12345.68",
    )
}

/// `create($data, ['input' => 'string', 'scale' => 2])` fails with
/// "Expected a numeric string.".
#[track_caller]
fn assert_string_input_fails(data: Value) {
    set_up();
    let result = base::factory().create(
        CASE.tested_type,
        data,
        arr!["input" => "string", "scale" => 2],
    );
    if let Err(error) = &result {
        assert!(
            error.message.contains("Expected a numeric string."),
            "{}",
            error.message
        );
    }
    assert_exception("TransformationFailedException", result.map(drop));
}

#[test]
fn testStringInputWithFloatData() {
    assert_string_input_fails(Value::Float(12345.6789));
}

#[test]
fn testStringInputWithIntData() {
    assert_string_input_fails(Value::Int(12345));
}

/// `submit('1.234')`, then the data, norm data and view data.
#[track_caller]
fn assert_submits(options: PhpArray, data: &str, norm: f64, view: &str) -> Result<(), Error> {
    set_up();
    let form = create(options)?;
    form.submit(Value::from("1.234"), true)?;

    assert_identical(&Value::from(data), &form.get_data()?);
    assert_identical(&Value::Float(norm), &form.get_norm_data()?);
    assert_identical(&Value::from(view), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringInputWithDefaultScale() -> Result<(), Error> {
    assert_submits(arr!["input" => "string"], "1.23", 1.23, "1.23")
}

#[test]
fn testSubmitStringInputWithScale() -> Result<(), Error> {
    assert_submits(
        arr!["input" => "string", "scale" => 3],
        "1.234",
        1.234,
        "1.234",
    )
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    set_up();
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    set_up();
    base::test_pass_multipart_false_to_view(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    set_up();
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_translation_domain(&CASE)
}
