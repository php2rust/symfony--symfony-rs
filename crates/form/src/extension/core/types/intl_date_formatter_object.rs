//! `\IntlDateFormatter` as a PHP value: the `formatter` attribute that
//! `DateType` and `TimeType` set on their builder; and `\IntlCalendar`
//! as a PHP value, for their `calendar` option.
//!
//! Upstream: none

use php2rs_compatibility_tools::intl_format::{IntlCalendar, IntlDateFormatter};
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Value};

/// An `\IntlDateFormatter` object, as the `formatter` attribute holds it.
/// The form reads only its pattern after `buildForm()`, and the ICU
/// formatter cannot be shared between threads, so the object keeps the
/// pattern alone.
#[derive(Debug)]
pub struct IntlDateFormatterObject {
    pattern: String,
}

impl IntlDateFormatterObject {
    /// The formatter as a PHP value.
    #[must_use]
    pub fn value(formatter: &IntlDateFormatter) -> Value {
        Value::new_object(Self {
            pattern: formatter.get_pattern().to_owned(),
        })
    }

    /// The formatter that `value` holds, for an object of this type.
    #[must_use]
    pub fn of(value: &Value) -> Option<&Self> {
        value.as_object()?.downcast_ref::<Self>()
    }

    /// `getPattern()`.
    #[must_use]
    pub fn get_pattern(&self) -> String {
        self.pattern.clone()
    }
}

impl PhpObject for IntlDateFormatterObject {
    fn class(&self) -> &'static str {
        "IntlDateFormatter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// An `\IntlGregorianCalendar` object (`\IntlCalendar::createInstance()`).
#[derive(Debug)]
pub struct IntlCalendarObject(IntlCalendar);

impl IntlCalendarObject {
    /// The calendar as a PHP value.
    #[must_use]
    pub fn value(calendar: IntlCalendar) -> Value {
        Value::new_object(Self(calendar))
    }
}

impl PhpObject for IntlCalendarObject {
    fn class(&self) -> &'static str {
        "IntlGregorianCalendar"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn instance_of(&self, class: &str) -> bool {
        class
            .trim_start_matches('\\')
            .eq_ignore_ascii_case("IntlCalendar")
    }
}

/// The calendar that `value` holds, for an [`IntlCalendarObject`].
#[must_use]
pub fn calendar_of(value: &Value) -> Option<IntlCalendar> {
    value
        .as_object()?
        .downcast_ref::<IntlCalendarObject>()
        .map(|calendar| calendar.0.clone())
}
