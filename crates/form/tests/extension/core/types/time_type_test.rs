//! Port of Extension/Core/Type/TimeTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! The seven `testIsPartiallyFilled*` tests are marked incomplete
//! upstream ("Needs to be reimplemented using validators").
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/TimeTypeTest.php

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::time_type;
use php2rs_rustfony_form::form_interface::{form_object, form_of};
use php2rs_rustfony_form::{FormRef, FormViewRef};
use symfony_clock::DatePoint;

use super::base_type_test_case::{self as base, Case, assert_identical, child, var};
use super::date_types_common::{
    COMPOUND_WIDGETS, ZERO_OFFSET_REGIONAL_TIMEZONES, assert_invalid_options, assert_logic,
    assert_thrown, choice_view, choices, date_time_with_zone, error_bubbles_up, has_var,
    immutable_with_zone, timezone_mismatch, utc_equivalent_timezones,
};
use crate::common::{assert_array_is_rejected, assert_equals};
use crate::extension::core::data_transformer::date_time_test_case::{
    assert_date_equals, date, date_time, zone,
};

/// `getTestOptions()`.
fn test_options() -> PhpArray {
    arr!["widget" => "choice"]
}

const CASE: Case = Case {
    tested_type: time_type::CLASS,
    test_options,
};

const INVALID_CONFIGURATION: &str =
    "Symfony\\Component\\Form\\Exception\\InvalidConfigurationException";

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    base::factory().create(CASE.tested_type, data, options)
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)->createView()`.
fn view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(Value::Null, options)?.create_view(None)
}

/// A UTC form of the input `input` and the widget `widget`, with the
/// other options `options`.
fn utc(input: &str, widget: &str, options: &PhpArray) -> Result<FormRef, Error> {
    let mut all = arr![
        "model_timezone" => "UTC",
        "view_timezone" => "UTC",
        "input" => input,
        "widget" => widget,
    ];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    create(Value::Null, all)
}

/// `['hour' => '3', 'minute' => '4']`.
fn three_four() -> Value {
    Value::from(arr!["hour" => "3", "minute" => "4"])
}

/// `$form->getData()->format($format)`.
fn data_format(form: &FormRef, format: &str) -> Result<Value, Error> {
    let data = form.get_data()?;
    match date_of(&data) {
        Some(point) => Ok(Value::from(point.format(format))),
        None => panic!("{data:?} is not a date"),
    }
}

#[test]
fn testSubmitDateTime() -> Result<(), Error> {
    let form = utc("datetime", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    assert_date_equals(&date_time("1970-01-01 03:04:00 UTC"), &form.get_data()?);
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDatePoint() -> Result<(), Error> {
    let form = utc("date_point", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DatePoint>().is_some())
    );
    let date_point = DatePoint::create_from_interface(&date("1970-01-01 03:04:00 UTC"));
    assert_equals(&Value::new_object(date_point), &data);
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDateTimeImmutable() -> Result<(), Error> {
    let form = utc("datetime_immutable", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DateTimeImmutable>().is_some())
    );
    assert_date_equals(&Value::new_object(date("1970-01-01 03:04:00 UTC")), &data);
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitString() -> Result<(), Error> {
    let form = utc("string", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringWithCustomFormat() -> Result<(), Error> {
    let form = create(
        Value::from("11:33"),
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "UTC",
            "widget" => "single_text",
            "input" => "string",
            "input_format" => "H:i",
        ],
    )?;

    form.submit(Value::from("03:24"), true)?;

    assert_equals(&Value::from("03:24"), &form.get_data()?);
    assert_equals(&Value::from("03:24"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitTimestamp() -> Result<(), Error> {
    let form = utc("timestamp", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    assert_equals(
        &Value::Int(date("1970-01-01 03:04:00 UTC").get_timestamp()),
        &form.get_data()?,
    );
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitArray() -> Result<(), Error> {
    let form = utc("array", "choice", &PhpArray::new())?;

    form.submit(three_four(), true)?;

    assert_equals(&three_four(), &form.get_data()?);
    assert_equals(&three_four(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDatetimeSingleText() -> Result<(), Error> {
    let form = utc("datetime", "single_text", &PhpArray::new())?;

    form.submit(Value::from("03:04"), true)?;

    assert_date_equals(&date_time("1970-01-01 03:04:00 UTC"), &form.get_data()?);
    assert_equals(&Value::from("03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDatetimeSingleTextWithoutMinutes() -> Result<(), Error> {
    let form = utc("datetime", "single_text", &arr!["with_minutes" => false])?;

    form.submit(Value::from("03"), true)?;

    assert_date_equals(&date_time("1970-01-01 03:00:00 UTC"), &form.get_data()?);
    assert_equals(&Value::from("03"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitArraySingleText() -> Result<(), Error> {
    let form = utc("array", "single_text", &PhpArray::new())?;

    form.submit(Value::from("03:04"), true)?;

    assert_equals(&three_four(), &form.get_data()?);
    assert_equals(&Value::from("03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitArraySingleTextWithoutMinutes() -> Result<(), Error> {
    let form = utc("array", "single_text", &arr!["with_minutes" => false])?;

    form.submit(Value::from("03"), true)?;

    assert_equals(&Value::from(arr!["hour" => "3"]), &form.get_data()?);
    assert_equals(&Value::from("03"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitArraySingleTextWithSeconds() -> Result<(), Error> {
    let form = utc("array", "single_text", &arr!["with_seconds" => true])?;

    form.submit(Value::from("03:04:05"), true)?;

    assert_equals(
        &Value::from(arr!["hour" => "3", "minute" => "4", "second" => "5"]),
        &form.get_data()?,
    );
    assert_equals(&Value::from("03:04:05"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringSingleText() -> Result<(), Error> {
    let form = utc("string", "single_text", &PhpArray::new())?;

    form.submit(Value::from("03:04"), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("03:04"), &form.get_view_data()?);
    Ok(())
}

/// The options of a UTC `single_text` widget that accepts arrays.
fn single_text_with_arrays() -> PhpArray {
    arr![
        "model_timezone" => "UTC",
        "view_timezone" => "UTC",
        "widget" => "single_text",
        "allow_array_submission" => true,
    ]
}

#[test]
fn testSubmitArrayToSingleTextWidgetWhenAllowed() -> Result<(), Error> {
    let form = create(Value::Null, single_text_with_arrays())?;

    form.submit(Value::from(list!["03:04"]), true)?;

    assert_array_is_rejected(&form);
    Ok(())
}

#[test]
fn testSubmitArrayToSingleTextWidgetWithReferenceDateWhenAllowed() -> Result<(), Error> {
    let mut options = single_text_with_arrays();
    options.insert("reference_date", Value::new_object(date("2023-06-15 UTC")));
    let form = create(Value::Null, options)?;

    form.submit(Value::from(list!["03:04"]), true)?;

    assert_array_is_rejected(&form);
    Ok(())
}

#[test]
fn testSubmitStringSingleTextWithoutMinutes() -> Result<(), Error> {
    let form = utc("string", "single_text", &arr!["with_minutes" => false])?;

    form.submit(Value::from("03"), true)?;

    assert_equals(&Value::from("03:00:00"), &form.get_data()?);
    assert_equals(&Value::from("03"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitWithSecondsAndBrowserOmissionSeconds() -> Result<(), Error> {
    let form = utc("string", "single_text", &arr!["with_seconds" => true])?;

    form.submit(Value::from("03:04"), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("03:04:00"), &form.get_view_data()?);
    Ok(())
}

/// A UTC form shown in Berlin, with seconds and the reference date
/// `reference` (UTC), of the widget `widget`.
fn berlin(reference: &str, widget: &str) -> Result<FormRef, Error> {
    create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "Europe/Berlin",
            "input" => "datetime",
            "with_seconds" => true,
            "reference_date" => immutable_with_zone(reference, "UTC"),
            "widget" => widget,
        ],
    )
}

#[test]
fn testPreSetDataDifferentTimezones() -> Result<(), Error> {
    let form = berlin("2019-01-01", "choice")?;
    form.set_data(date_time_with_zone("2022-01-01 15:09:10", "UTC"))?;

    assert_identical(&Value::from("15:09:10"), &data_format(&form, "H:i:s")?);
    assert_identical(
        &Value::from(arr!["hour" => "16", "minute" => "9", "second" => "10"]),
        &form.get_view_data()?,
    );
    Ok(())
}

#[test]
fn testPreSetDataDifferentTimezonesDuringDaylightSavingTime() -> Result<(), Error> {
    let form = berlin("2019-07-12", "choice")?;
    form.set_data(date_time_with_zone("2022-04-29 15:09:10", "UTC"))?;

    assert_identical(&Value::from("15:09:10"), &data_format(&form, "H:i:s")?);
    assert_identical(
        &Value::from(arr!["hour" => "17", "minute" => "9", "second" => "10"]),
        &form.get_view_data()?,
    );
    Ok(())
}

#[test]
fn testPreSetDataDifferentTimezonesUsingSingleTextWidget() -> Result<(), Error> {
    let form = berlin("2019-01-01", "single_text")?;
    form.set_data(date_time_with_zone("2022-01-01 15:09:10", "UTC"))?;

    assert_identical(&Value::from("15:09:10"), &data_format(&form, "H:i:s")?);
    assert_identical(&Value::from("16:09:10"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testPreSetDataDifferentTimezonesDuringDaylightSavingTimeUsingSingleTextWidget()
-> Result<(), Error> {
    let form = berlin("2019-07-12", "single_text")?;
    form.set_data(date_time_with_zone("2022-04-29 15:09:10", "UTC"))?;

    assert_identical(&Value::from("15:09:10"), &data_format(&form, "H:i:s")?);
    assert_identical(&Value::from("17:09:10"), &form.get_view_data()?);
    Ok(())
}

/// `['hour' => '16', 'minute' => '9', 'second' => '10']`.
fn sixteen_nine_ten() -> Value {
    Value::from(arr!["hour" => "16", "minute" => "9", "second" => "10"])
}

#[test]
fn testSubmitDifferentTimezones() -> Result<(), Error> {
    let form = berlin("2019-01-01", "choice")?;
    form.submit(sixteen_nine_ten(), true)?;

    assert_identical(&Value::from("15:09:10"), &data_format(&form, "H:i:s")?);
    Ok(())
}

#[test]
fn testSubmitDifferentTimezonesDuringDaylightSavingTime() -> Result<(), Error> {
    let form = berlin("2019-07-12", "choice")?;
    form.submit(sixteen_nine_ten(), true)?;

    assert_identical(&Value::from("14:09:10"), &data_format(&form, "H:i:s")?);
    Ok(())
}

#[test]
fn testSubmitDifferentTimezonesDuringDaylightSavingTimeUsingSingleTextWidget() -> Result<(), Error>
{
    let form = berlin("2019-07-12", "single_text")?;
    form.submit(Value::from("16:09:10"), true)?;

    assert_identical(&Value::from("14:09:10"), &data_format(&form, "H:i:s")?);
    Ok(())
}

#[test]
fn testSubmitWithoutSecondsAndBrowserAddingSeconds() -> Result<(), Error> {
    let form = utc("string", "single_text", &arr!["with_seconds" => false])?;

    form.submit(Value::from("03:04:00"), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitWithSecondsAndBrowserAddingMicroseconds() -> Result<(), Error> {
    let form = utc("string", "single_text", &arr!["with_seconds" => true])?;

    form.submit(Value::from("03:04:00.000"), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("03:04:00"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitWithoutSecondsAndBrowserAddingMicroseconds() -> Result<(), Error> {
    let form = utc("string", "single_text", &arr!["with_seconds" => false])?;

    form.submit(Value::from("03:04:00.000"), true)?;

    assert_equals(&Value::from("03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataWithoutMinutes() -> Result<(), Error> {
    let form = utc("datetime", "choice", &arr!["with_minutes" => false])?;

    form.set_data(date_time("03:04:05 UTC"))?;

    assert_equals(&Value::from(arr!["hour" => 3]), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataWithSeconds() -> Result<(), Error> {
    let form = utc("datetime", "choice", &arr!["with_seconds" => true])?;

    form.set_data(date_time("03:04:05 UTC"))?;

    assert_equals(
        &Value::from(arr!["hour" => 3, "minute" => 4, "second" => 5]),
        &form.get_view_data()?,
    );
    Ok(())
}

/// `['hour' => (int) $date->format('H'), 'minute' => ..., 'second' => ...]`
/// of `date` in Hong Kong.
fn hong_kong_parts(date: &DateTimeImmutable) -> Value {
    let output_time = date.set_timezone(&zone("Asia/Hong_Kong"));
    let int = |format: &str| output_time.format(format).parse::<i64>().unwrap_or(0);
    Value::from(arr![
        "hour" => int("H"),
        "minute" => int("i"),
        "second" => int("s"),
    ])
}

#[test]
fn testSetDataDifferentTimezones() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "America/New_York",
            "view_timezone" => "Asia/Hong_Kong",
            "input" => "string",
            "with_seconds" => true,
            "reference_date" => immutable_with_zone("2013-01-01 00:00:00", "America/New_York"),
            "widget" => "choice",
        ],
    )?;

    let date_time = date("2013-01-01 12:04:05").set_timezone(&zone("America/New_York"));

    form.set_data(Value::from(date_time.format("H:i:s")))?;

    assert_equals(&hong_kong_parts(&date_time), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataDifferentTimezonesDateTime() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "America/New_York",
            "view_timezone" => "Asia/Hong_Kong",
            "input" => "datetime",
            "with_seconds" => true,
            "reference_date" => immutable_with_zone("now", "America/New_York"),
            "widget" => "choice",
        ],
    )?;

    let date_time = date("12:04:05").set_timezone(&zone("America/New_York"));

    form.set_data(DateTime::object(date_time.clone()))?;

    assert_date_equals(&DateTime::object(date_time.clone()), &form.get_data()?);
    assert_equals(&hong_kong_parts(&date_time), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSetDataDifferentTimezonesDuringDaylightSavingTime() -> Result<(), Error> {
    let form = berlin("2019-07-12", "choice")?;

    form.set_data(date_time_with_zone("2019-07-24 14:09:10", "UTC"))?;

    assert_identical(
        &Value::from(arr!["hour" => "16", "minute" => "9", "second" => "10"]),
        &form.get_view_data()?,
    );
    Ok(())
}

#[test]
fn testSetDataDifferentTimezonesWithoutReferenceDate() {
    assert_logic(
        "Using different values for the \"model_timezone\" and \"view_timezone\" options without configuring a reference date is not supported.",
        create(
            Value::Null,
            arr![
                "model_timezone" => "UTC",
                "view_timezone" => "Europe/Berlin",
                "input" => "datetime",
                "with_seconds" => true,
                "widget" => "choice",
            ],
        ),
    );
}

/// The choices of the field `name` for the values 6 and 7 of the option
/// `option`.
fn six_seven(option: &str, name: &str, options: &PhpArray) -> Result<(), Error> {
    let mut all = arr![option => list![6, 7], "widget" => "choice"];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    let view = view(all)?;

    assert_equals(
        &Value::from(list![
            choice_view("6", "6", "06"),
            choice_view("7", "7", "07"),
        ]),
        &choices(&view, name),
    );
    Ok(())
}

#[test]
fn testHoursOption() -> Result<(), Error> {
    six_seven("hours", "hour", &PhpArray::new())
}

#[test]
fn testIsMinuteWithinRangeReturnsTrueIfWithin() -> Result<(), Error> {
    six_seven("minutes", "minute", &PhpArray::new())
}

#[test]
fn testIsSecondWithinRangeReturnsTrueIfWithin() -> Result<(), Error> {
    six_seven("seconds", "second", &arr!["with_seconds" => true])
}

#[test]
fn testInitializeWithDateTime() -> Result<(), Error> {
    // Throws an exception if "data_class" option is not explicitly set
    // to null in the type
    create(date_time("now"), arr!["widget" => "choice"])?;
    Ok(())
}

#[test]
fn testSingleTextWidgetShouldUseTheRightInputType() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_equals(&Value::from("time"), &var(&view, "type"));
    Ok(())
}

/// `$view->vars['attr']['step']`.
fn step(view: &FormViewRef) -> Option<Value> {
    match var(view, "attr") {
        Value::Array(attr) => attr
            .get(&php2rs_compatibility_tools::value::Key::from("step"))
            .cloned(),
        _ => None,
    }
}

#[test]
fn testSingleTextWidgetWithSecondsShouldHaveRightStepAttribute() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text", "with_seconds" => true])?;

    assert_equals(&Value::Int(1), &step(&view).unwrap());
    Ok(())
}

#[test]
fn testSingleTextWidgetWithSecondsShouldNotOverrideStepAttribute() -> Result<(), Error> {
    let view = view(arr![
        "widget" => "single_text",
        "with_seconds" => true,
        "attr" => arr!["step" => 30],
    ])?;

    assert_equals(&Value::Int(30), &step(&view).unwrap());
    Ok(())
}

#[test]
fn testDontPassHtml5TypeIfHtml5NotAllowed() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text", "html5" => false])?;

    assert!(!has_var(&view, "type"));
    Ok(())
}

/// The placeholders of the hour, minute and second fields.
fn placeholders(options: &PhpArray) -> Result<[Value; 3], Error> {
    let mut all = arr!["with_seconds" => true, "widget" => "choice"];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    let view = view(all)?;
    Ok(["hour", "minute", "second"].map(|name| var(&child(&view, name), "placeholder")))
}

#[test]
fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr!["required" => false])?;

    assert_identical(&Value::from(""), &hour);
    assert_identical(&Value::from(""), &minute);
    assert_identical(&Value::from(""), &second);
    Ok(())
}

#[test]
fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr!["required" => true])?;

    assert!(hour.is_null());
    assert!(minute.is_null());
    assert!(second.is_null());
    Ok(())
}

#[test]
fn testPassPlaceholderAsString() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr!["placeholder" => "Empty"])?;

    assert_identical(&Value::from("Empty"), &hour);
    assert_identical(&Value::from("Empty"), &minute);
    assert_identical(&Value::from("Empty"), &second);
    Ok(())
}

#[test]
fn testPassPlaceholderAsArray() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr![
        "placeholder" => arr![
            "hour" => "Empty hour",
            "minute" => "Empty minute",
            "second" => "Empty second",
        ],
    ])?;

    assert_identical(&Value::from("Empty hour"), &hour);
    assert_identical(&Value::from("Empty minute"), &minute);
    assert_identical(&Value::from("Empty second"), &second);
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr![
        "required" => false,
        "placeholder" => arr!["hour" => "Empty hour", "second" => "Empty second"],
    ])?;

    assert_identical(&Value::from("Empty hour"), &hour);
    assert_identical(&Value::from(""), &minute);
    assert_identical(&Value::from("Empty second"), &second);
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    let [hour, minute, second] = placeholders(&arr![
        "required" => true,
        "placeholder" => arr!["hour" => "Empty hour", "second" => "Empty second"],
    ])?;

    assert_identical(&Value::from("Empty hour"), &hour);
    assert!(minute.is_null());
    assert_identical(&Value::from("Empty second"), &second);
    Ok(())
}

/// An error added to the field `name` bubbles up to the time.
fn errors_bubble_up(name: &str, options: &PhpArray) -> Result<(), Error> {
    for widget in COMPOUND_WIDGETS {
        let mut all = arr!["widget" => widget];
        for (key, value) in options.iter() {
            all.insert(key.clone(), value.clone());
        }
        let form = create(Value::Null, all)?;
        error_bubbles_up(&form, name)?;
    }
    Ok(())
}

#[test]
fn testHourErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("hour", &PhpArray::new())
}

#[test]
fn testMinuteErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("minute", &PhpArray::new())
}

#[test]
fn testSecondErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("second", &arr!["with_seconds" => true])
}

#[test]
fn testInitializeWithSecondsAndWithoutMinutes() {
    assert_thrown(
        INVALID_CONFIGURATION,
        None,
        create(
            Value::Null,
            arr!["with_minutes" => false, "with_seconds" => true, "widget" => "choice"],
        ),
    );
}

#[test]
fn testThrowExceptionIfHoursIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["hours" => "bad value", "widget" => "choice"],
        ),
    );
}

#[test]
fn testThrowExceptionIfMinutesIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["minutes" => "bad value", "widget" => "choice"],
        ),
    );
}

#[test]
fn testThrowExceptionIfSecondsIsInvalid() {
    assert_invalid_options(
        None,
        create(
            Value::Null,
            arr!["seconds" => "bad value", "widget" => "choice"],
        ),
    );
}

#[test]
fn testReferenceDateTimezoneMustMatchModelTimezone() {
    assert_thrown(
        INVALID_CONFIGURATION,
        None,
        create(
            Value::Null,
            arr![
                "model_timezone" => "UTC",
                "view_timezone" => "Europe/Berlin",
                "reference_date" => immutable_with_zone("now", "Europe/Berlin"),
                "widget" => "choice",
            ],
        ),
    );
}

#[test]
fn testModelTimezoneDefaultToReferenceDateTimezoneIfProvided() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "view_timezone" => "Europe/Berlin",
            "reference_date" => immutable_with_zone("now", "Europe/Berlin"),
            "widget" => "choice",
        ],
    )?;

    assert_identical(
        &Value::from("Europe/Berlin"),
        &form.get_config().get_option("model_timezone", Value::Null),
    );
    Ok(())
}

#[test]
fn testViewTimezoneDefaultsToModelTimezoneIfProvided() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr!["model_timezone" => "Europe/Berlin", "widget" => "choice"],
    )?;

    assert_identical(
        &Value::from("Europe/Berlin"),
        &form.get_config().get_option("view_timezone", Value::Null),
    );
    Ok(())
}

/// `$view[$name]->vars['choice_translation_domain']` of the fields
/// `names`.
fn choice_translation_domains(options: PhpArray, names: &[&str]) -> Result<Vec<Value>, Error> {
    let view = view(options)?;
    Ok(names
        .iter()
        .map(|name| var(&child(&view, name), "choice_translation_domain"))
        .collect())
}

#[test]
fn testPassDefaultChoiceTranslationDomain() -> Result<(), Error> {
    let domains = choice_translation_domains(arr!["widget" => "choice"], &["hour", "minute"])?;

    assert_identical(&Value::Bool(false), &domains[0]);
    assert_identical(&Value::Bool(false), &domains[1]);
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsString() -> Result<(), Error> {
    let domains = choice_translation_domains(
        arr![
            "choice_translation_domain" => "messages",
            "with_seconds" => true,
            "widget" => "choice",
        ],
        &["hour", "minute", "second"],
    )?;

    assert_identical(&Value::from("messages"), &domains[0]);
    assert_identical(&Value::from("messages"), &domains[1]);
    assert_identical(&Value::from("messages"), &domains[2]);
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsArray() -> Result<(), Error> {
    let domains = choice_translation_domains(
        arr![
            "choice_translation_domain" => arr!["hour" => "foo", "second" => "test"],
            "with_seconds" => true,
            "widget" => "choice",
        ],
        &["hour", "minute", "second"],
    )?;

    assert_identical(&Value::from("foo"), &domains[0]);
    assert_identical(&Value::Bool(false), &domains[1]);
    assert_identical(&Value::from("test"), &domains[2]);
    Ok(())
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    let view = Value::from(arr!["hour" => "", "minute" => ""]);

    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &view)
}

#[test]
fn testSubmitNullUsesDefaultEmptyData() -> Result<(), Error> {
    let (empty_data, expected_data) = (Value::from(PhpArray::new()), Value::Null);
    let form = create(
        Value::Null,
        arr!["empty_data" => empty_data, "widget" => "choice"],
    )?;
    form.submit(Value::Null, true)?;

    // view transformer writes back empty strings in the view data
    assert_identical(
        &Value::from(arr!["hour" => "", "minute" => ""]),
        &form.get_view_data()?,
    );
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

#[test]
fn testArrayTimeWithReferenceDoesNotUseReferenceTimeOnZero() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "Europe/Berlin",
            "reference_date" => immutable_with_zone("01-01-2021 12:34:56", "UTC"),
            "input" => "array",
            "widget" => "choice",
        ],
    )?;

    let input = Value::from(arr!["hour" => "0", "minute" => "0"]);
    form.submit(input.clone(), true)?;

    assert_equals(
        &Value::from(arr!["hour" => "23", "minute" => "0"]),
        &form.get_data()?,
    );
    assert_identical(&input, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testArrayTimeWithReferenceDoesUseReferenceDateOnModelTransform() -> Result<(), Error> {
    let input = Value::from(arr!["hour" => "21", "minute" => "45"]);

    let form = create(
        input.clone(),
        arr![
            "model_timezone" => "UTC",
            "view_timezone" => "Europe/Berlin",
            "reference_date" => immutable_with_zone("01-05-2021 12:34:56", "UTC"),
            "input" => "array",
            "widget" => "choice",
        ],
    )?;

    assert_identical(&input, &form.get_data()?);
    assert_equals(
        &Value::from(arr!["hour" => "23", "minute" => "45"]),
        &form.get_view_data()?,
    );
    Ok(())
}

/// `provideEmptyData()`.
fn provide_empty_data() -> [(&'static str, &'static str, Value); 6] {
    // static fn (FormInterface $form) => $form->getConfig()->getCompound() ? [...] : '21:23'
    let lazy_empty_data = Callable::new(|arguments| {
        let compound = arguments
            .first()
            .and_then(form_of)
            .is_some_and(|form| form.get_config().get_compound());
        Ok(if compound {
            Value::from(arr!["hour" => "21", "minute" => "23"])
        } else {
            Value::from("21:23")
        })
    })
    .to_value();

    [
        ("Simple field", "single_text", Value::from("21:23")),
        (
            "Compound text field",
            "text",
            Value::from(arr!["hour" => "21", "minute" => "23"]),
        ),
        (
            "Compound choice field",
            "choice",
            Value::from(arr!["hour" => "21", "minute" => "23"]),
        ),
        ("Simple field lazy", "single_text", lazy_empty_data.clone()),
        ("Compound text field lazy", "text", lazy_empty_data.clone()),
        ("Compound choice field lazy", "choice", lazy_empty_data),
    ]
}

#[test]
fn testSubmitNullUsesDateEmptyData() -> Result<(), Error> {
    // \DateTime::createFromFormat('Y-m-d H:i', '1970-01-01 21:23')
    let expected_data = DateTime::object(
        DateTimeImmutable::new("1970-01-01 21:23", Some(&date_default_timezone_get())).unwrap(),
    );
    for (name, widget, empty_data) in provide_empty_data() {
        let form = create(
            Value::Null,
            arr!["widget" => widget, "empty_data" => empty_data.clone()],
        )?;
        form.submit(Value::Null, true)?;

        let empty_data = match Callable::from_value(&empty_data) {
            Some(closure) => closure.call(&[form_object(&form)])?,
            None => empty_data,
        };
        assert!(empty_data.identical(&form.get_view_data()?), "{name}");
        assert_date_equals(&expected_data, &form.get_norm_data()?);
        assert_date_equals(&expected_data, &form.get_data()?);
    }
    Ok(())
}

#[test]
fn testDateTimeInputTimezoneNotMatchingModelTimezone() {
    assert_logic(
        &timezone_mismatch("DateTime", "UTC", "Europe/Berlin"),
        create(
            date_time_with_zone("now", "UTC"),
            arr!["model_timezone" => "Europe/Berlin"],
        ),
    );
}

#[test]
fn testDateTimeImmutableInputTimezoneNotMatchingModelTimezone() {
    assert_logic(
        &timezone_mismatch("DateTimeImmutable", "UTC", "Europe/Berlin"),
        create(
            immutable_with_zone("now", "UTC"),
            arr![
                "input" => "datetime_immutable",
                "model_timezone" => "Europe/Berlin",
            ],
        ),
    );
}

#[test]
fn testUtcEquivalentTimezoneIsAccepted() -> Result<(), Error> {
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
fn testZeroOffsetRegionalTimezoneIsRejected() {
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
