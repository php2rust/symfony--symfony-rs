//! Port of Extension/Core/Type/DateTimeTypeTest.php, with the tests it
//! inherits from `BaseTypeTestCase`.
//!
//! Upstream: symfony/form Tests/Extension/Core/Type/DateTimeTypeTest.php

use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::date::{DateTimeImmutable, date_default_timezone_get};
use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::IntlDateFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::callable::Callable;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::extension::core::types::date_time_type;
use php2rs_rustfony_form::form_interface::{form_object, form_of};
use php2rs_rustfony_form::{FormRef, FormViewRef};
use symfony_clock::DatePoint;

use super::base_type_test_case::{self as base, Case, assert_identical, child, var};
use super::date_types_common::{
    ZERO_OFFSET_REGIONAL_TIMEZONES, assert_logic, date_time_with_zone, error_bubbles_up, has_var,
    immutable_with_zone, timezone_mismatch, utc_equivalent_timezones,
};
use crate::common::assert_equals;
use crate::extension::core::data_transformer::date_time_test_case::{
    assert_date_equals, date, date_time, zone,
};

/// `getTestOptions()`.
fn test_options() -> PhpArray {
    arr!["widget" => "choice"]
}

const CASE: Case = Case {
    tested_type: date_time_type::CLASS,
    test_options,
};

/// `setUp()`: the default locale is `en`.
fn set_up() {
    Locale::set_default("en");
}

/// `$this->factory->create(static::TESTED_TYPE, $data, $options)`.
fn create(data: Value, options: PhpArray) -> Result<FormRef, Error> {
    set_up();
    base::factory().create(CASE.tested_type, data, options)
}

/// `$this->factory->create(static::TESTED_TYPE, null, $options)->createView()`.
fn view(options: PhpArray) -> Result<FormViewRef, Error> {
    create(Value::Null, options)?.create_view(None)
}

/// A UTC form of choice widgets for the year 2010, of the input `input`
/// and the other options `options`.
fn choices_2010(input: &str, options: &PhpArray) -> Result<FormRef, Error> {
    let mut all = arr![
        "model_timezone" => "UTC",
        "view_timezone" => "UTC",
        "date_widget" => "choice",
        "years" => list![2010],
        "time_widget" => "choice",
        "input" => input,
    ];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    create(Value::Null, all)
}

/// The submitted date 2010-06-02 and the time `time`.
fn june_second(time: PhpArray) -> Value {
    Value::from(arr![
        "date" => arr!["day" => "2", "month" => "6", "year" => "2010"],
        "time" => time,
    ])
}

/// `['hour' => '3', 'minute' => '4']`.
fn three_four() -> PhpArray {
    arr!["hour" => "3", "minute" => "4"]
}

