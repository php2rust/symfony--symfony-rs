//! Port of Extension/Core/Type/BirthdayTypeTest.php: its own tests, and
//! the tests it inherits from `DateTypeTest` run with `BirthdayType`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/BirthdayTypeTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::FormViewRef;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::birthday_type;

use super::base_type_test_case::{self as base, assert_identical, var};
use super::date_type_test::{self as date, with_tested};
use super::date_types_common::assert_invalid_options;

/// `$this->factory->create(static::TESTED_TYPE, null, $options)`.
fn create(options: PhpArray) -> Result<php2rs_rustfony_form::FormRef, Error> {
    base::factory().create(birthday_type::CLASS, Value::Null, options)
}

/// `$formView->vars['attr'][$name]`.
fn attr(view: &FormViewRef, name: &str) -> Option<Value> {
    match var(view, "attr") {
        Value::Array(attr) => attr.get(&Key::from(name)).cloned(),
        _ => None,
    }
}

#[test]
fn testSetInvalidYearsOption() {
    assert_invalid_options(
        None,
        create(arr!["years" => "bad value", "widget" => "choice"]),
    );
}

#[test]
fn testWidgetSingleTextHasDefaultAttrMinMax() -> Result<(), Error> {
    let form = create(arr!["widget" => "single_text"])?;
    let form_view = form.create_view(None)?;
    let options = form.get_config().get_options();
    let years: Vec<i64> = match options.get(&Key::from("years")) {
        Some(Value::Array(years)) => years
            .values()
            .map(php2rs_compatibility_tools::value::ops::to_int)
            .collect(),
        _ => Vec::new(),
    };
    let expected_min = format!("{}-01-01", years.iter().min().copied().unwrap_or(0));
    let expected_max = format!("{}-12-31", years.iter().max().copied().unwrap_or(0));
    assert_identical(
        &Value::from(expected_min),
        &attr(&form_view, "min").unwrap(),
    );
    assert_identical(
        &Value::from(expected_max),
        &attr(&form_view, "max").unwrap(),
    );
    Ok(())
}

#[test]
fn testWidgetSingleTextDoesntRemoveUserAttr() -> Result<(), Error> {
    let now = DateTimeImmutable::now();
    let expected_min = now.modify("10 years ago").unwrap().format("Y-m-d");
    let expected_max = now.modify("1 years ago").unwrap().format("Y-m-d");
    let form = create(arr![
        "widget" => "single_text",
        "attr" => arr!["min" => expected_min.as_str(), "max" => expected_max.as_str()],
    ])?;
    let form_view = form.create_view(None)?;
    assert_identical(
        &Value::from(expected_min),
        &attr(&form_view, "min").unwrap(),
    );
    assert_identical(
        &Value::from(expected_max),
        &attr(&form_view, "max").unwrap(),
    );
    Ok(())
}

#[test]
fn testWidgetChoiceDoesNotSetMinMaxAttr() -> Result<(), Error> {
    let form = create(arr!["widget" => "choice"])?;
    let form_view = form.create_view(None)?;
    assert!(attr(&form_view, "min").is_none());
    assert!(attr(&form_view, "max").is_none());
    Ok(())
}

// The tests inherited from `DateTypeTest`.

#[test]
fn testInvalidWidgetOption() {
    with_tested(birthday_type::CLASS, date::testInvalidWidgetOption);
}

#[test]
fn testInvalidInputOption() {
    with_tested(birthday_type::CLASS, date::testInvalidInputOption);
}

#[test]
fn testSubmitFromSingleTextDateTimeWithDefaultFormat() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextDateTimeWithDefaultFormat,
    )
}

#[test]
fn testSubmitFromSingleTextDateTimeBeforeTheGregorianCutover() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextDateTimeBeforeTheGregorianCutover,
    )
}

#[test]
fn testSubmitFromSingleTextDateTimeWithCustomFormat() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextDateTimeWithCustomFormat,
    )
}

#[test]
fn testSubmitFromSingleTextDateTime() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromSingleTextDateTime)
}

#[test]
fn testSubmitFromSingleTextDatePoint() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextDatePoint,
    )
}

#[test]
fn testSubmitFromSingleTextDateTimeImmutable() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextDateTimeImmutable,
    )
}

#[test]
fn testSubmitFromSingleTextString() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromSingleTextString)
}

#[test]
fn testSubmitFromSingleTextTimestamp() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromSingleTextTimestamp,
    )
}

#[test]
fn testSubmitFromSingleTextRaw() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromSingleTextRaw)
}

