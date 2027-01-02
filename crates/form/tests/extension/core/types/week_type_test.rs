//! Port of Extension/Core/Type/WeekTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/WeekTypeTest.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::week_type;
use php2rs_rustfony_form::form_interface::form_of;
use php2rs_rustfony_form::{Callable, FormRef, FormViewRef};
use rstest::rstest;

use super::base_type_test_case::{self as base, Case, assert_identical, child, var};
use super::date_types_common::{error_bubbles_up, has_var};
use crate::common::assert_equals;

const CASE: Case = Case::new(week_type::CLASS);

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, Value::Null, options)
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)->createView()`.
fn view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(options)?.create_view(None)
}

/// `['year' => null, 'week' => null]`.
fn nulls() -> Value {
    Value::from(arr!["year" => Value::Null, "week" => Value::Null])
}

#[test]
fn testSubmitArray() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice", "input" => "array"])?;

    form.submit(Value::from(arr!["year" => "2019", "week" => "1"]), true)?;

    assert_identical(
        &Value::from(arr!["year" => 2019, "week" => 1]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitString() -> Result<(), Error> {
    let form = create(arr!["years" => list![2019], "input" => "string", "widget" => "choice"])?;

    form.submit(Value::from(arr!["year" => "2019", "week" => "1"]), true)?;

    assert_equals(&Value::from("2019-W01"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitStringSingleText() -> Result<(), Error> {
    let form = create(arr![
        "years" => list![2019],
        "input" => "string",
        "widget" => "single_text",
    ])?;

    form.submit(Value::from("2019-W01"), true)?;

    assert_equals(&Value::from("2019-W01"), &form.get_data()?);
    Ok(())
}

/// The placeholders of the year and week fields.
fn placeholders(options: PhpArray) -> Result<[Value; 2], Error> {
    let view = view(options)?;
    Ok(["year", "week"].map(|name| var(&child(&view, name), "placeholder")))
}

#[test]
fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    let [year, week] = placeholders(arr!["required" => false, "widget" => "choice"])?;

    assert_identical(&Value::from(""), &year);
    assert_identical(&Value::from(""), &week);
    Ok(())
}

#[test]
fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    let [year, week] = placeholders(arr!["required" => true, "widget" => "choice"])?;

    assert!(year.is_null());
    assert!(week.is_null());
    Ok(())
}

#[test]
fn testPassPlaceholderAsString() -> Result<(), Error> {
    let [year, week] = placeholders(arr!["placeholder" => "Empty", "widget" => "choice"])?;

    assert_identical(&Value::from("Empty"), &year);
    assert_identical(&Value::from("Empty"), &week);
    Ok(())
}

#[test]
fn testPassPlaceholderAsArray() -> Result<(), Error> {
    let [year, week] = placeholders(arr![
        "placeholder" => arr!["year" => "Empty year", "week" => "Empty week"],
        "widget" => "choice",
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert_identical(&Value::from("Empty week"), &week);
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    let [year, week] = placeholders(arr![
        "required" => false,
        "placeholder" => arr!["year" => "Empty year"],
        "widget" => "choice",
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert_identical(&Value::from(""), &week);
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    let [year, week] = placeholders(arr![
        "required" => true,
        "placeholder" => arr!["year" => "Empty year"],
        "widget" => "choice",
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert!(week.is_null());
    Ok(())
}

#[test]
fn testPassHtml5TypeIfSingleTextAndHtml5Format() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_identical(&Value::from("week"), &var(&view, "type"));
    Ok(())
}

#[test]
fn testDontPassHtml5TypeIfHtml5NotAllowed() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text", "html5" => false])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

#[test]
fn testDontPassHtml5TypeIfNotSingleText() -> Result<(), Error> {
    let view = view(arr!["widget" => "text"])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

#[test]
fn testYearTypeChoiceErrorsBubbleUp() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice"])?;

    error_bubbles_up(&form, "year")
}

#[test]
fn testWeekTypeChoiceErrorsBubbleUp() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice"])?;

    error_bubbles_up(&form, "week")
}

/// `$view[$name]->vars['choice_translation_domain']` of the year and week
/// fields.
fn choice_translation_domains(options: PhpArray) -> Result<[Value; 2], Error> {
    let view = view(options)?;
    Ok(["year", "week"].map(|name| var(&child(&view, name), "choice_translation_domain")))
}

#[test]
fn testPassDefaultChoiceTranslationDomain() -> Result<(), Error> {
    let [year, week] = choice_translation_domains(arr!["widget" => "choice"])?;

    assert_identical(&Value::Bool(false), &year);
    assert_identical(&Value::Bool(false), &week);
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsString() -> Result<(), Error> {
    let [year, week] = choice_translation_domains(arr![
        "choice_translation_domain" => "messages",
        "widget" => "choice",
    ])?;

    assert_identical(&Value::from("messages"), &year);
    assert_identical(&Value::from("messages"), &week);
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsArray() -> Result<(), Error> {
    let [year, week] = choice_translation_domains(arr![
        "choice_translation_domain" => arr!["year" => "foo", "week" => "test"],
        "widget" => "choice",
    ])?;

    assert_identical(&Value::from("foo"), &year);
    assert_identical(&Value::from("test"), &week);
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice"])?;
    form.submit(Value::Null, true)?;

    assert_identical(&nulls(), &form.get_data()?);
    assert_identical(&nulls(), &form.get_norm_data()?);
    assert_identical(&nulls(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitFromChoiceEmpty() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice", "required" => false])?;

    form.submit(Value::from(arr!["year" => "", "week" => ""]), true)?;

    assert_identical(&nulls(), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitNullWithText() -> Result<(), Error> {
    let form = create(arr!["widget" => "text"])?;
    form.submit(Value::Null, true)?;

    assert_identical(&nulls(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitNullWithSingleText() -> Result<(), Error> {
    let form = create(arr!["widget" => "single_text", "input" => "string"])?;
    form.submit(Value::Null, true)?;

    assert!(form.is_synchronized());
    assert!(form.get_data()?.is_null());
    assert_identical(&nulls(), &form.get_norm_data()?);
    assert!(form.get_view_data()?.is_null());
    Ok(())
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let form = create(arr!["empty_data" => PhpArray::new(), "widget" => "choice"])?;
    form.submit(Value::Null, true)?;

    assert_identical(&nulls(), &form.get_data()?);
    Ok(())
}

/// `provideEmptyData()`.
fn provide_empty_data() -> [(&'static str, &'static str, Value, Value); 4] {
    let lazy_empty_data = Callable::new(|arguments| {
        let year = arguments
            .first()
            .and_then(form_of)
            .map(|form| form.get_config().get_option("years", Value::Null))
            .as_ref()
            .and_then(Value::as_array)
            .and_then(|years| years.get(&0.into()).cloned())
            .unwrap_or_default();
        Ok(Value::from(
            arr!["year" => year.to_php_string().unwrap_or_default(), "week" => "1"],
        ))
    })
    .to_value();
    [
        (
            "Compound text field with lazy empty data",
            "text",
            lazy_empty_data.clone(),
            Value::from(arr!["year" => 2019, "week" => 1]),
        ),
        (
            "Compound choice field with lazy empty data",
            "choice",
            lazy_empty_data,
            Value::from(arr!["year" => 2019, "week" => 1]),
        ),
        (
            "Compound text field",
            "text",
            Value::from(arr!["year" => "2019", "week" => "1"]),
            Value::from(arr!["year" => 2019, "week" => 1]),
        ),
        (
            "Compound choice field",
            "choice",
            Value::from(arr!["year" => "2019", "week" => "1"]),
            Value::from(arr!["year" => 2019, "week" => 1]),
        ),
    ]
}

#[test]
fn testSubmitNullUsesDateEmptyDataString() -> Result<(), Error> {
    for (name, widget, empty_data, expected_data) in provide_empty_data() {
        let form =
            create(arr!["widget" => widget, "years" => list![2019], "empty_data" => empty_data])?;
        form.submit(Value::Null, true)?;

        assert!(expected_data.identical(&form.get_data()?), "{name}");
    }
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

#[rstest]
fn testSubmitArrayWithNonexistentWeek(
    #[values("choice", "text")] widget: &str,
) -> Result<(), Error> {
    let form = create(arr!["years" => list![2021], "widget" => widget, "input" => "array"])?;

    // 2021 has 52 ISO weeks
    form.submit(Value::from(arr!["year" => "2021", "week" => "53"]), true)?;

    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    assert_eq!(1, form.get_errors(false, true)?.count());
    Ok(())
}

#[test]
fn testSubmitArrayWithWeekZeroAndTextWidget() -> Result<(), Error> {
    let form = create(arr!["years" => list![2021], "widget" => "text", "input" => "array"])?;

    form.submit(Value::from(arr!["year" => "2021", "week" => "0"]), true)?;

    assert!(!form.is_synchronized());
    assert!(form.get_data()?.is_null());
    Ok(())
}

#[rstest]
fn testSubmitArrayWithLastWeekOfLongYear(
    #[values("choice", "text")] widget: &str,
) -> Result<(), Error> {
    let form = create(arr!["years" => list![2020], "widget" => widget, "input" => "array"])?;

    form.submit(Value::from(arr!["year" => "2020", "week" => "53"]), true)?;

    assert!(form.is_synchronized());
    assert_identical(
        &Value::from(arr!["year" => 2020, "week" => 53]),
        &form.get_data()?,
    );
    Ok(())
}

#[rstest]
fn testSubmitArrayWithYearOnly(#[values("choice", "text")] widget: &str) -> Result<(), Error> {
    let form = create(arr![
        "years" => list![2021],
        "widget" => widget,
        "input" => "array",
        "required" => false,
    ])?;

    form.submit(Value::from(arr!["year" => "2021", "week" => ""]), true)?;

    assert!(form.is_synchronized());
    assert_identical(
        &Value::from(arr!["year" => 2021, "week" => Value::Null]),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitArrayKeepsOtherKeysOfTheInitialData() -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        Value::from(arr!["year" => 2020, "week" => 5, "label" => "sprint"]),
        arr!["years" => list![2020], "widget" => "text", "input" => "array"],
    )?;

    form.submit(Value::from(arr!["year" => "2020", "week" => "6"]), true)?;

    assert!(form.is_synchronized());
    assert_identical(
        &Value::from(arr!["year" => 2020, "week" => 6, "label" => "sprint"]),
        &form.get_data()?,
    );
    Ok(())
}

#[rstest]
#[case::array("array", Value::from(arr!["year" => 2026, "week" => 52]), nulls())]
#[case::string("string", Value::from("2026-W52"), Value::Null)]
fn testSubmitEmptySingleTextClearsTheWeek(
    #[case] input: &str,
    #[case] data: Value,
    #[case] expected: Value,
) -> Result<(), Error> {
    let form = base::factory().create(
        CASE.tested_type,
        data,
        arr!["widget" => "single_text", "input" => input, "required" => false],
    )?;
    form.submit(Value::from(""), true)?;

    assert!(form.is_synchronized());
    assert_identical(&expected, &form.get_data()?);
    assert!(form.get_view_data()?.is_null());
    Ok(())
}
