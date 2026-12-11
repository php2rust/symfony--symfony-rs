//! Port of Extension/Core/Type/ColorTypeTest.php.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/ColorTypeTest.php

use std::sync::Arc;

use php_value::Value;
use symfony_form::FormError;
use symfony_form::exception::Error;
use symfony_form::extension::core::types::color_type;

use super::base_type_test_case::{self as base, Case};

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

#[test]
fn testValidationShouldFail() -> Result<(), Error> {
    for (expected_value_parameter_value, submitted_value, trim) in VALIDATION_SHOULD_FAIL {
        let form = base::factory().create(
            CASE.tested_type,
            Value::Null,
            arr!["html5" => true, "trim" => trim],
        )?;

        form.submit(Value::from(submitted_value), true)?;

        let expected_form_error = FormError::new(
            "This value is not a valid HTML5 color.",
            Some("This value is not a valid HTML5 color."),
            arr!["{{ value }}" => expected_value_parameter_value],
            None,
            Value::Null,
        );
        expected_form_error.set_origin(&form)?;

        let errors: Vec<_> = form
            .get_errors(false, true)?
            .iter()
            .filter_map(|item| item.error().map(Arc::clone))
            .collect();
        assert_eq!(1, errors.len(), "{submitted_value:?}");
        assert_eq!(*expected_form_error, *errors[0], "{submitted_value:?}");
    }
    Ok(())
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