#[test]
fn testArrayDateWithZeroFieldsIsRejected() {
    with_tested(
        birthday_type::CLASS,
        date::testArrayDateWithZeroFieldsIsRejected,
    );
}

#[test]
fn testYearsBelow101() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testYearsBelow101)
}

#[test]
fn testSubmitFromText() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromText)
}

#[test]
fn testSubmitFromChoice() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromChoice)
}

#[test]
fn testSubmitFromChoiceEmpty() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitFromChoiceEmpty)
}

#[test]
fn testSubmitFromInputDateTimeDifferentPattern() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromInputDateTimeDifferentPattern,
    )
}

#[test]
fn testSubmitFromInputStringDifferentPattern() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromInputStringDifferentPattern,
    )
}

#[test]
fn testSubmitFromInputTimestampDifferentPattern() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromInputTimestampDifferentPattern,
    )
}

#[test]
fn testSubmitFromInputRawDifferentPattern() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitFromInputRawDifferentPattern,
    )
}

#[test]
fn testDatePatternWithFormatOption() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testDatePatternWithFormatOption)
}

#[test]
fn testThrowExceptionIfFormatIsNoPattern() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfFormatIsNoPattern,
    );
}

#[test]
fn testThrowExceptionIfFormatDoesNotContainYearMonthAndDay() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfFormatDoesNotContainYearMonthAndDay,
    );
}

#[test]
fn testThrowExceptionIfFormatMissesYearMonthAndDayWithSingleTextWidget() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfFormatMissesYearMonthAndDayWithSingleTextWidget,
    );
}

#[test]
fn testThrowExceptionIfFormatIsNoConstant() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfFormatIsNoConstant,
    );
}

#[test]
fn testThrowExceptionIfFormatIsInvalid() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfFormatIsInvalid,
    );
}

#[test]
fn testThrowExceptionIfYearsIsInvalid() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfYearsIsInvalid,
    );
}

#[test]
fn testThrowExceptionIfMonthsIsInvalid() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfMonthsIsInvalid,
    );
}

#[test]
fn testThrowExceptionIfDaysIsInvalid() {
    with_tested(
        birthday_type::CLASS,
        date::testThrowExceptionIfDaysIsInvalid,
    );
}

#[test]
fn testSetDataWithNegativeTimezoneOffsetStringInput() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSetDataWithNegativeTimezoneOffsetStringInput,
    )
}

#[test]
fn testSetDataWithNegativeTimezoneOffsetDateTimeInput() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSetDataWithNegativeTimezoneOffsetDateTimeInput,
    )
}

#[test]
fn testYearsOption() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testYearsOption)
}

#[test]
fn testMonthsOption() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testMonthsOption)
}

#[test]
fn testMonthsOptionShortFormat() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testMonthsOptionShortFormat)
}

#[test]
fn testMonthsOptionLongFormat() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testMonthsOptionLongFormat)
}

#[test]
fn testMonthsOptionLongFormatWithDifferentTimezone() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testMonthsOptionLongFormatWithDifferentTimezone,
    )
}

#[test]
fn testIsDayWithinRangeReturnsTrueIfWithin() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testIsDayWithinRangeReturnsTrueIfWithin,
    )
}

#[test]
fn testIsSynchronizedReturnsTrueIfChoiceAndCompletelyEmpty() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testIsSynchronizedReturnsTrueIfChoiceAndCompletelyEmpty,
    )
}

#[test]
fn testIsSynchronizedReturnsTrueIfChoiceAndCompletelyFilled() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testIsSynchronizedReturnsTrueIfChoiceAndCompletelyFilled,
    )
}

#[test]
fn testIsSynchronizedReturnsFalseIfChoiceAndDayEmpty() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testIsSynchronizedReturnsFalseIfChoiceAndDayEmpty,
    )
}

#[test]
fn testPassDatePatternToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassDatePatternToView)
}

#[test]
fn testPassDatePatternToViewDifferentFormat() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassDatePatternToViewDifferentFormat,
    )
}

#[test]
fn testPassDatePatternToViewDifferentPattern() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassDatePatternToViewDifferentPattern,
    )
}

#[test]
fn testPassDatePatternToViewDifferentPatternWithSeparators() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassDatePatternToViewDifferentPatternWithSeparators,
    )
}

#[test]
fn testDontPassDatePatternIfText() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testDontPassDatePatternIfText)
}

#[test]
fn testDatePatternFormatWithQuotedStrings() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDatePatternFormatWithQuotedStrings,
    )
}

#[test]
fn testPassWidgetToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassWidgetToView)
}

#[test]
fn testInitializeWithDateTime() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testInitializeWithDateTime)
}

