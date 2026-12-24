//! ext/intl's `MessageFormatter`, `NumberFormatter`, `IntlTimeZone`,
//! `IntlCalendar` (`IntlGregorianCalendar`) and `IntlDateFormatter` as PHP
//! objects, for `IntlCaster`: the getters it calls, on
//! compatibility-tools' php2rust-intl and php2rust-intl-format. They have
//! no properties (as in PHP). `MessageFormatter` keeps its locale and
//! pattern only: it formats nothing.
//!
//! Upstream: none

use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::intl::IntlTimeZone;
use php2rs_compatibility_tools::intl_format::{
    Error, IntlCalendar, IntlDateFormatter, Number, NumberFormatter, TimeZoneRules,
};
use php2rs_compatibility_tools::value as php_value;
use php2rs_compatibility_tools::value::reflection::ClassInfo;
use php2rs_compatibility_tools::value::{PhpArray, PhpObject, Thrown, Value};

/// ICU's `U_ZERO_ERROR`, the error of an object whose last call worked.
const NO_ERROR: &str = "U_ZERO_ERROR";

/// A class without parents.
fn internal(name: &str) -> ClassInfo {
    let mut info = ClassInfo::new(name);
    info.internal = true;
    info
}

static MESSAGE_FORMATTER: LazyLock<ClassInfo> = LazyLock::new(|| internal("MessageFormatter"));
static NUMBER_FORMATTER: LazyLock<ClassInfo> = LazyLock::new(|| internal("NumberFormatter"));
static TIME_ZONE: LazyLock<ClassInfo> = LazyLock::new(|| internal("IntlTimeZone"));
static CALENDAR: LazyLock<ClassInfo> = LazyLock::new(|| internal("IntlCalendar"));
static GREGORIAN_CALENDAR: LazyLock<ClassInfo> = LazyLock::new(|| {
    let mut info = ClassInfo::new("IntlGregorianCalendar").extends(&CALENDAR);
    info.internal = true;
    info
});
static DATE_FORMATTER: LazyLock<ClassInfo> = LazyLock::new(|| internal("IntlDateFormatter"));

/// A port error as PHP's exception; what the port does not write is an
/// `Error` that says so.
fn thrown(error: Error) -> Thrown {
    match error {
        Error::IntlException(message) => Thrown::new("IntlException", message, 0),
        Error::ValueError(message) => Thrown::new("ValueError", message, 0),
        Error::Unsupported(what) => Thrown::new("Error", format!("not supported: {what}"), 0),
    }
}

fn int_argument(arguments: &[Value], at: usize) -> i32 {
    arguments.get(at).map_or(0, |v| {
        i32::try_from(php_value::ops::to_int(v)).unwrap_or(i32::MAX)
    })
}

fn int(value: i32) -> Value {
    Value::Int(i64::from(value))
}

fn text(value: Option<String>) -> Value {
    value.map_or(Value::Bool(false), Value::from)
}

fn object(value: impl PhpObject) -> Value {
    Value::Object(Arc::new(value))
}

/// The methods every intl object answers: `getErrorCode()` (0) and
/// `getErrorMessage()`.
fn no_error(name: &str) -> Option<Value> {
    match name {
        "geterrorcode" => Some(Value::Int(0)),
        "geterrormessage" => Some(Value::from(NO_ERROR)),
        _ => None,
    }
}

/// `new MessageFormatter($locale, $pattern)`.
#[derive(Debug)]
pub struct MessageFormatterObject {
    locale: String,
    pattern: String,
}

impl MessageFormatterObject {
    /// `new MessageFormatter($locale, $pattern)`: the locale as given (ICU
    /// canonicalizes it, which this port does not).
    pub fn new(locale: &str, pattern: &str) -> Self {
        Self {
            locale: locale.to_owned(),
            pattern: pattern.to_owned(),
        }
    }
}

impl PhpObject for MessageFormatterObject {
    fn class(&self) -> &'static str {
        "MessageFormatter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&MESSAGE_FORMATTER)
    }

    fn methods(&self) -> Vec<String> {
        ["getLocale", "getPattern", "getErrorCode", "getErrorMessage"]
            .map(str::to_owned)
            .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        Some(Ok(match name.as_str() {
            "getlocale" => Value::from(self.locale.as_str()),
            "getpattern" => Value::from(self.pattern.as_str()),
            other => no_error(other)?,
        }))
    }
}

