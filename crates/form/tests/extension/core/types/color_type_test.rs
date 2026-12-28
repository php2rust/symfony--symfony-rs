//! Port of Extension/Core/Type/ColorTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ColorTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::color_type;
use php2rs_rustfony_form::form_event::listener;
use php2rs_rustfony_form::{FormError, FormRef, form_events};

use super::base_type_test_case::{self as base, Case, assert_identical};
use crate::common::{assert_array_is_rejected, error_messages};

const CASE: Case = Case::new(color_type::CLASS);

/// `validationShouldPassProvider()`.
const VALIDATION_SHOULD_PASS: [(bool, Option<&str>); 12] = [
    (false, Some("foo")),
    (false, None),
    (false, Some("")),
    (false, Some(" ")),
    (true, Some("#000000")),
    (true, Some("#abcabc")),
    (true, Some("#BbBbBb")),
    (true, Some("#1Ee54d")),
    (true, Some(" #1Ee54d ")),
    (true, None),
    (true, Some("")),
    (true, Some(" ")),
];

/// `validationShouldFailProvider()`.
const VALIDATION_SHOULD_FAIL: [(&str, &str, bool); 5] = [
    ("foo", "foo", true),
    ("000000", "000000", true),
    ("#abcabg", "#abcabg", true),
    ("#12345", "#12345", true),
    (" #ffffff ", " #ffffff ", false),
];

fn submitted(value: Option<&str>) -> Value {
    value.map_or(Value::Null, Value::from)
}

#[test]
fn testValidationShouldPass() -> Result<(), Error> {
    for (html5, submitted_value) in VALIDATION_SHOULD_PASS {
        let form = base::factory().create(
            CASE.tested_type,
            Value::Null,
            arr!["html5" => html5, "trim" => true],
        )?;

        form.submit(submitted(submitted_value), true)?;

        assert_eq!(
            0,
            form.get_errors(false, true)?.count(),
            "{html5} {submitted_value:?}"
        );
    }
    Ok(())
}

/// The only error of the form says that `value` is not a color.
#[track_caller]
fn assert_not_a_color(value: &str, form: &FormRef) -> Result<(), Error> {
    let expected_form_error = FormError::new(
        "This value is not a valid HTML5 color.",
        Some("This value is not a valid HTML5 color."),
        arr!["{{ value }}" => value],
        None,
        Value::Null,
    );
    expected_form_error.set_origin(form)?;

    let errors: Vec<_> = form
        .get_errors(false, true)?
        .iter()
        .filter_map(|item| item.error().map(Arc::clone))
        .collect();
    assert_eq!(1, errors.len(), "{value:?}");
    assert_eq!(*expected_form_error, *errors[0], "{value:?}");
    Ok(())
}

#[test]
fn testValidationShouldFail() -> Result<(), Error> {
    for (expected_value_parameter_value, submitted_value, trim) in VALIDATION_SHOULD_FAIL {
        let form = base::factory().create(
            CASE.tested_type,
            Value::Null,
            arr!["html5" => true, "trim" => trim],
        )?;

        form.submit(Value::from(submitted_value), true)?;

        assert_not_a_color(expected_value_parameter_value, &form)?;
    }
    Ok(())
}

#[test]
fn testSubmitArrayWhenAllowed() -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        Value::Null,
        arr!["html5" => true, "allow_array_submission" => true],
    )?;

    form.submit(Value::from(list!["#000000"]), true)?;

    assert_array_is_rejected(&form);
    assert_eq!(vec!["Please select a valid color."], error_messages(&form)?);
    Ok(())
}

#[test]
fn testPreSubmitListenersCanTurnArraysIntoColors() -> Result<(), Error> {
    let builder = base::factory().create_builder(
        CASE.tested_type,
        Value::Null,
        arr!["html5" => true, "allow_array_submission" => true],
    )?;
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(|event| {
            let hex = match event.get_data() {
                Value::Array(data) => data.get(&Key::from("hex")).cloned(),
                _ => None,
            };
            event.set_data(hex.unwrap_or_default())
        }),
        0,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from(arr!["hex" => "#ff0000"]), true)?;

    assert!(form.is_synchronized());
    assert_identical(&Value::from("#ff0000"), &form.get_data()?);
    assert_eq!(0, form.get_errors(false, true)?.count());
    Ok(())
}

#[test]
fn testArraySetByPreSubmitListenersIsReportedWhenNotAllowed() -> Result<(), Error> {
    let builder =
        base::factory().create_builder(CASE.tested_type, Value::Null, arr!["html5" => true])?;
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(|event| event.set_data(Value::from(list!["#000000"]))),
        1,
    )?;
    let form = builder.get_form()?;

    form.submit(Value::from("#000000"), true)?;

    assert_not_a_color("array", &form)
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &Value::from(""))
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    base::test_submit_null_uses_default_empty_data(&CASE, Value::from("empty"), Value::Null)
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