#[test]
fn testSingleTextWidgetShouldUseTheRightInputType() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSingleTextWidgetShouldUseTheRightInputType,
    )
}

#[test]
fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassDefaultPlaceholderToViewIfNotRequired,
    )
}

#[test]
fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassNoPlaceholderToViewIfRequired,
    )
}

#[test]
fn testPassPlaceholderAsString() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassPlaceholderAsString)
}

#[test]
fn testPassPlaceholderAsArray() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassPlaceholderAsArray)
}

#[test]
fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired,
    )
}

#[test]
fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassPlaceholderAsPartialArrayAddNullIfRequired,
    )
}

#[test]
fn testPassHtml5TypeIfSingleTextAndHtml5Format() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassHtml5TypeIfSingleTextAndHtml5Format,
    )
}

#[test]
fn testDontPassHtml5TypeIfHtml5NotAllowed() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDontPassHtml5TypeIfHtml5NotAllowed,
    )
}

#[test]
fn testDontPassHtml5TypeIfNotHtml5Format() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDontPassHtml5TypeIfNotHtml5Format,
    )
}

#[test]
fn testDontPassHtml5TypeIfNotSingleText() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDontPassHtml5TypeIfNotSingleText,
    )
}

#[test]
fn testYearErrorsBubbleUp() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testYearErrorsBubbleUp)
}

#[test]
fn testMonthErrorsBubbleUp() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testMonthErrorsBubbleUp)
}

#[test]
fn testDayErrorsBubbleUp() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testDayErrorsBubbleUp)
}

#[test]
fn testYears() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testYears)
}

#[test]
fn testPassDefaultChoiceTranslationDomain() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassDefaultChoiceTranslationDomain,
    )
}

#[test]
fn testPassChoiceTranslationDomainAsString() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassChoiceTranslationDomainAsString,
    )
}

#[test]
fn testPassChoiceTranslationDomainAsArray() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassChoiceTranslationDomainAsArray,
    )
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitNull)
}

#[test]
fn testSubmitNullWithSingleText() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitNullWithSingleText)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitNullUsesDefaultEmptyData,
    )
}

#[test]
fn testSubmitNullUsesDateEmptyData() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testSubmitNullUsesDateEmptyData)
}

#[test]
fn testSubmitStringWithCustomInputFormat() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitStringWithCustomInputFormat,
    )
}

#[test]
fn testDateTimeInputTimezoneNotMatchingModelTimezone() {
    with_tested(
        birthday_type::CLASS,
        date::testDateTimeInputTimezoneNotMatchingModelTimezone,
    );
}

#[test]
fn testDateTimeImmutableInputTimezoneNotMatchingModelTimezone() {
    with_tested(
        birthday_type::CLASS,
        date::testDateTimeImmutableInputTimezoneNotMatchingModelTimezone,
    );
}

#[test]
fn testSubmitWithCustomCalendarOption() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSubmitWithCustomCalendarOption,
    )
}

#[test]
fn testSetDataWithCustomCalendarOption() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testSetDataWithCustomCalendarOption,
    )
}

#[test]
fn testPassLabelsAsArray() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassLabelsAsArray)
}

#[test]
fn testPassLabelsAsPartialArray() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassLabelsAsPartialArray)
}

#[test]
fn testUtcEquivalentTimezoneIsAccepted() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testUtcEquivalentTimezoneIsAccepted,
    )
}

#[test]
fn testZeroOffsetRegionalTimezoneIsRejected() {
    with_tested(
        birthday_type::CLASS,
        date::testZeroOffsetRegionalTimezoneIsRejected,
    );
}

#[test]
fn testPassDisabledAsOption() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassDisabledAsOption)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassIdAndNameToView)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassIdAndNameToViewWithParent,
    )
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassIdAndNameToViewWithGrandParent,
    )
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassTranslationDomainToView)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testInheritTranslationDomainFromParent,
    )
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPreferOwnTranslationDomain)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testDefaultTranslationDomain)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassLabelTranslationParametersToView,
    )
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPassAttrTranslationParametersToView,
    )
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testInheritLabelTranslationParametersFromParent,
    )
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testInheritAttrTranslationParametersFromParent,
    )
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPreferOwnLabelTranslationParameters,
    )
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testPreferOwnAttrTranslationParameters,
    )
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDefaultLabelTranslationParameters,
    )
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    with_tested(
        birthday_type::CLASS,
        date::testDefaultAttrTranslationParameters,
    )
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassLabelToView)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    with_tested(birthday_type::CLASS, date::testPassMultipartFalseToView)
}