/// `new NumberFormatter($locale, $style)`.
#[derive(Debug)]
pub struct NumberFormatterObject(Mutex<NumberFormatter>);

impl NumberFormatterObject {
    /// `new NumberFormatter($locale, $style)`.
    ///
    /// # Errors
    ///
    /// PHP's exceptions, and an `Error` for what the port does not write.
    pub fn new(locale: &str, style: i32) -> Result<Self, Thrown> {
        NumberFormatter::new(Some(locale), style)
            .map(|f| Self(Mutex::new(f)))
            .map_err(thrown)
    }

    fn formatter(&self) -> MutexGuard<'_, NumberFormatter> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl PhpObject for NumberFormatterObject {
    fn class(&self) -> &'static str {
        "NumberFormatter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&NUMBER_FORMATTER)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getLocale",
            "getPattern",
            "getAttribute",
            "getTextAttribute",
            "getSymbol",
            "getErrorCode",
            "getErrorMessage",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let f = self.formatter();
        let name = name.to_ascii_lowercase();
        let result = match name.as_str() {
            "getlocale" => Ok(Value::from(f.locale())),
            "getpattern" => f.pattern().map(Value::from).map_err(thrown),
            "getattribute" => Ok(match f.get_attribute(int_argument(arguments, 0)) {
                None => Value::Bool(false),
                Some(Number::Int(i)) => Value::Int(i),
                Some(Number::Float(x)) => Value::Float(x),
            }),
            "gettextattribute" => f
                .get_text_attribute(int_argument(arguments, 0))
                .map(text)
                .map_err(thrown),
            "getsymbol" => f
                .get_symbol(int_argument(arguments, 0))
                .map(text)
                .map_err(thrown),
            "geterrorcode" => Ok(int(f.get_error_code())),
            "geterrormessage" => Ok(Value::from(f.get_error_message())),
            _ => return None,
        };
        drop(f);
        Some(result)
    }
}

/// An `IntlTimeZone`.
#[derive(Debug)]
pub struct IntlTimeZoneObject(IntlTimeZone);

impl IntlTimeZoneObject {
    /// `IntlTimeZone::createTimeZone($timezoneId)`.
    ///
    /// # Errors
    ///
    /// An `Error` for an ID the port does not read.
    pub fn create_time_zone(id: &str) -> Result<Self, Thrown> {
        IntlTimeZone::create_time_zone(id)
            .map(Self)
            .map_err(|e| Thrown::new("Error", format!("not supported: {e}"), 0))
    }

    fn rules(&self) -> Result<TimeZoneRules, Thrown> {
        TimeZoneRules::of(&self.0).map_err(thrown)
    }
}

impl PhpObject for IntlTimeZoneObject {
    fn class(&self) -> &'static str {
        "IntlTimeZone"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&TIME_ZONE)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getDisplayName",
            "getID",
            "getRawOffset",
            "getDSTSavings",
            "useDaylightTime",
            "getErrorCode",
            "getErrorMessage",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "getdisplayname" => self
                .rules()
                .and_then(|r| r.get_display_name(None).map_err(thrown))
                .map(Value::from),
            "getid" => Ok(Value::from(self.0.get_id())),
            "getrawoffset" => self.rules().map(|r| int(r.get_raw_offset())),
            "getdstsavings" => self.rules().map(|r| int(r.get_dst_savings())),
            "usedaylighttime" => self.rules().map(|r| Value::Bool(r.use_daylight_time())),
            other => Ok(no_error(other)?),
        })
    }
}

/// An `IntlCalendar`: `IntlGregorianCalendar` for the Gregorian one.
#[derive(Debug)]
pub struct IntlCalendarObject(IntlCalendar);

impl IntlCalendarObject {
    /// `IntlCalendar::createInstance($timezone, $locale)`.
    ///
    /// # Errors
    ///
    /// PHP's exceptions, and an `Error` for what the port does not write.
    pub fn create_instance(timezone: Option<&str>, locale: Option<&str>) -> Result<Self, Thrown> {
        IntlCalendar::create_instance(timezone, locale)
            .map(Self)
            .map_err(thrown)
    }
}

