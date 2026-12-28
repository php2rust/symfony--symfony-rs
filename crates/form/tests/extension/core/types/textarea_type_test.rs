//! Port of Extension/Core/Type/TextareaTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/TextareaTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::CallbackTransformer;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::textarea_type;
use php2rs_rustfony_form::form_interface::FormRef;

use super::base_type_test_case::{self as base, Case, assert_identical};

const CASE: Case = Case::new(textarea_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// Submits `$submitted` to a new textarea and checks its data.
fn assert_submitted(options: PhpArray, submitted: &str, expected: &str) -> Result<(), Error> {
    let form = create(options)?;
    form.submit(Value::from(submitted), true)?;

    assert_identical(&Value::from(expected), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNormalizeCrlf() -> Result<(), Error> {
    assert_submitted(
        PhpArray::new(),
        "Line 1\r\nLine 2\r\nLine 3",
        "Line 1\nLine 2\nLine 3",
    )
}

#[test]
fn testSubmitNormalizeCr() -> Result<(), Error> {
    assert_submitted(
        PhpArray::new(),
        "Line 1\rLine 2\rLine 3",
        "Line 1\nLine 2\nLine 3",
    )
}

#[test]
fn testSubmitNormalizeMixedNewlines() -> Result<(), Error> {
    assert_submitted(
        PhpArray::new(),
        "Line 1\r\nLine 2\rLine 3\nLine 4",
        "Line 1\nLine 2\nLine 3\nLine 4",
    )
}

#[test]
fn testSubmitPreserveLf() -> Result<(), Error> {
    assert_submitted(
        PhpArray::new(),
        "Line 1\nLine 2\nLine 3",
        "Line 1\nLine 2\nLine 3",
    )
}

#[test]
fn testSubmitSingleLine() -> Result<(), Error> {
    assert_submitted(PhpArray::new(), "Single line text", "Single line text")
}

#[test]
fn testBuildViewDoesNotHavePattern() -> Result<(), Error> {
    let form = create(PhpArray::new())?;
    let view = form.create_view(None)?;

    assert_identical(&Value::Null, &view.var("pattern"));
    let attr = match view.var("attr") {
        Value::Array(attr) => attr,
        _ => PhpArray::new(),
    };
    assert!(!attr.contains_key(&Key::from("pattern")));
    Ok(())
}

#[test]
fn testWithTrimDisabled() -> Result<(), Error> {
    assert_submitted(
        arr!["trim" => false],
        "  Line 1\r\nLine 2  ",
        "  Line 1\nLine 2  ",
    )
}

#[test]
fn testWithTrimEnabled() -> Result<(), Error> {
    assert_submitted(
        arr!["trim" => true],
        "  Line 1\r\nLine 2  ",
        "Line 1\nLine 2",
    )
}

/// `str_replace($search, $replace, $value)` for a `?string`.
fn replace(
    search: &'static str,
    replace: &'static str,
) -> impl Fn(&Value) -> Result<Value, Error> + Send + Sync + 'static {
    move |value| {
        Ok(match value {
            Value::String(value) => Value::from(value.to_string_lossy().replace(search, replace)),
            _ => Value::Null,
        })
    }
}

#[test]
fn testCustomViewTransformerTakesPrecedence() -> Result<(), Error> {
    let builder = base::factory().create_builder(CASE.tested_type, Value::Null, PhpArray::new())?;
    builder.add_view_transformer(
        Arc::new(CallbackTransformer::new(
            replace(";", "\r\n"),
            replace("\r\n", ";"),
        )),
        false,
    )?;
    let form = builder.get_form()?;
    form.set_data(Value::from("foo;bar"))?;

    assert_identical(&Value::from("foo\r\nbar"), &form.get_view_data()?);

    form.submit(Value::from("bar\r\nbaz"), true)?;

    assert_identical(&Value::from("bar;baz"), &form.get_data()?);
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

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("empty"), Value::Null)
}
