//! Port of Extension/Core/Type/DateIntervalTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/DateIntervalTypeTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::date_interval_type;
use php2rs_rustfony_form::form_error::FormError;
use php2rs_rustfony_form::form_interface::form_object;
use php2rs_rustfony_form::{Callable, FormRef, php};

use super::base_type_test_case::{
    self as base, Case, assert_date_interval_equals, assert_identical, child, var,
};

const CASE: Case = Case::new(date_interval_type::CLASS);

/// `new \DateInterval($duration)`.
fn interval(duration: &str) -> Result<DateInterval, Error> {
    php::new_date_interval(duration.as_bytes())
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, data, options)
}

#[test]
fn testSubmitDateInterval() -> Result<(), Error> {
    let form = create(Value::Null, arr!["input" => "dateinterval"])?;

    form.submit(
        Value::Array(arr!["years" => "7", "months" => "6", "days" => "5"]),
        true,
    )?;

    assert_date_interval_equals(&interval("P7Y6M5D")?, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitString() -> Result<(), Error> {
    let form = create(Value::Null, arr!["input" => "string"])?;

    form.submit(
        Value::Array(arr!["years" => "7", "months" => "6", "days" => "5"]),
        true,
    )?;

    assert_identical(&Value::from("P7Y6M5D"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitArray() -> Result<(), Error> {
    let form = create(Value::Null, arr!["input" => "array"])?;

    let input = Value::Array(arr!["years" => "7", "months" => "6", "days" => "5"]);

    form.submit(input.clone(), true)?;

    assert_identical(&input, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitWithoutMonths() -> Result<(), Error> {
    let interval = interval("P7Y5D")?;

    let form = create(
        Value::new_object(interval),
        arr!["input" => "dateinterval", "with_months" => false],
    )?;

    form.submit(
        Value::Array(arr!["years" => "7", "months" => "6", "days" => "5"]),
        true,
    )?;

    assert_date_interval_equals(&interval, &form.get_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitWithTime() -> Result<(), Error> {
    let interval = interval("P7Y6M5DT4H3M2S")?;
    let form = create(
        Value::new_object(interval),
        arr![
            "input" => "dateinterval",
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
        ],
    )?;

    form.submit(
        Value::Array(arr![
            "years" => "7",
            "months" => "6",
            "days" => "5",
            "hours" => "4",
            "minutes" => "3",
            "seconds" => "2",
        ]),
        true,
    )?;

    assert_date_interval_equals(&interval, &form.get_data()?);
    assert!(form.is_synchronized());
    Ok(())
}

#[test]
fn testSubmitWithWeeks() -> Result<(), Error> {
    let form = create(
        Value::new_object(interval("P0Y")?),
        arr![
            "input" => "dateinterval",
            "with_years" => false,
            "with_months" => false,
            "with_weeks" => true,
            "with_days" => false,
        ],
    )?;

    form.submit(Value::Array(arr!["weeks" => "30"]), true)?;

    assert_date_interval_equals(&interval("P30W")?, &form.get_data()?);
    Ok(())
}

/// The options of a field that has weeks only.
fn weeks_only(name: &str, value: &str) -> PhpArray {
    arr![
        name => value,
        "with_years" => false,
        "with_months" => false,
        "with_weeks" => true,
        "with_days" => false,
    ]
}

#[test]
fn testSubmitStringWithWeeks() -> Result<(), Error> {
    let form = create(Value::Null, weeks_only("input", "string"))?;

    form.submit(Value::Array(arr!["weeks" => "2"]), true)?;

    assert_identical(&Value::from("P2W"), &form.get_data()?);
    Ok(())
}

#[rstest::rstest]
#[case("P0W")]
#[case("P2W")]
fn testSingleTextWithWeeks(#[case] duration: &str) -> Result<(), Error> {
    let form = create(
        Value::new_object(interval(duration)?),
        weeks_only("widget", "single_text"),
    )?;

    assert_identical(&Value::from(duration), &form.get_view_data()?);

    form.submit(form.get_view_data()?, true)?;

    assert!(form.is_synchronized());
    assert_date_interval_equals(&interval(duration)?, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitWithInvert() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["input" => "dateinterval", "with_invert" => true],
    )?;

    form.submit(
        Value::Array(arr![
            "years" => "7",
            "months" => "6",
            "days" => "5",
            "invert" => true,
        ]),
        true,
    )?;

    let mut interval = interval("P7Y6M5D")?;
    interval.invert = true;

    assert_date_interval_equals(&interval, &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitArrayInteger() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["widget" => "integer", "with_invert" => true],
    )?;

    let years = Value::from("7");

    form.submit(
        Value::Array(arr![
            "years" => "7",
            "months" => "6",
            "days" => "5",
            "invert" => true,
        ]),
        true,
    )?;

    assert_identical(&years, &form.offset_get("years")?.get_data()?);
    assert_identical(&years, &form.offset_get("years")?.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringSingleText() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["input" => "string", "widget" => "single_text"],
    )?;

    let interval = Value::from("P7Y6M5D");

    form.submit(interval.clone(), true)?;

    assert_identical(&interval, &form.get_data()?);
    assert_identical(&interval, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringSingleTextWithSeconds() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "input" => "string",
            "widget" => "single_text",
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
        ],
    )?;

    let interval = Value::from("P7Y6M5DT4H3M2S");

    form.submit(interval.clone(), true)?;

    assert_identical(&interval, &form.get_data()?);
    assert_identical(&interval, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testInitializeWithDateInterval() -> Result<(), Error> {
    // Throws an exception if "data_class" option is not explicitly set
    // to null in the type
    create(Value::new_object(interval("P0Y")?), PhpArray::new())?;
    Ok(())
}

/// `$view[$part]->vars['placeholder']` of each part.
fn placeholders(options: PhpArray, parts: &[&str]) -> Result<Vec<Value>, Error> {
    let view = create(Value::Null, options)?.create_view(None)?;
    Ok(parts
        .iter()
        .map(|part| var(&child(&view, part), "placeholder"))
        .collect())
}

#[test]
fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    let placeholders = placeholders(
        arr!["required" => false, "with_seconds" => true],
        &["years", "months", "days", "seconds"],
    )?;

    for placeholder in &placeholders {
        assert_identical(&Value::from(""), placeholder);
    }
    Ok(())
}

#[test]
fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    let placeholders = placeholders(
        arr!["required" => true, "with_seconds" => true],
        &["years", "months", "days", "seconds"],
    )?;

    for placeholder in &placeholders {
        assert_identical(&Value::Null, placeholder);
    }
    Ok(())
}

#[test]
fn testPassPlaceholderAsString() -> Result<(), Error> {
    let placeholders = placeholders(
        arr!["placeholder" => "Empty", "with_seconds" => true],
        &["years", "months", "days", "seconds"],
    )?;

    for placeholder in &placeholders {
        assert_identical(&Value::from("Empty"), placeholder);
    }
    Ok(())
}

const ALL_PARTS: [&str; 6] = ["years", "months", "days", "hours", "minutes", "seconds"];

#[test]
fn testPassPlaceholderAsArray() -> Result<(), Error> {
    let placeholders = placeholders(
        arr![
            "placeholder" => Value::Array(arr![
                "years" => "Empty years",
                "months" => "Empty months",
                "days" => "Empty days",
                "hours" => "Empty hours",
                "minutes" => "Empty minutes",
                "seconds" => "Empty seconds",
            ]),
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
        ],
        &ALL_PARTS,
    )?;

    let expected = [
        "Empty years",
        "Empty months",
        "Empty days",
        "Empty hours",
        "Empty minutes",
        "Empty seconds",
    ];
    for (expected, placeholder) in expected.iter().zip(&placeholders) {
        assert_identical(&Value::from(*expected), placeholder);
    }
    Ok(())
}

/// The placeholders of `testPassPlaceholderAsPartialArray*()`.
fn partial_placeholders(required: bool) -> Result<Vec<Value>, Error> {
    placeholders(
        arr![
            "required" => required,
            "placeholder" => Value::Array(arr![
                "years" => "Empty years",
                "days" => "Empty days",
                "hours" => "Empty hours",
                "seconds" => "Empty seconds",
            ]),
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
        ],
        &ALL_PARTS,
    )
}

#[test]
fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    let placeholders = partial_placeholders(false)?;

    let expected = [
        Value::from("Empty years"),
        Value::from(""),
        Value::from("Empty days"),
        Value::from("Empty hours"),
        Value::from(""),
        Value::from("Empty seconds"),
    ];
    for (expected, placeholder) in expected.iter().zip(&placeholders) {
        assert_identical(expected, placeholder);
    }
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    let placeholders = partial_placeholders(true)?;

    let expected = [
        Value::from("Empty years"),
        Value::Null,
        Value::from("Empty days"),
        Value::from("Empty hours"),
        Value::Null,
        Value::from("Empty seconds"),
    ];
    for (expected, placeholder) in expected.iter().zip(&placeholders) {
        assert_identical(expected, placeholder);
    }
    Ok(())
}

#[test]
fn testDateTypeChoiceErrorsBubbleUp() -> Result<(), Error> {
    let error = FormError::message("Invalid!");
    let form = create(Value::Null, PhpArray::new())?;

    form.offset_get("years")?.add_error(Arc::clone(&error))?;

    assert_eq!(
        0,
        form.offset_get("years")?.get_errors(false, true)?.count()
    );
    let errors = form.get_errors(false, true)?;
    assert_eq!(1, errors.count());
    assert!(
        errors
            .offset_get(0)?
            .error()
            .is_some_and(|actual| Arc::ptr_eq(actual, &error))
    );
    Ok(())
}

#[test]
fn testTranslationsAreDisabledForChoiceWidget() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "widget" => "choice",
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
        ],
    )?;

    for part in ALL_PARTS {
        assert_identical(
            &Value::from(false),
            &form
                .get(part)?
                .get_config()
                .get_option("choice_translation_domain", Value::Null),
        );
    }
    Ok(())
}

#[test]
fn testInvertDoesNotInheritRequiredOption() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "input" => "dateinterval",
            "with_invert" => true,
            "required" => true,
        ],
    )?;

    assert_identical(
        &Value::from(false),
        &form
            .get("invert")?
            .get_config()
            .get_option("required", Value::Null),
    );
    Ok(())
}

#[test]
fn testCanChangeTimeFieldsLabels() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "required" => true,
            "with_invert" => true,
            "with_hours" => true,
            "with_minutes" => true,
            "with_seconds" => true,
            "labels" => Value::Array(arr![
                "invert" => "form.trans.invert",
                "years" => "form.trans.years",
                "months" => "form.trans.months",
                "days" => "form.trans.days",
                "hours" => "form.trans.hours",
                "minutes" => "form.trans.minutes",
                "seconds" => "form.trans.seconds",
            ]),
        ],
    )?;

    let view = form.create_view(None)?;
    for part in [
        "invert", "years", "months", "days", "hours", "minutes", "seconds",
    ] {
        assert_identical(
            &Value::from(format!("form.trans.{part}")),
            &var(&child(&view, part), "label"),
        );
    }
    Ok(())
}