impl PhpObject for IntlCalendarObject {
    fn class(&self) -> &'static str {
        if self.0.get_type() == "gregorian" {
            "IntlGregorianCalendar"
        } else {
            "IntlCalendar"
        }
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(if self.0.get_type() == "gregorian" {
            &GREGORIAN_CALENDAR
        } else {
            &CALENDAR
        })
    }

    fn methods(&self) -> Vec<String> {
        [
            "getType",
            "getFirstDayOfWeek",
            "getMinimalDaysInFirstWeek",
            "getRepeatedWallTimeOption",
            "getSkippedWallTimeOption",
            "getTime",
            "inDaylightTime",
            "isLenient",
            "getTimeZone",
            "getErrorCode",
            "getErrorMessage",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let c = &self.0;
        let name = name.to_ascii_lowercase();
        Some(match name.as_str() {
            "gettype" => Ok(Value::from(c.get_type())),
            "getfirstdayofweek" => Ok(int(c.get_first_day_of_week())),
            "getminimaldaysinfirstweek" => Ok(int(c.get_minimal_days_in_first_week())),
            "getrepeatedwalltimeoption" => Ok(int(c.get_repeated_wall_time_option())),
            "getskippedwalltimeoption" => Ok(int(c.get_skipped_wall_time_option())),
            #[expect(
                clippy::cast_precision_loss,
                reason = "milliseconds since the epoch are far below 2^52"
            )]
            "gettime" => Ok(Value::Float(c.get_time() as f64)),
            "indaylighttime" => c.in_daylight_time().map(Value::Bool).map_err(thrown),
            "islenient" => Ok(Value::Bool(c.is_lenient())),
            "gettimezone" => c
                .get_time_zone()
                .map(|z| object(IntlTimeZoneObject(z)))
                .map_err(thrown),
            other => Ok(no_error(other)?),
        })
    }
}

/// `new IntlDateFormatter($locale, $dateType, $timeType)`: what its getters
/// answer, read when it is made (the port's formatter holds ICU4X data that
/// is not `Send`; these objects only answer getters).
#[derive(Debug)]
pub struct IntlDateFormatterObject {
    locale: String,
    pattern: String,
    calendar: Option<i32>,
    time_zone_id: String,
    time_type: i32,
    date_type: i32,
    calendar_object: IntlCalendar,
    time_zone: IntlTimeZone,
}

impl IntlDateFormatterObject {
    /// `new IntlDateFormatter($locale, $dateType, $timeType, $timezone,
    /// $calendar, $pattern)`.
    ///
    /// # Errors
    ///
    /// PHP's exceptions, and an `Error` for what the port does not write.
    pub fn new(
        locale: Option<&str>,
        date_type: i32,
        time_type: i32,
        timezone: Option<&str>,
        calendar: Option<i32>,
        pattern: Option<&str>,
    ) -> Result<Self, Thrown> {
        let f = IntlDateFormatter::new(locale, date_type, time_type, timezone, calendar, pattern)
            .map_err(thrown)?;
        Ok(Self {
            locale: f.get_locale().to_owned(),
            pattern: f.get_pattern().to_owned(),
            calendar: f.get_calendar(),
            time_zone_id: f.get_time_zone_id().to_owned(),
            time_type: f.get_time_type(),
            date_type: f.get_date_type(),
            calendar_object: f.get_calendar_object(),
            time_zone: f.get_time_zone().map_err(thrown)?,
        })
    }
}

impl PhpObject for IntlDateFormatterObject {
    fn class(&self) -> &'static str {
        "IntlDateFormatter"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }

    fn class_info(&self) -> Option<&ClassInfo> {
        Some(&DATE_FORMATTER)
    }

    fn methods(&self) -> Vec<String> {
        [
            "getLocale",
            "getPattern",
            "getCalendar",
            "getTimeZoneId",
            "getTimeType",
            "getDateType",
            "getCalendarObject",
            "getTimeZone",
            "getErrorCode",
            "getErrorMessage",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    fn call_method(&self, name: &str, _arguments: &[Value]) -> Option<Result<Value, Thrown>> {
        let name = name.to_ascii_lowercase();
        Some(Ok(match name.as_str() {
            "getlocale" => Value::from(self.locale.as_str()),
            "getpattern" => Value::from(self.pattern.as_str()),
            "getcalendar" => self.calendar.map_or(Value::Bool(false), int),
            "gettimezoneid" => Value::from(self.time_zone_id.as_str()),
            "gettimetype" => int(self.time_type),
            "getdatetype" => int(self.date_type),
            "getcalendarobject" => object(IntlCalendarObject(self.calendar_object.clone())),
            "gettimezone" => object(IntlTimeZoneObject(self.time_zone.clone())),
            other => no_error(other)?,
        }))
    }
}
