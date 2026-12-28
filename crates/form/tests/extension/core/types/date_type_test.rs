//! Port of Extension/Core/Type/DateTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/DateTypeTest.php

use std::cell::Cell;

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::{IntlCalendar, IntlDateFormatter};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::date_type;
use php2rs_rustfony_form::extension::core::types::intl_date_formatter_object::IntlCalendarObject;
use php2rs_rustfony_form::form_interface::form_of;
use php2rs_rustfony_form::{FormRef, FormViewRef};
use symfony_clock::DatePoint;

use super::base_type_test_case::{self as base, Case, assert_identical, child, var};
use super::date_types_common::{
    COMPOUND_WIDGETS, ZERO_OFFSET_REGIONAL_TIMEZONES, assert_invalid_options, assert_logic,
    assert_thrown, choice_view, choices, date_time_with_zone, error_bubbles_up, has_var,
    immutable_with_zone, timezone_mismatch, utc_equivalent_timezones,
};
use crate::common::assert_equals;
use crate::extension::core::data_transformer::date_time_test_case::{
    assert_date_equals, date, date_time, immutable, zone,
};

/// `getTestOptions()`.
fn test_options() -> PhpArray {
    arr!["widget" => "choice"]
}

thread_local! {
    /// `static::TESTED_TYPE`: `DateType`, or `BirthdayType` for the tests
    /// that `BirthdayTypeTest` inherits.
    static TESTED: Cell<&'static str> = const { Cell::new(date_type::CLASS) };
}

/// Runs `test` with `tested` as `static::TESTED_TYPE`.
pub fn with_tested<T>(tested: &'static str, test: impl FnOnce() -> T) -> T {
    TESTED.set(tested);
    test()
}