#[test]
fn testInvertDefaultLabel() -> Result<(), Error> {
    let form = create(Value::Null, arr!["with_invert" => true])?;

    let view = form.create_view(None)?;
    assert_identical(
        &Value::from("Negative interval"),
        &var(&child(&view, "invert"), "label"),
    );

    let form = create(
        Value::Null,
        arr![
            "with_invert" => true,
            "labels" => Value::Array(arr!["invert" => Value::Null]),
        ],
    )?;

    let view = form.create_view(None)?;
    assert_identical(
        &Value::from("Negative interval"),
        &var(&child(&view, "invert"), "label"),
    );
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(
        &CASE,
        &Value::Null,
        &Value::Null,
        &Value::Array(arr!["years" => "", "months" => "", "days" => ""]),
    )
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::Array(PhpArray::new()), Value::Null);
    let form = create(Value::Null, arr!["empty_data" => empty_data])?;
    form.submit(Value::Null, true)?;

    // view transformer writes back empty strings in the view data
    assert_identical(
        &Value::Array(arr!["years" => "", "months" => "", "days" => ""]),
        &form.get_view_data()?,
    );
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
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

/// `provideEmptyData()`.
fn empty_data() -> [(&'static str, &'static str, Value); 4] {
    [
        ("Simple field", "single_text", Value::from("P6Y4M0D")),
        (
            "Compound text field",
            "text",
            Value::Array(arr!["years" => "06", "months" => "04", "days" => "00"]),
        ),
        (
            "Compound integer field",
            "integer",
            Value::Array(arr!["years" => "6", "months" => "4", "days" => "0"]),
        ),
        (
            "Compound choice field",
            "choice",
            Value::Array(arr!["years" => "6", "months" => "4", "days" => "0"]),
        ),
    ]
}

