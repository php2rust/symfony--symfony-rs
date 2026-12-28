//! Port of Extension/Core/Type/NumberTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! `IntlTestHelper::requireFullIntl()` passes: the formatter has the full
//! locale data.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/NumberTypeTest.php

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::FormRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::number_type;

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::assert_exception;

const CASE: Case = Case::new(number_type::CLASS);

/// `setUp()`.
fn set_up() {
    Locale::set_default("de_DE");
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    set_up();
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `$form->createView()->vars[$name]`.
fn view_var(form: &FormRef, name: &str) -> Result<Value, Error> {
    Ok(form.create_view(None)?.var(name))
}

/// `$form->createView()->vars['attr'][$name]`.
fn attr(form: &FormRef, name: &str) -> Result<Option<Value>, Error> {
    Ok(match view_var(form, "attr")? {
        Value::Array(attr) => attr.get(&Key::from(name)).cloned(),
        _ => None,
    })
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
fn testDefaultFormatting() -> Result<(), Error> {
    assert_view_value(PhpArray::new(), Value::from("12345.67890"), "12345,679")
}

#[test]
fn testDefaultFormattingWithGrouping() -> Result<(), Error> {
    assert_view_value(
        arr!["grouping" => true],
        Value::from("12345.67890"),
        "12.345,679",
    )
}

#[test]
fn testDefaultFormattingWithScale() -> Result<(), Error> {
    assert_view_value(arr!["scale" => 2], Value::from("12345.67890"), "12345,68")
}

#[test]
fn testDefaultFormattingWithScaleFloat() -> Result<(), Error> {
    assert_view_value(arr!["scale" => 2], Value::Float(12345.67890), "12345,68")
}

#[test]
fn testDefaultFormattingWithScaleAndStringInput() -> Result<(), Error> {
    assert_view_value(
        arr!["scale" => 2, "input" => "string"],
        Value::from("12345.67890"),
        "12345,68",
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

#[test]
fn testDefaultFormattingWithRounding() -> Result<(), Error> {
    assert_view_value(
        arr!["scale" => 0, "rounding_mode" => i64::from(NumberFormatter::ROUND_UP)],
        Value::from("12345.54321"),
        "12346",
    )
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    set_up();
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from("10"), Value::Float(10.0));
    let form = create(arr!["empty_data" => empty_data.clone()])?;
    form.submit(Value::Null, true)?;

    assert_identical(&empty_data, &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNullWithEmptyDataSetToNull() -> Result<(), Error> {
    let form = create(arr!["empty_data" => Value::Null])?;
    form.submit(Value::Null, true)?;

    assert!(form.is_submitted());
    assert!(form.is_synchronized());
    assert!(form.is_valid()?);
    assert_identical(&Value::from(""), &form.get_view_data()?);
    assert_identical(&Value::Null, &form.get_norm_data()?);
    assert_identical(&Value::Null, &form.get_data()?);
    Ok(())
}

/// `submit('1,234')`, then the data, norm data and view data.
#[track_caller]
fn assert_submits(options: PhpArray, data: &Value, norm: &Value, view: &str) -> Result<(), Error> {
    let form = create(options)?;
    form.submit(Value::from("1,234"), true)?;

    assert_identical(data, &form.get_data()?);
    assert_identical(norm, &form.get_norm_data()?);
    assert_identical(&Value::from(view), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitNumericInput() -> Result<(), Error> {
    assert_submits(
        arr!["input" => "number"],
        &Value::Float(1.234),
        &Value::Float(1.234),
        "1,234",
    )
}

#[test]
fn testSubmitNumericInputWithScale() -> Result<(), Error> {
    assert_submits(
        arr!["input" => "number", "scale" => 2],
        &Value::Float(1.23),
        &Value::Float(1.23),
        "1,23",
    )
}

#[test]
fn testSubmitStringInput() -> Result<(), Error> {
    assert_submits(
        arr!["input" => "string"],
        &Value::from("1.234"),
        &Value::Float(1.234),
        "1,234",
    )
}

#[test]
fn testSubmitStringInputWithScale() -> Result<(), Error> {
    assert_submits(
        arr!["input" => "string", "scale" => 2],
        &Value::from("1.23"),
        &Value::Float(1.23),
        "1,23",
    )
}

#[test]
fn testIgnoresDefaultLocaleToRenderHtml5NumberWidgets() -> Result<(), Error> {
    let form = create(arr![
        "scale" => 2,
        "rounding_mode" => i64::from(NumberFormatter::ROUND_UP),
        "html5" => true,
    ])?;
    form.set_data(Value::Float(12345.54321))?;

    assert_identical(&Value::from("12345.55"), &view_var(&form, "value")?);
    assert_identical(&Value::from("12345.55"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testGroupingNotAllowedWithHtml5Widget() {
    assert_exception(
        "Symfony\\Component\\Form\\Exception\\LogicException",
        create(arr!["grouping" => true, "html5" => true]).map(drop),
    );
}

/// `createView()->vars['attr']['inputmode']` with `setData(12345.54321)`.
fn inputmode(options: PhpArray) -> Result<Option<Value>, Error> {
    let form = create(options)?;
    form.set_data(Value::Float(12345.54321))?;
    attr(&form, "inputmode")
}

#[test]
fn testNumericInputmode() -> Result<(), Error> {
    let mode = inputmode(arr!["scale" => 0, "html5" => false])?;
    assert_identical(&Value::from("numeric"), &mode.unwrap_or_default());
    Ok(())
}

#[test]
fn testDecimalInputmode() -> Result<(), Error> {
    let mode = inputmode(arr!["scale" => 2, "html5" => false])?;
    assert_identical(&Value::from("decimal"), &mode.unwrap_or_default());
    Ok(())
}

#[test]
fn testNoInputmodeWithHtml5Widget() -> Result<(), Error> {
    assert!(inputmode(arr!["html5" => true])?.is_none());
    Ok(())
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