#[test]
fn testSubmitDateTime() -> Result<(), Error> {
    let form = choices_2010("datetime", &PhpArray::new())?;

    form.submit(june_second(three_four()), true)?;

    assert_date_equals(&date_time("2010-06-02 03:04:00 UTC"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitDatePoint() -> Result<(), Error> {
    let form = choices_2010("date_point", &PhpArray::new())?;

    let input = june_second(three_four());
    form.submit(input.clone(), true)?;

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DatePoint>().is_some())
    );
    let date_point = DatePoint::create_from_interface(&date("2010-06-02 03:04:00 UTC"));
    assert_equals(&Value::new_object(date_point), &data);
    assert_equals(&input, &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDateTimeImmutable() -> Result<(), Error> {
    let form = choices_2010("datetime_immutable", &PhpArray::new())?;

    form.submit(june_second(three_four()), true)?;

    assert_date_equals(
        &Value::new_object(date("2010-06-02 03:04:00 UTC")),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitString() -> Result<(), Error> {
    let form = choices_2010("string", &PhpArray::new())?;

    form.submit(june_second(three_four()), true)?;

    assert_equals(&Value::from("2010-06-02 03:04:00"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitTimestamp() -> Result<(), Error> {
    let form = choices_2010("timestamp", &PhpArray::new())?;

    form.submit(june_second(three_four()), true)?;

    assert_equals(
        &Value::Int(date("2010-06-02 03:04:00 UTC").get_timestamp()),
        &form.get_data()?,
    );
    Ok(())
}

#[test]
fn testSubmitWithoutMinutes() -> Result<(), Error> {
    let form = choices_2010("datetime", &arr!["with_minutes" => false])?;

    form.set_data(date_time_with_zone("now", "UTC"))?;

    form.submit(june_second(arr!["hour" => "3"]), true)?;

    assert_date_equals(&date_time("2010-06-02 03:00:00 UTC"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitWithSeconds() -> Result<(), Error> {
    let form = choices_2010("datetime", &arr!["with_seconds" => true])?;

    form.set_data(date_time_with_zone("now", "UTC"))?;

    form.submit(
        june_second(arr!["hour" => "3", "minute" => "4", "second" => "5"]),
        true,
    )?;

    assert_date_equals(&date_time("2010-06-02 03:04:05 UTC"), &form.get_data()?);
    Ok(())
}

#[test]
fn testSubmitDifferentTimezones() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "model_timezone" => "America/New_York",
            "view_timezone" => "Pacific/Tahiti",
            "date_widget" => "choice",
            "years" => list![2010],
            "time_widget" => "choice",
            "input" => "string",
            "with_seconds" => true,
        ],
    )?;

    let date_time = date("2010-06-02 03:04:05 Pacific/Tahiti");
    let int = |format: &str| date_time.format(format).parse::<i64>().unwrap_or(0);
    form.submit(
        Value::from(arr![
            "date" => arr!["day" => int("d"), "month" => int("m"), "year" => int("Y")],
            "time" => arr!["hour" => int("H"), "minute" => int("i"), "second" => int("s")],
        ]),
        true,
    )?;

    let date_time = date_time.set_timezone(&zone("America/New_York"));
    assert_equals(
        &Value::from(date_time.format("Y-m-d H:i:s")),
        &form.get_data()?,
    );
    Ok(())
}

/// A single text form from Tahiti to New York, of the input `input`.
fn tahiti(input: &str) -> Result<FormRef, Error> {
    create(
        Value::Null,
        arr![
            "model_timezone" => "America/New_York",
            "view_timezone" => "Pacific/Tahiti",
            "widget" => "single_text",
            "input" => input,
        ],
    )
}

#[test]
fn testSubmitDifferentTimezonesDateTime() -> Result<(), Error> {
    let form = tahiti("datetime")?;

    let output_time = date("2010-06-02 03:04:00 Pacific/Tahiti");

    form.submit(Value::from("2010-06-02T03:04:00"), true)?;

    let output_time = output_time.set_timezone(&zone("America/New_York"));

    assert_date_equals(&DateTime::object(output_time), &form.get_data()?);
    assert_equals(&Value::from("2010-06-02T03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDifferentTimezonesDateTimeImmutable() -> Result<(), Error> {
    let form = tahiti("datetime_immutable")?;

    let output_time = date("2010-06-02 03:04:00 Pacific/Tahiti");

    form.submit(Value::from("2010-06-02T03:04:00"), true)?;

    let output_time = output_time.set_timezone(&zone("America/New_York"));

    let data = form.get_data()?;
    assert!(
        data.as_object()
            .is_some_and(|o| o.downcast_ref::<DateTimeImmutable>().is_some())
    );
    assert_date_equals(&Value::new_object(output_time), &data);
    assert_equals(&Value::from("2010-06-02T03:04"), &form.get_view_data()?);
    Ok(())
}

/// A UTC single text form of the string input, with `options`.
fn utc_single_text(options: &PhpArray) -> Result<FormRef, Error> {
    let mut all = arr![
        "model_timezone" => "UTC",
        "view_timezone" => "UTC",
        "input" => "string",
        "widget" => "single_text",
    ];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    create(Value::Null, all)
}

#[test]
fn testSubmitStringSingleText() -> Result<(), Error> {
    let form = utc_single_text(&PhpArray::new())?;

    form.submit(Value::from("2010-06-02T03:04:00"), true)?;

    assert_equals(&Value::from("2010-06-02 03:04:00"), &form.get_data()?);
    assert_equals(&Value::from("2010-06-02T03:04"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitStringSingleTextWithSeconds() -> Result<(), Error> {
    let form = utc_single_text(&arr!["with_seconds" => true])?;

    form.submit(Value::from("2010-06-02T03:04:05"), true)?;

    assert_equals(&Value::from("2010-06-02 03:04:05"), &form.get_data()?);
    assert_equals(&Value::from("2010-06-02T03:04:05"), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitDifferentPattern() -> Result<(), Error> {
    let form = create(
        Value::Null,
        arr![
            "html5" => false,
            "date_format" => "MM*yyyy*dd",
            "date_widget" => "single_text",
            "time_widget" => "single_text",
            "input" => "datetime",
        ],
    )?;

    let date_time = date_time("2010-06-02 03:04");

    form.submit(
        Value::from(arr!["date" => "06*2010*02", "time" => "03:04"]),
        true,
    )?;

    assert_date_equals(&date_time, &form.get_data()?);
    Ok(())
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

    assert_equals(&Value::from("datetime-local"), &var(&view, "type"));
    Ok(())
}

/// `$view[$part][$name]->vars[$var]` of the six fields of a date and
/// time with seconds.
fn field_vars(options: &PhpArray, name: &str) -> Result<[Value; 6], Error> {
    let mut all = arr!["with_seconds" => true, "widget" => "choice"];
    for (key, value) in options.iter() {
        all.insert(key.clone(), value.clone());
    }
    let view = view(all)?;
    let date = child(&view, "date");
    let time = child(&view, "time");
    Ok([
        var(&child(&date, "year"), name),
        var(&child(&date, "month"), name),
        var(&child(&date, "day"), name),
        var(&child(&time, "hour"), name),
        var(&child(&time, "minute"), name),
        var(&child(&time, "second"), name),
    ])
}

/// Asserts each of `actual` is identical to the value of `expected`
/// (`None` is `null`).
#[track_caller]
fn assert_fields(expected: &[Option<Value>; 6], actual: &[Value; 6]) {
    for (expected, actual) in expected.iter().zip(actual) {
        match expected {
            Some(expected) => assert_identical(expected, actual),
            None => assert!(actual.is_null(), "{actual:?}"),
        }
    }
}

/// `Some($text)`.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the expected fields mix `Some` and `None`"
)]
fn some(text: &str) -> Option<Value> {
    Some(Value::from(text))
}

#[test]
fn testPassDefaultPlaceholderToViewIfNotRequired() -> Result<(), Error> {
    let placeholders = field_vars(&arr!["required" => false], "placeholder")?;

    assert_fields(
        &[some(""), some(""), some(""), some(""), some(""), some("")],
        &placeholders,
    );
    Ok(())
}

#[test]
fn testPassNoPlaceholderToViewIfRequired() -> Result<(), Error> {
    let placeholders = field_vars(&arr!["required" => true], "placeholder")?;

    assert_fields(&[None, None, None, None, None, None], &placeholders);
    Ok(())
}

#[test]
fn testPassPlaceholderAsString() -> Result<(), Error> {
    let placeholders = field_vars(&arr!["placeholder" => "Empty"], "placeholder")?;

    assert_fields(
        &[
            some("Empty"),
            some("Empty"),
            some("Empty"),
            some("Empty"),
            some("Empty"),
            some("Empty"),
        ],
        &placeholders,
    );
    Ok(())
}

#[test]
fn testPassPlaceholderAsArray() -> Result<(), Error> {
    let placeholders = field_vars(
        &arr![
            "placeholder" => arr![
                "year" => "Empty year",
                "month" => "Empty month",
                "day" => "Empty day",
                "hour" => "Empty hour",
                "minute" => "Empty minute",
                "second" => "Empty second",
            ],
        ],
        "placeholder",
    )?;

    assert_fields(
        &[
            some("Empty year"),
            some("Empty month"),
            some("Empty day"),
            some("Empty hour"),
            some("Empty minute"),
            some("Empty second"),
        ],
        &placeholders,
    );
    Ok(())
}

/// The partial placeholders of the two `testPassPlaceholderAsPartial*`
/// tests.
fn partial_placeholders(required: bool) -> Result<[Value; 6], Error> {
    field_vars(
        &arr![
            "required" => required,
            "placeholder" => arr![
                "year" => "Empty year",
                "day" => "Empty day",
                "hour" => "Empty hour",
                "second" => "Empty second",
            ],
        ],
        "placeholder",
    )
}

#[test]
fn testPassPlaceholderAsPartialArrayAddEmptyIfNotRequired() -> Result<(), Error> {
    let placeholders = partial_placeholders(false)?;

    assert_fields(
        &[
            some("Empty year"),
            some(""),
            some("Empty day"),
            some("Empty hour"),
            some(""),
            some("Empty second"),
        ],
        &placeholders,
    );
    Ok(())
}

#[test]
fn testPassPlaceholderAsPartialArrayAddNullIfRequired() -> Result<(), Error> {
    let placeholders = partial_placeholders(true)?;

    assert_fields(
        &[
            some("Empty year"),
            None,
            some("Empty day"),
            some("Empty hour"),
            None,
            some("Empty second"),
        ],
        &placeholders,
    );
    Ok(())
}

#[test]
fn testPassHtml5TypeIfSingleTextAndHtml5Format() -> Result<(), Error> {
    let view = view(arr!["widget" => "single_text"])?;

    assert_identical(&Value::from("datetime-local"), &var(&view, "type"));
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

/// `$view->vars['attr']['step']`.
fn step(view: &FormViewRef) -> Option<Value> {
    match var(view, "attr") {
        Value::Array(attr) => attr.get(&Key::from("step")).cloned(),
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
fn testSingleTextWidgetWithCustomNonHtml5Format() -> Result<(), Error> {
    let form = create(
        date_time("2019-02-13 19:12:13"),
        arr![
            "widget" => "single_text",
            "date_format" => i64::from(IntlDateFormatter::SHORT),
            "format" => Value::Null,
            "html5" => false,
        ],
    )?;
    let view = form.create_view(None)?;

    // #^2/13/19, 7:12:13\s+PM$#u
    let value = var(&view, "value");
    let value = value
        .as_string()
        .map_or_else(String::new, |v| v.to_string_lossy().into_owned());
    let rest = value.strip_prefix("2/13/19, 7:12:13").unwrap_or_default();
    let space = rest.strip_suffix("PM").unwrap_or_default();
    assert!(
        !space.is_empty() && space.chars().all(char::is_whitespace),
        "{value}"
    );
    Ok(())
}

/// An error added to the field `name` of a form with `options` bubbles
/// up to the date and time.
fn errors_bubble_up(name: &str, options: PhpArray) -> Result<(), Error> {
    let form = create(Value::Null, options)?;
    error_bubbles_up(&form, name)
}

#[test]
fn testDateTypeChoiceErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("date", arr!["widget" => "choice"])
}

#[test]
fn testDateTypeSingleTextErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up(
        "date",
        arr!["date_widget" => "single_text", "time_widget" => "choice"],
    )
}

#[test]
fn testTimeTypeChoiceErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up("time", arr!["widget" => "choice"])
}

#[test]
fn testTimeTypeSingleTextErrorsBubbleUp() -> Result<(), Error> {
    errors_bubble_up(
        "time",
        arr!["time_widget" => "single_text", "date_widget" => "choice"],
    )
}

#[test]
fn testPassDefaultChoiceTranslationDomain() -> Result<(), Error> {
    let domains = field_vars(&PhpArray::new(), "choice_translation_domain")?;

    let no = || Some(Value::Bool(false));
    assert_fields(&[no(), no(), no(), no(), no(), no()], &domains);
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsString() -> Result<(), Error> {
    let domains = field_vars(
        &arr!["choice_translation_domain" => "messages"],
        "choice_translation_domain",
    )?;

    assert_fields(
        &[
            some("messages"),
            some("messages"),
            some("messages"),
            some("messages"),
            some("messages"),
            some("messages"),
        ],
        &domains,
    );
    Ok(())
}

#[test]
fn testPassChoiceTranslationDomainAsArray() -> Result<(), Error> {
    let domains = field_vars(
        &arr![
            "choice_translation_domain" => arr![
                "year" => "foo",
                "month" => "test",
                "hour" => "foo",
                "second" => "test",
            ],
        ],
        "choice_translation_domain",
    )?;

    let no = || Some(Value::Bool(false));
    assert_fields(
        &[
            some("foo"),
            some("test"),
            no(),
            some("foo"),
            no(),
            some("test"),
        ],
        &domains,
    );
    Ok(())
}

/// The view data of an empty date and time.
fn empty_view_data() -> Value {
    Value::from(arr![
        // View data is an array of choice values array
        "date" => arr!["year" => "", "month" => "", "day" => ""],
        "time" => arr!["hour" => "", "minute" => ""],
    ])
}

#[test]
fn testSubmitNull() -> Result<(), Error> {
    set_up();
    base::test_submit_null(&CASE, &Value::Null, &Value::Null, &empty_view_data())
}

#[test]
fn testSubmitNullWithText() -> Result<(), Error> {
    let form = create(Value::Null, arr!["widget" => "text"])?;
    form.submit(Value::Null, true)?;

    assert!(form.get_data()?.is_null());
    assert!(form.get_norm_data()?.is_null());
    assert_identical(&empty_view_data(), &form.get_view_data()?);
    Ok(())
}

#[test]
fn testSubmitNullWithSingleText() -> Result<(), Error> {
    let form = create(Value::Null, arr!["widget" => "single_text"])?;
    form.submit(Value::Null, true)?;

    assert!(form.get_data()?.is_null());
    assert!(form.get_norm_data()?.is_null());
    Ok(())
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
    assert_identical(&empty_view_data(), &form.get_view_data()?);
    assert_identical(&expected_data, &form.get_norm_data()?);
    assert_identical(&expected_data, &form.get_data()?);
    Ok(())
}

/// The compound empty data of `provideEmptyData()`.
fn compound_empty_data() -> Value {
    Value::from(arr![
        "date" => arr!["year" => "2018", "month" => "11", "day" => "11"],
        "time" => arr!["hour" => "21", "minute" => "23"],
    ])
}

/// `provideEmptyData()`.
fn provide_empty_data() -> [(&'static str, &'static str, Value); 6] {
    // static fn (FormInterface $form) => $form->getConfig()->getCompound() ? [...] : '2018-11-11T21:23'
    let lazy_empty_data = Callable::new(|arguments| {
        let compound = arguments
            .first()
            .and_then(form_of)
            .is_some_and(|form| form.get_config().get_compound());
        Ok(if compound {
            compound_empty_data()
        } else {
            Value::from("2018-11-11T21:23")
        })
    })
    .to_value();

    [
        (
            "Simple field",
            "single_text",
            Value::from("2018-11-11T21:23"),
        ),
        ("Compound text field", "text", compound_empty_data()),
        ("Compound choice field", "choice", compound_empty_data()),
        ("Simple field lazy", "single_text", lazy_empty_data.clone()),
        ("Compound text field lazy", "text", lazy_empty_data.clone()),
        ("Compound choice field lazy", "choice", lazy_empty_data),
    ]
}

#[test]
fn testSubmitNullUsesDateEmptyData() -> Result<(), Error> {
    // \DateTime::createFromFormat('Y-m-d H:i', '2018-11-11 21:23')
    let expected_data = DateTime::object(
        DateTimeImmutable::new("2018-11-11 21:23", Some(&date_default_timezone_get())).unwrap(),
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
fn testSubmitStringWithCustomInputFormat() -> Result<(), Error> {
    let form = utc_single_text(&arr!["input_format" => "d/m/Y H:i:s P"])?;

    form.submit(Value::from("2018-01-14T21:29:00"), true)?;

    assert_identical(
        &Value::from("14/01/2018 21:29:00 +00:00"),
        &form.get_data()?,
    );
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
    set_up();
    base::test_pass_disabled_as_option(&CASE)
}

#[test]
fn testPassIdAndNameToView() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_parent(&CASE)
}

#[test]
fn testPassIdAndNameToViewWithGrandParent() -> Result<(), Error> {
    set_up();
    base::test_pass_id_and_name_to_view_with_grand_parent(&CASE)
}

#[test]
fn testPassTranslationDomainToView() -> Result<(), Error> {
    set_up();
    base::test_pass_translation_domain_to_view(&CASE)
}

#[test]
fn testInheritTranslationDomainFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_translation_domain_from_parent(&CASE)
}

#[test]
fn testPreferOwnTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_translation_domain(&CASE)
}

#[test]
fn testDefaultTranslationDomain() -> Result<(), Error> {
    set_up();
    base::test_default_translation_domain(&CASE)
}

#[test]
fn testPassLabelTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_translation_parameters_to_view(&CASE)
}

#[test]
fn testPassAttrTranslationParametersToView() -> Result<(), Error> {
    set_up();
    base::test_pass_attr_translation_parameters_to_view(&CASE)
}

#[test]
fn testInheritLabelTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_label_translation_parameters_from_parent(&CASE)
}

#[test]
fn testInheritAttrTranslationParametersFromParent() -> Result<(), Error> {
    set_up();
    base::test_inherit_attr_translation_parameters_from_parent(&CASE)
}

#[test]
fn testPreferOwnLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_label_translation_parameters(&CASE)
}

#[test]
fn testPreferOwnAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_prefer_own_attr_translation_parameters(&CASE)
}

#[test]
fn testDefaultLabelTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_label_translation_parameters(&CASE)
}

#[test]
fn testDefaultAttrTranslationParameters() -> Result<(), Error> {
    set_up();
    base::test_default_attr_translation_parameters(&CASE)
}

#[test]
fn testPassLabelToView() -> Result<(), Error> {
    set_up();
    base::test_pass_label_to_view(&CASE)
}

#[test]
fn testPassMultipartFalseToView() -> Result<(), Error> {
    set_up();
    base::test_pass_multipart_false_to_view(&CASE)
}