/// The test class: `static::TESTED_TYPE` and `getTestOptions()`.
fn case() -> Case {
    Case {
        tested_type: TESTED.get(),
        test_options,
    }
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(case().tested_type, data, options)
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)->createView()`.
fn view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(Value::Null, options)?.create_view(None)
}

/// `(new \DateTime($text))->format('U')`.
fn timestamp(text: &str) -> Value {
    Value::Int(date(text).get_timestamp())
}

#[test]
pub fn testInvalidWidgetOption() {
    assert_invalid_options(None, create(Value::Null, arr!["widget" => "fake_widget"]));
}

#[test]
pub fn testInvalidInputOption() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["input" => "fake_input", "widget" => "choice"],
        ),
    );
}

#[test]
pub fn testSubmitFromSingleTextDateTimeWithDefaultFormat() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "datetime",
        ],
    )?;

    form.submit(Value::from("2010-06-02"), true)?;

    assert_date_equals(&date_time("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from("2010-06-02"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextDateTimeBeforeTheGregorianCutover() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "datetime",
        ],
    )?;

    form.submit(Value::from("1582-01-01"), true)?;

    assert_date_equals(&date_time("1582-01-01 UTC"), &form.get_data()?);
    assert_identical(&Value::from("1582-01-01"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextDateTimeWithCustomFormat() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "datetime",
            "format" => "yyyy",
            "html5" => false,
        ],
    )?;

    form.submit(Value::from("2010"), true)?;

    assert_date_equals(&date_time("2010-01-01 UTC"), &form.get_data()?);
    assert_equals(&Value::from("2010"), &form.get_view_data()?);
    Ok(())
}

/// The options of the `de_DE` single text tests, with the input `input`.
fn de_single_text(input: &str) -> Result<FormRef, Error> {
    Locale::set_default("de_DE");

    create(
        Value::Null,
        arr![
            "format" => i64::from(IntlDateFormatter::MEDIUM),
            "html5" => false,
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => input,
        ],
    )
}

#[test]
pub fn testSubmitFromSingleTextDateTime() -> Result<(), Error> {
    let form = de_single_text("datetime")?;

    form.submit(Value::from("2.6.2010"), true)?;

    assert_date_equals(&date_time("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from("02.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextDatePoint() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "html5" => false,
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "date_point",
        ],
    )?;

    form.submit(Value::from("2010-06-02"), true)?;

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DatePoint>().is_some())
    );
    assert_equals(
        &Value::new_object(DatePoint::create_from_interface(&date("2010-06-02 UTC"))),
        &data,
    );
    assert_equals(&Value::from("2010-06-02"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextDateTimeImmutable() -> Result<(), Error> {
    let form = de_single_text("datetime_immutable")?;

    form.submit(Value::from("2.6.2010"), true)?;

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DateTimeImmutable>().is_some())
    );
    assert_date_equals(&immutable("2010-06-02 UTC"), &data);
    assert_equals(&Value::from("02.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextString() -> Result<(), Error> {
    let form = de_single_text("string")?;

    form.submit(Value::from("2.6.2010"), true)?;

    assert_equals(&Value::from("2010-06-02"), &form.get_data()?);
    assert_equals(&Value::from("02.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextTimestamp() -> Result<(), Error> {
    let form = de_single_text("timestamp")?;

    form.submit(Value::from("2.6.2010"), true)?;

    assert_equals(&timestamp("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from("02.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromSingleTextRaw() -> Result<(), Error> {
    let form = de_single_text("array")?;

    form.submit(Value::from("2.6.2010"), true)?;

    let output = arr!["day" => "2", "month" => "6", "year" => "2010"];

    assert_equals(&Value::from(output), &form.get_data()?);
    assert_equals(&Value::from("02.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testArrayDateWithZeroFieldsIsRejected() {
    assert_thrown(
        "Symfony\\Component\\Form\\Exception\\TransformationFailedException",
        Some("This month is invalid."),
        create(
            Value::from(arr!["day" => "0", "month" => "0", "year" => "0"]),
            arr![
                "model_timezone" => "UTC",
                "view_timezone" => "Europe/Berlin",
                "input" => "array",
                "widget" => "single_text",
            ],
        ),
    );
}

/// A compound form of the widget `widget` (and `options`) submitted
/// with `text`: its data and view data.
fn submit_compound(widget: &str, options: &PhpArray, text: &PhpArray) -> Result<FormRef, Error> {
    let mut all = arr![
        "model_timezone" => "UTC",
        "view_timezone" => "UTC",
        "widget" => widget,
    ];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    let form = create(Value::Null, all)?;

    form.submit(Value::from(text.clone()), true)?;
    Ok(form)
}

#[test]
pub fn testSubmitFromText() -> Result<(), Error> {
    let text = arr!["day" => "2", "month" => "6", "year" => "2010"];
    let form = submit_compound("text", &PhpArray::new(), &text)?;

    assert_date_equals(&date_time("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from(text), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromChoice() -> Result<(), Error> {
    let text = arr!["day" => "2", "month" => "6", "year" => "2010"];
    let form = submit_compound("choice", &arr!["years" => list![2010]], &text)?;

    assert_date_equals(&date_time("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from(text), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromChoiceEmpty() -> Result<(), Error> {
    let text = arr!["day" => "", "month" => "", "year" => ""];
    let form = submit_compound("choice", &arr!["required" => false], &text)?;

    assert!(form.get_data()?.is_null());
    assert_equals(&Value::from(text), &form.get_view_data()?);
    Ok(())
}

/// A single text form with the pattern `MM*yyyy*dd` and the input
/// `input`, submitted with `06*2010*02`.
fn submit_different_pattern(input: &str) -> Result<FormRef, Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "format" => "MM*yyyy*dd",
            "html5" => false,
            "widget" => "single_text",
            "input" => input,
        ],
    )?;

    form.submit(Value::from("06*2010*02"), true)?;
    Ok(form)
}

#[test]
pub fn testSubmitFromInputDateTimeDifferentPattern() -> Result<(), Error> {
    let form = submit_different_pattern("datetime")?;

    assert_date_equals(&date_time("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from("06*2010*02"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromInputStringDifferentPattern() -> Result<(), Error> {
    let form = submit_different_pattern("string")?;

    assert_equals(&Value::from("2010-06-02"), &form.get_data()?);
    assert_equals(&Value::from("06*2010*02"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromInputTimestampDifferentPattern() -> Result<(), Error> {
    let form = submit_different_pattern("timestamp")?;

    assert_equals(&timestamp("2010-06-02 UTC"), &form.get_data()?);
    assert_equals(&Value::from("06*2010*02"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitFromInputRawDifferentPattern() -> Result<(), Error> {
    let form = submit_different_pattern("array")?;

    let output = arr!["day" => "2", "month" => "6", "year" => "2010"];

    assert_equals(&Value::from(output), &form.get_data()?);
    assert_equals(&Value::from("06*2010*02"), &form.get_view_data()?);
    Ok(())
}

/// `provideDateFormats()`.
const DATE_FORMATS: [(&str, &str); 3] = [
    ("dMy", "{{ day }}{{ month }}{{ year }}"),
    ("d-M-yyyy", "{{ day }}-{{ month }}-{{ year }}"),
    ("M d y", "{{ month }} {{ day }} {{ year }}"),
];

#[test]
pub fn testDatePatternWithFormatOption() -> Result<(), Error> {
    for (format, pattern) in DATE_FORMATS {
        let view = view(arr!["format" => format, "widget" => "choice"])?;

        assert_equals(&Value::from(pattern), &var(&view, "date_pattern"));
    }
    Ok(())
}

/// This test is to check that the strings '0', '1', '2', '3' are not accepted
/// as valid `IntlDateFormatter` constants for FULL, LONG, MEDIUM or SHORT respectively.
#[test]
pub fn testThrowExceptionIfFormatIsNoPattern() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr![
                "format" => "0",
                "html5" => false,
                "widget" => "single_text",
                "input" => "string",
            ],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfFormatDoesNotContainYearMonthAndDay() {
    assert_invalid_options(
        Some(
            "The \"format\" option should contain the letters \"y\", \"M\" and \"d\". Its current value is \"yy\".",
        ),
        create(
            Value::Null,
            arr!["months" => list![6, 7], "format" => "yy", "widget" => "choice"],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfFormatMissesYearMonthAndDayWithSingleTextWidget() {
    assert_invalid_options(
        Some(
            "The \"format\" option should contain the letters \"y\", \"M\" or \"d\". Its current value is \"wrong\".",
        ),
        create(
            Value::Null,
            arr!["widget" => "single_text", "format" => "wrong", "html5" => false],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfFormatIsNoConstant() {
    assert_invalid_options(
        None,
        create(Value::Null, arr!["format" => 105, "widget" => "choice"]),
    );
}

#[test]
pub fn testThrowExceptionIfFormatIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["format" => PhpArray::new(), "widget" => "choice"],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfYearsIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["years" => "bad value", "widget" => "choice"],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfMonthsIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["months" => "bad value", "widget" => "choice"],
        ),
    );
}

#[test]
pub fn testThrowExceptionIfDaysIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["days" => "bad value", "widget" => "choice"],
        ),
    );
}

/// The `de_DE` form of the negative offset tests, with the input `input`.
fn new_york_form(input: &str) -> Result<FormRef, Error> {
    Locale::set_default("de_DE");

    create(
        Value::Null,
        arr![
            "format" => i64::from(IntlDateFormatter::MEDIUM),
            "html5" => false,
            "model_timezone" => "UTC",
            "view_timezone" => "America/New_York",
            "input" => input,
            "widget" => "single_text",
        ],
    )
}

#[test]
pub fn testSetDataWithNegativeTimezoneOffsetStringInput() -> Result<(), Error> {
    let form = new_york_form("string")?;

    form.set_data(Value::from("2010-06-02"))?;

    // 2010-06-02 00:00:00 UTC
    // 2010-06-01 20:00:00 UTC-4
    assert_equals(&Value::from("01.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSetDataWithNegativeTimezoneOffsetDateTimeInput() -> Result<(), Error> {
    let form = new_york_form("datetime")?;

    let date_time = date_time("2010-06-02 UTC");

    form.set_data(date_time.clone())?;

    // 2010-06-02 00:00:00 UTC
    // 2010-06-01 20:00:00 UTC-4
    assert_date_equals(&date_time, &form.get_data()?);
    assert_equals(&Value::from("01.06.2010"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testYearsOption() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["years" => list![2010, 2011], "widget" => "choice"],
    )?;

    let view = form.create_view(None)?;

    assert_equals(
        &Value::from(list![
            choice_view("2010", "2010", "2010"),
            choice_view("2011", "2011", "2011"),
        ]),
        &choices(&view, "year"),
    );
    Ok(())
}

#[test]
pub fn testMonthsOption() -> Result<(), Error> {
    Locale::set_default("en");
    let form = create(
        Value::Null,
        arr![
            "months" => list![6, 7],
            "format" => i64::from(IntlDateFormatter::SHORT),
            "widget" => "choice",
        ],
    )?;

    let view = form.create_view(None)?;

    assert_equals(
        &Value::from(list![choice_view(6, "6", "6"), choice_view(7, "7", "7")]),
        &choices(&view, "month"),
    );
    Ok(())
}

#[test]
pub fn testMonthsOptionShortFormat() -> Result<(), Error> {
    Locale::set_default("de_AT");

    let form = create(
        Value::Null,
        arr![
            "months" => list![1, 4],
            "format" => "dd.MMM.yy",
            "widget" => "choice",
        ],
    )?;

    let view = form.create_view(None)?;

    assert_equals(
        &Value::from(list![
            choice_view(1, "1", "Jän."),
            choice_view(4, "4", "Apr."),
        ]),
        &choices(&view, "month"),
    );
    Ok(())
}

/// The months 1 and 4 of the `de_AT` pattern `dd.MMMM.yy`.
fn long_months() -> Result<(), Error> {
    Locale::set_default("de_AT");

    let view = view(arr![
        "months" => list![1, 4],
        "format" => "dd.MMMM.yy",
        "widget" => "choice",
    ])?;

    assert_equals(
        &Value::from(list![
            choice_view(1, "1", "Jänner"),
            choice_view(4, "4", "April"),
        ]),
        &choices(&view, "month"),
    );
    Ok(())
}

#[test]
pub fn testMonthsOptionLongFormat() -> Result<(), Error> {
    long_months()
}

#[test]
pub fn testMonthsOptionLongFormatWithDifferentTimezone() -> Result<(), Error> {
    long_months()
}

#[test]
pub fn testIsDayWithinRangeReturnsTrueIfWithin() -> Result<(), Error> {
    Locale::set_default("en");
    let view = view(arr!["days" => list![6, 7], "widget" => "choice"])?;

    assert_equals(
        &Value::from(list![choice_view(6, "6", "6"), choice_view(7, "7", "7")]),
        &choices(&view, "day"),
    );
    Ok(())
}

#[test]
pub fn testIsSynchronizedReturnsTrueIfChoiceAndCompletelyEmpty() -> Result<(), Error> {
    let form = submit_compound(
        "choice",
        &PhpArray::new(),
        &arr!["day" => "", "month" => "", "year" => ""],
    )?;

    assert!(form.is_synchronized());
    Ok(())
}

#[test]
pub fn testIsSynchronizedReturnsTrueIfChoiceAndCompletelyFilled() -> Result<(), Error> {
    let now = DateTime::object(DateTimeImmutable::now().set_timezone(&zone("UTC")));
    let form = create(
        now,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "choice",
        ],
    )?;

    form.submit(
        Value::from(arr!["day" => "1", "month" => "6", "year" => "2010"]),
        true,
    )?;

    assert!(form.is_synchronized());
    Ok(())
}

#[test]
pub fn testIsSynchronizedReturnsFalseIfChoiceAndDayEmpty() -> Result<(), Error> {
    let form = submit_compound(
        "choice",
        &PhpArray::new(),
        &arr!["day" => "", "month" => "6", "year" => "2010"],
    )?;

    assert!(!form.is_synchronized());
    Ok(())
}

#[test]
pub fn testPassDatePatternToView() -> Result<(), Error> {
    Locale::set_default("de_AT");

    let view = view(arr!["widget" => "choice"])?;

    assert_identical(
        &Value::from("{{ day }}{{ month }}{{ year }}"),
        &var(&view, "date_pattern"),
    );
    Ok(())
}

#[test]
pub fn testPassDatePatternToViewDifferentFormat() -> Result<(), Error> {
    Locale::set_default("de_AT");

    let view = view(arr![
        "format" => i64::from(IntlDateFormatter::LONG),
        "widget" => "choice",
    ])?;

    assert_identical(
        &Value::from("{{ day }}{{ month }}{{ year }}"),
        &var(&view, "date_pattern"),
    );
    Ok(())
}

#[test]
pub fn testPassDatePatternToViewDifferentPattern() -> Result<(), Error> {
    let view = view(arr!["format" => "MMyyyydd", "widget" => "choice"])?;

    assert_identical(
        &Value::from("{{ month }}{{ year }}{{ day }}"),
        &var(&view, "date_pattern"),
    );
    Ok(())
}

#[test]
pub fn testPassDatePatternToViewDifferentPatternWithSeparators() -> Result<(), Error> {
    let view = view(arr!["format" => "MM*yyyy*dd", "widget" => "choice"])?;

    assert_identical(
        &Value::from("{{ month }}*{{ year }}*{{ day }}"),
        &var(&view, "date_pattern"),
    );
    Ok(())
}

#[test]
pub fn testDontPassDatePatternIfText() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert!(!has_var(&view, "date_pattern"));
    Ok(())
}

#[test]
pub fn testDatePatternFormatWithQuotedStrings() -> Result<(), Error> {
    Locale::set_default("es_ES");

    let view = view(arr![
        // EEEE, d 'de' MMMM 'de' y
        "format" => i64::from(IntlDateFormatter::FULL),
        "widget" => "choice",
    ])?;

    assert_equals(
        &Value::from("{{ day }}{{ month }}{{ year }}"),
        &var(&view, "date_pattern"),
    );
    Ok(())
}

#[test]
pub fn testPassWidgetToView() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_identical(&Value::from("single_text"), &var(&view, "widget"));
    Ok(())
}

#[test]
pub fn testInitializeWithDateTime() -> Result<(), Error> {
    // Throws an exception if "data_class" option is not explicitly set
    // to null in the type
    create(date_time("now"), arr!["widget" => "choice"])?;
    Ok(())
}

#[test]
pub fn testSingleTextWidgetShouldUseTheRightInputType() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_equals(&Value::from("date"), &var(&view, "type"));
    Ok(())
}

/// The placeholders of the year, month and day fields.
fn placeholders(options: PhpArray) -> Result<[Value; 3], Error> {
    let view = view(options)?;
    Ok(["year", "month", "day"].map(|name| var(&child(&view, name), "placeholder")))
}

#[test]
pub fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr!["required" => false, "widget" => "choice"])?;

    assert_identical(&Value::from(""), &year);
    assert_identical(&Value::from(""), &month);
    assert_identical(&Value::from(""), &day);
    Ok(())
}

#[test]
pub fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr!["required" => true, "widget" => "choice"])?;

    assert!(year.is_null());
    assert!(month.is_null());
    assert!(day.is_null());
    Ok(())
}

#[test]
pub fn testPassPlaceholderAsString() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr!["widget" => "choice", "placeholder" => "Empty"])?;

    assert_identical(&Value::from("Empty"), &year);
    assert_identical(&Value::from("Empty"), &month);
    assert_identical(&Value::from("Empty"), &day);
    Ok(())
}

#[test]
pub fn testPassPlaceholderAsArray() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr![
        "widget" => "choice",
        "placeholder" => arr![
            "year" => "Empty year",
            "month" => "Empty month",
            "day" => "Empty day",
        ],
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert_identical(&Value::from("Empty month"), &month);
    assert_identical(&Value::from("Empty day"), &day);
    Ok(())
}

#[test]
pub fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr![
        "widget" => "choice",
        "required" => false,
        "placeholder" => arr!["year" => "Empty year", "day" => "Empty day"],
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert_identical(&Value::from(""), &month);
    assert_identical(&Value::from("Empty day"), &day);
    Ok(())
}

#[test]
pub fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    let [year, month, day] = placeholders(arr![
        "widget" => "choice",
        "required" => true,
        "placeholder" => arr!["year" => "Empty year", "day" => "Empty day"],
    ])?;

    assert_identical(&Value::from("Empty year"), &year);
    assert!(month.is_null());
    assert_identical(&Value::from("Empty day"), &day);
    Ok(())
}

#[test]
pub fn testPassHtml5TypeIfSingleTextAndHtml5Format() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_identical(&Value::from("date"), &var(&view, "type"));
    Ok(())
}

#[test]
pub fn testDontPassHtml5TypeIfHtml5NotAllowed() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text", "html5" => false])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

#[test]
pub fn testDontPassHtml5TypeIfNotHtml5Format() -> Result<(), Error> {
    let view = view(arr![
        "widget" => "single_text",
        "format" => i64::from(IntlDateFormatter::MEDIUM),
        "html5" => false,
    ])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

#[test]
pub fn testDontPassHtml5TypeIfNotSingleText() -> Result<(), Error> {
    let view = view(arr!["widget" => "text"])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

/// An error added to the field `name` bubbles up to the date.
fn errors_bubble_up(name: &str) -> Result<(), Error> {
    for widget in COMPOUND_WIDGETS {
        let form = create(Value::Null, arr!["widget" => widget])?;
        error_bubbles_up(&form, name)?;
    }
    Ok(())
}

#[test]
pub fn testYearErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("year")
}

#[test]
pub fn testMonthErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("month")
}

#[test]
pub fn testDayErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("day")
}

#[test]
pub fn testYears() -> Result<(), Error> {
    let view = view(arr!["widget" => "choice", "years" => list![1900, 2000, 2040]])?;

    let list_choices: Vec<Value> = [1900, 2000, 2040]
        .into_iter()
        .map(|y: i64| choice_view(y, &y.to_string(), y))
        .collect();

    assert_equals(
        &Value::from(PhpArray::list(list_choices)),
        &choices(&view, "year"),
    );
    Ok(())
}

#[test]
pub fn testYearsBelow101() -> Result<(), Error> {
    let view = view(arr![
        "widget" => "choice",
        "format" => "yyyy-MM-dd",
        "years" => list![50, 99, 100],
    ])?;

    let list_choices = [("0050", 50), ("0099", 99), ("0100", 100)]
        .map(|(label, y): (_, i64)| choice_view(y, &y.to_string(), label));

    assert_equals(
        &Value::from(PhpArray::list(list_choices)),
        &choices(&view, "year"),
    );
    Ok(())
}

/// `$view[$name]->vars['choice_translation_domain']` of the year, month
/// and day fields.
fn choice_translation_domains(options: PhpArray) -> Result<[Value; 3], Error> {
    let view = create(Value::Null, options)?.create_view(None)?;
    Ok(["year", "month", "day"].map(|name| var(&child(&view, name), "choice_translation_domain")))
}

#[test]
pub fn testPassDefaultChoiceTranslationDomain() -> Result<(), Error> {
    let [year, month, day] = choice_translation_domains(arr!["widget" => "choice"])?;

    assert_identical(&Value::Bool(false), &year);
    assert_identical(&Value::Bool(false), &month);
    assert_identical(&Value::Bool(false), &day);
    Ok(())
}

#[test]
pub fn testPassChoiceTranslationDomainAsString() -> Result<(), Error> {
    let [year, month, day] = choice_translation_domains(arr![
        "widget" => "choice",
        "choice_translation_domain" => "messages",
    ])?;

    assert_identical(&Value::from("messages"), &year);
    assert_identical(&Value::from("messages"), &month);
    assert_identical(&Value::from("messages"), &day);
    Ok(())
}

#[test]
pub fn testPassChoiceTranslationDomainAsArray() -> Result<(), Error> {
    let [year, month, day] = choice_translation_domains(arr![
        "widget" => "choice",
        "choice_translation_domain" => arr!["year" => "foo", "day" => "test"],
    ])?;

    assert_identical(&Value::from("foo"), &year);
    assert_identical(&Value::Bool(false), &month);
    assert_identical(&Value::from("test"), &day);
    Ok(())
}

#[test]
pub fn testSubmitNull() -> Result<(), Error> {
    base::test_submit_null(
        &case(),
        &Value::Null,
        &Value::Null,
        &Value::from(arr!["year" => "", "month" => "", "day" => ""]),
    )
}

#[test]
pub fn testSubmitNullWithSingleText() -> Result<(), Error> {
    let form = create(Value::Null, arr!["widget" => "single_text"])?;
    form.submit(Value::Null, true)?;

    assert!(form.get_data()?.is_null());
    assert!(form.get_norm_data()?.is_null());
    assert_identical(&Value::from(""), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from(PhpArray::new()), Value::Null);
    let form = create(
        Value::Null,
        arr!["widget" => "choice", "empty_data" => empty_data],
    )?;
    form.submit(Value::Null, true)?;

    // view transformer writes back empty strings in the view data
    assert_identical(
        &Value::from(arr!["year" => "", "month" => "", "day" => ""]),
        &form.get_view_data()?,
    );
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

/// `provideEmptyData()`.
fn provide_empty_data() -> [(&'static str, &'static str, Value); 6] {
    // static fn (FormInterface $form) => $form->getConfig()->getCompound() ? [...] : '2018-11-11'
    let lazy_empty_data = Callable::new(|arguments| {
        let compound = arguments
            .first()
            .and_then(form_of)
            .is_some_and(|form| form.get_config().get_compound());
        Ok(if compound {
            Value::from(arr!["year" => "2018", "month" => "11", "day" => "11"])
        } else {
            Value::from("2018-11-11")
        })
    })
    .to_value();

    [
        ("Simple field", "single_text", Value::from("2018-11-11")),
        (
            "Compound text fields",
            "text",
            Value::from(arr!["year" => "2018", "month" => "11", "day" => "11"]),
        ),
        (
            "Compound choice fields",
            "choice",
            Value::from(arr!["year" => "2018", "month" => "11", "day" => "11"]),
        ),
        ("Simple field lazy", "single_text", lazy_empty_data.clone()),
        ("Compound text fields lazy", "text", lazy_empty_data.clone()),
        ("Compound choice fields lazy", "choice", lazy_empty_data),
    ]
}

#[test]
pub fn testSubmitNullUsesDateEmptyData() -> Result<(), Error> {
    // \DateTime::createFromFormat('Y-m-d H:i:s', '2018-11-11 00:00:00')
    let expected_data = DateTime::object(
        DateTimeImmutable::new("2018-11-11 00:00:00", Some(&date_default_timezone_get())).unwrap(),
    );
    let this_year = date("now").format("Y").parse::<i64>().unwrap();
    for (name, widget, empty_data) in provide_empty_data() {
        let form = create(
            Value::Null,
            arr![
                "widget" => widget,
                "empty_data" => empty_data.clone(),
                "years" => PhpArray::list((2018..=this_year).map(Value::from)),
            ],
        )?;
        form.submit(Value::Null, true)?;

        let empty_data = match Callable::from_value(&empty_data) {
            Some(closure) => {
                closure.call(&[php2rs_rustfony_form::form_interface::form_object(&form)])?
            }
            None => empty_data,
        };
        assert!(empty_data.identical(&form.get_view_data()?), "{name}");
        assert_date_equals(&expected_data, &form.get_norm_data()?);
        assert_date_equals(&expected_data, &form.get_data()?);
    }
    Ok(())
}

#[test]
pub fn testSubmitStringWithCustomInputFormat() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "string",
            "input_format" => "d/m/Y",
        ],
    )?;

    form.submit(Value::from("2018-01-14"), true)?;

    assert_identical(&Value::from("14/01/2018"), &form.get_data()?);
    Ok(())
}

#[test]
pub fn testDateTimeInputTimezoneNotMatchingModelTimezone() {
    assert_logic(
        "Using a \"DateTime\" instance with a timezone (\"UTC\") not matching the configured model timezone \"Europe/Berlin\" is not supported.",
        create(
            date_time_with_zone("now", "UTC"),
            arr!["model_timezone" => "Europe/Berlin"],
        ),
    );
}

#[test]
pub fn testDateTimeImmutableInputTimezoneNotMatchingModelTimezone() {
    assert_logic(
        "Using a \"DateTimeImmutable\" instance with a timezone (\"UTC\") not matching the configured model timezone \"Europe/Berlin\" is not supported.",
        create(
            immutable_with_zone("now", "UTC"),
            arr![
                "input" => "datetime_immutable",
                "model_timezone" => "Europe/Berlin",
            ],
        ),
    );
}

/// `\IntlCalendar::createInstance(null, 'zh_TW@calendar=roc')`.
fn roc_calendar() -> Value {
    match IntlCalendar::create_instance(None, Some("zh_TW@calendar=roc")) {
        Ok(calendar) => IntlCalendarObject::value(calendar),
        Err(error) => panic!("roc calendar: {error:?}"),
    }
}

#[test]
pub fn testSubmitWithCustomCalendarOption() -> Result<(), Error> {
    // Creates a new form using the "roc" (Republic Of China) calendar. This calendar starts in 1912, the year 2024 in
    // the Gregorian calendar is the year 113 in the "roc" calendar.
    let form = create(
        Value::Null,
        arr![
            "format" => "y-MM-dd",
            "html5" => false,
            "input" => "array",
            "calendar" => roc_calendar(),
        ],
    )?;
    form.submit(Value::from("113-03-31"), true)?;

    let data = form.get_data()?;
    let part = |name: &str| match &data {
        Value::Array(data) => data
            .get(&php2rs_compatibility_tools::value::Key::from(name))
            .cloned(),
        _ => None,
    };
    // The year should be converted to the default locale (en)
    assert_identical(&Value::from("2024"), &part("year").unwrap_or(Value::Null));
    assert_identical(&Value::from("31"), &part("day").unwrap_or(Value::Null));
    assert_identical(&Value::from("3"), &part("month").unwrap_or(Value::Null));

    assert_identical(&Value::from("113-03-31"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testSetDataWithCustomCalendarOption() -> Result<(), Error> {
    // Creates a new form using the "roc" (Republic Of China) calendar. This calendar starts in 1912, the year 2024 in
    // the Gregorian calendar is the year 113 in the "roc" calendar.
    let form = create(
        Value::Null,
        arr![
            "format" => "y-MM-dd",
            "html5" => false,
            "input" => "array",
            "calendar" => roc_calendar(),
        ],
    )?;
    form.set_data(Value::from(
        arr!["year" => "2024", "month" => "3", "day" => "31"],
    ))?;

    assert_identical(&Value::from("113-03-31"), &form.get_view_data()?);
    Ok(())
}

#[test]
pub fn testPassLabelsAsArray() -> Result<(), Error> {
    let view = view(arr![
        "widget" => "choice",
        "labels" => arr![
            "year" => "Year label",
            "month" => "Month label",
            "day" => "Day label",
        ],
    ])?;

    assert_identical(
        &Value::from("Year label"),
        &var(&child(&view, "year"), "label"),
    );
    assert_identical(
        &Value::from("Month label"),
        &var(&child(&view, "month"), "label"),
    );
    assert_identical(
        &Value::from("Day label"),
        &var(&child(&view, "day"), "label"),
    );
    Ok(())
}

#[test]
pub fn testPassLabelsAsPartialArray() -> Result<(), Error> {
    let view = view(arr![
        "widget" => "choice",
        "labels" => arr!["year" => "Year label", "day" => "Day label"],
    ])?;

    assert_identical(
        &Value::from("Year label"),
        &var(&child(&view, "year"), "label"),
    );
    assert!(var(&child(&view, "month"), "label").is_null());
    assert_identical(
        &Value::from("Day label"),
        &var(&child(&view, "day"), "label"),
    );
    Ok(())
}

#[test]
pub fn testUtcEquivalentTimezoneIsAccepted() -> Result<(), Error> {
    for (name, input, date, model_timezone) in utc_equivalent_timezones() {
        let form = create(
            date.clone(),
            arr![
                "widget" => "choice",
                "input" => input,
                "model_timezone" => model_timezone,
            ],
        )
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));

        assert_date_equals(&date, &form.get_data()?);
    }
    Ok(())
}

#[test]
pub fn testZeroOffsetRegionalTimezoneIsRejected() {
    for timezone in ZERO_OFFSET_REGIONAL_TIMEZONES {
        assert_logic(
            &timezone_mismatch("DateTime", timezone, "UTC"),
            create(
                date_time_with_zone("2024-10-28 15:00:00", timezone),
                arr!["model_timezone" => "UTC"],
            ),
        );
    }
}

// The tests inherited from `BaseTypeTestCase`.

#[test]
pub fn testPassDisabledAsOption() -> Result<(), Error> {
    base::test_pass_disabled_as_option(&case())
}

#[test]
pub fn testPassIdAndNameToView() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view(&case())
}

#[test]
pub fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_parent(&case())
}

#[test]
pub fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    base::test_pass_id_and_name_to_view_with_grand_parent(&case())
}

#[test]
pub fn testPassTranslationDomainToView() -> Result<(), Error> {
    base::test_pass_translation_domain_to_view(&case())
}

#[test]
pub fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    base::test_inherit_translation_domain_from_parent(&case())
}

#[test]
pub fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    base::test_prefer_own_translation_domain(&case())
}

#[test]
pub fn testDefaultTranslationDomain() -> Result<(), Error> {
    base::test_default_translation_domain(&case())
}

#[test]
pub fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_label_translation_parameters_to_view(&case())
}

#[test]
pub fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    base::test_pass_attr_translation_parameters_to_view(&case())
}

#[test]
pub fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_label_translation_parameters_from_parent(&case())
}

#[test]
pub fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    base::test_inherit_attr_translation_parameters_from_parent(&case())
}

#[test]
pub fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_label_translation_parameters(&case())
}

#[test]
pub fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    base::test_prefer_own_attr_translation_parameters(&case())
}

#[test]
pub fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    base::test_default_label_translation_parameters(&case())
}

#[test]
pub fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    base::test_default_attr_translation_parameters(&case())
}

#[test]
pub fn testPassLabelToView() -> Result<(), Error> {
    base::test_pass_label_to_view(&case())
}

#[test]
pub fn testPassMultipartFalseToView() -> Result<(), Error> {
    base::test_pass_multipart_false_to_view(&case())
}