#[test]
fn testSubmitNullUsesDateEmptyData() -> Result<(), Error> {
    let expected_data = interval("P6Y4M")?;
    for (name, widget, empty_data) in empty_data() {
        let form = create(
            Value::Null,
            arr!["widget" => widget, "empty_data" => empty_data.clone()],
        )?;
        form.submit(Value::Null, true)?;

        assert!(empty_data.identical(&form.get_view_data()?), "{name}");
        assert_date_interval_equals(&expected_data, &form.get_norm_data()?);
        assert_date_interval_equals(&expected_data, &form.get_data()?);

        // The same data from a closure ("... lazy").
        let lazy = Callable::new(move |_| Ok(empty_data.clone()));
        let form = create(
            Value::Null,
            arr!["widget" => widget, "empty_data" => lazy.to_value()],
        )?;
        let empty_data = lazy.call(&[form_object(&form)])?;
        form.submit(Value::Null, true)?;

        assert!(empty_data.identical(&form.get_view_data()?), "{name} lazy");
        assert_date_interval_equals(&expected_data, &form.get_norm_data()?);
        assert_date_interval_equals(&expected_data, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testSubmitIntegersInALocaleWithOtherDigits() -> Result<(), Error> {
    Locale::set_default("ar@numbers=arab");

    let form = create(Value::Null, arr!["widget" => "integer"])?;
    form.submit(
        Value::Array(arr!["years" => "7", "months" => "6", "days" => "5"]),
        true,
    )?;

    assert!(form.is_synchronized());
    assert_date_interval_equals(&interval("P7Y6M5D")?, &form.get_data()?);
    assert_identical(
        &Value::from("7"),
        &var(&child(&form.create_view(None)?, "years"), "value"),
    );
    Locale::set_default("en");
    Ok(())
}
