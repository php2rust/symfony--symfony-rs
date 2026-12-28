//! Helpers that the date and time type tests share: the PHPUnit
//! assertions they use and the data providers they repeat.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::DateTime;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_form::choice_list::view::ChoiceView;
use php2rs_rustfony_form::exception::Error;
use php2rs_rustfony_form::form_error::FormError;
use php2rs_rustfony_form::{FormRef, FormViewRef};

use super::base_type_test_case::{child, var};
use crate::extension::core::data_transformer::date_time_test_case::{date_time, zone};

const INVALID_OPTIONS: &str =
    "Symfony\\Component\\OptionsResolver\\Exception\\InvalidOptionsException";

/// `new ChoiceView($data, $value, $label)` as a value.
pub fn choice_view(data: impl Into<Value>, value: &str, label: impl Into<Value>) -> Value {
    ChoiceView::new(
        data.into(),
        value,
        label.into(),
        PhpArray::new(),
        PhpArray::new(),
    )
    .object()
}

/// `$view[$name]->vars['choices']`.
pub fn choices(view: &FormViewRef, name: &str) -> Value {
    var(&child(view, name), "choices")
}

/// `$view->vars` has the key `name`.
pub fn has_var(view: &FormViewRef, name: &str) -> bool {
    view.vars().get(&Key::from(name)).is_some()
}

/// `$this->expectException($class)` and, when one is given, the message.
#[track_caller]
pub fn assert_thrown(class: &str, message: Option<&str>, result: Result<FormRef, Error>) {
    match result {
        Err(error) => {
            assert!(error.is_a(class), "{}", error.class_name());
            if let Some(message) = message {
                assert!(error.message.contains(message), "{}", error.message);
            }
        }
        Ok(_) => panic!("expected a {class}"),
    }
}

/// `$this->expectException(InvalidOptionsException::class)`.
#[track_caller]
pub fn assert_invalid_options(message: Option<&str>, result: Result<FormRef, Error>) {
    assert_thrown(INVALID_OPTIONS, message, result);
}

/// `$this->expectException(LogicException::class)` and the message.
#[track_caller]
pub fn assert_logic(message: &str, result: Result<FormRef, Error>) {
    assert_thrown(
        "Symfony\\Component\\Form\\Exception\\LogicException",
        Some(message),
        result,
    );
}

/// `provideCompoundWidgets()`.
pub const COMPOUND_WIDGETS: [&str; 2] = ["text", "choice"];

/// An error added to the field `name` of `form` bubbles up to it.
pub fn error_bubbles_up(form: &FormRef, name: &str) -> Result<(), Error> {
    let error = FormError::message("Invalid!");
    form.offset_get(name)?.add_error(Arc::clone(&error))?;

    assert_eq!(0, form.offset_get(name)?.get_errors(false, true)?.count());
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

/// `new \DateTime($text, new \DateTimeZone($zone))`.
pub fn date_time_with_zone(text: &str, name: &str) -> Value {
    DateTime::object(new_date(text, name))
}

/// `new \DateTimeImmutable($text, new \DateTimeZone($zone))`.
pub fn immutable_with_zone(text: &str, name: &str) -> Value {
    Value::new_object(new_date(text, name))
}

/// The date of `text` in the zone `name`.
fn new_date(text: &str, name: &str) -> DateTimeImmutable {
    match DateTimeImmutable::new(text, Some(&zone(name))) {
        Ok(date) => date,
        Err(error) => panic!("{text}: {error:?}"),
    }
}

/// `provideUtcEquivalentTimezones()`: the name, the input, the date
/// and the model time zone.
pub fn utc_equivalent_timezones() -> [(&'static str, &'static str, Value, &'static str); 6] {
    [
        (
            "DateTime in +00:00 with UTC model timezone",
            "datetime",
            date_time_with_zone("2024-10-28 15:00:00", "+00:00"),
            "UTC",
        ),
        (
            "DateTimeImmutable in +00:00 with UTC model timezone",
            "datetime_immutable",
            immutable_with_zone("2024-10-28 15:00:00", "+00:00"),
            "UTC",
        ),
        (
            "DateTime in Z with UTC model timezone",
            "datetime",
            date_time("2024-10-28T15:00:00Z"),
            "UTC",
        ),
        (
            "DateTime in GMT with UTC model timezone",
            "datetime",
            date_time_with_zone("2024-10-28 15:00:00", "GMT"),
            "UTC",
        ),
        (
            "DateTime in Etc/UTC with UTC model timezone",
            "datetime",
            date_time_with_zone("2024-10-28 15:00:00", "Etc/UTC"),
            "UTC",
        ),
        (
            "DateTime in UTC with +00:00 model timezone",
            "datetime",
            date_time_with_zone("2024-10-28 15:00:00", "UTC"),
            "+00:00",
        ),
    ]
}

/// `provideZeroOffsetRegionalTimezones()`.
pub const ZERO_OFFSET_REGIONAL_TIMEZONES: [&str; 2] = ["Europe/London", "Africa/Abidjan"];

/// The message of the `LogicException` for a date in `timezone` and the
/// model time zone `model_timezone`.
pub fn timezone_mismatch(class: &str, timezone: &str, model_timezone: &str) -> String {
    format!(
        "Using a \"{class}\" instance with a timezone (\"{timezone}\") not matching the configured model timezone \"{model_timezone}\" is not supported."
    )
}
