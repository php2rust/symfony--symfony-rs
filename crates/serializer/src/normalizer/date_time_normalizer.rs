//! Port of Symfony\Component\Serializer\Normalizer\DateTimeNormalizer.php:
//! a `\DateTimeInterface` to a string (or a number) in a format and back.
//!
//! PHP creates any `\DateTimeInterface` class (`new $type(...)`); this
//! port creates `\DateTime`, `\DateTimeImmutable` and subclasses of them
//! that the class table knows ([`DateChild`]), and refuses another class
//! with a `LogicException`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/DateTimeNormalizer.php

use std::collections::BTreeMap;

use php2rs_compatibility_tools::date::object::{DateTime, thrown, zone_of};
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone, FormatError, LastErrors};
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::date_time_zone_normalizer::{deserialization_path, new_date_time_zone};
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::php::date_child::DateChild;
use crate::{Context, Result, SerializerComponent, php};

/// `DateTimeNormalizer::FORMAT_KEY`.
pub const FORMAT_KEY: &str = "datetime_format";
/// `DateTimeNormalizer::TIMEZONE_KEY`.
pub const TIMEZONE_KEY: &str = "datetime_timezone";
/// `DateTimeNormalizer::CAST_KEY`.
pub const CAST_KEY: &str = "datetime_cast";
/// `DateTimeNormalizer::FORCE_TIMEZONE_KEY`.
pub const FORCE_TIMEZONE_KEY: &str = "datetime_force_timezone";

/// `\DateTimeInterface::RFC3339`.
const RFC3339: &str = "Y-m-d\\TH:i:sP";

const DATE_TIME_INTERFACE: &str = "DateTimeInterface";
const DATE_TIME_IMMUTABLE: &str = "DateTimeImmutable";
const DATE_TIME: &str = "DateTime";

/// `DateTimeNormalizer`.
#[derive(Debug, Clone)]
pub struct DateTimeNormalizer {
    default_context: PhpArray,
}

impl Default for DateTimeNormalizer {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

/// `$value` as a string, for a string value.
fn string_of(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.to_string_lossy().into_owned()),
        _ => None,
    }
}

/// `trim($data)`: PHP's default characters.
fn php_trim(data: &str) -> &str {
    data.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// The date class `$type` names, when this port can create it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DateClass {
    Immutable,
    Mutable,
}

impl DateClass {
    const fn name(self) -> &'static str {
        match self {
            Self::Immutable => DATE_TIME_IMMUTABLE,
            Self::Mutable => DATE_TIME,
        }
    }

    /// `new $type(...)`: the date class, or its `subclass`.
    fn value(self, subclass: Option<&str>, date: DateTimeImmutable) -> Value {
        match (self, subclass) {
            (_, Some(subclass)) => DateChild::value(subclass, date, self == Self::Mutable),
            (Self::Immutable, None) => Value::new_object(date),
            (Self::Mutable, None) => DateTime::object(date),
        }
    }
}

impl DateTimeNormalizer {
    /// `DateTimeNormalizer::FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = FORMAT_KEY;
    /// `DateTimeNormalizer::TIMEZONE_KEY`.
    pub const TIMEZONE_KEY: &'static str = TIMEZONE_KEY;
    /// `DateTimeNormalizer::CAST_KEY`.
    pub const CAST_KEY: &'static str = CAST_KEY;
    /// `DateTimeNormalizer::FORCE_TIMEZONE_KEY`.
    pub const FORCE_TIMEZONE_KEY: &'static str = FORCE_TIMEZONE_KEY;

    /// `new DateTimeNormalizer($defaultContext)`.
    pub fn new(default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(Key::from(FORMAT_KEY), Value::from(RFC3339));
        defaults.insert(Key::from(TIMEZONE_KEY), Value::Null);
        defaults.insert(Key::from(CAST_KEY), Value::Null);
        defaults.insert(Key::from(FORCE_TIMEZONE_KEY), Value::Bool(false));
        let mut normalizer = Self {
            default_context: defaults,
        };
        normalizer.set_default_context(default_context);
        normalizer
    }

    /// `setDefaultContext($defaultContext)`.
    pub fn set_default_context(&mut self, default_context: &PhpArray) {
        self.default_context = array_merge(&self.default_context, default_context);
    }

    /// `$context[$key] ?? $this->defaultContext[$key]`.
    fn option<'a>(&'a self, context: &'a Context, key: &str) -> Option<&'a Value> {
        let key = Key::from(key);
        context
            .get(&key)
            .filter(|v| !v.is_null())
            .or_else(|| self.default_context.get(&key))
            .filter(|v| !v.is_null())
    }

    /// `getTimezone($context)`.
    fn get_timezone(&self, context: &Context) -> Result<Option<DateTimeZone>> {
        let Some(value) = self.option(context, TIMEZONE_KEY) else {
            return Ok(None);
        };
        if let Some(zone) = zone_of(value) {
            return Ok(Some(zone));
        }
        let name = php2rs_compatibility_tools::value::ops::to_string(value)
            .map_err(Error::php)?
            .to_string_lossy()
            .into_owned();
        new_date_time_zone(&name).map(Some).map_err(Error::php)
    }

    /// `enforceTimezone($object, $context)`.
    fn enforce_timezone(
        &self,
        date: DateTimeImmutable,
        context: &Context,
    ) -> Result<DateTimeImmutable> {
        let timezone = self.get_timezone(context)?;
        let force = self
            .option(context, FORCE_TIMEZONE_KEY)
            .is_some_and(Value::is_truthy);
        Ok(match timezone {
            Some(zone) if force => date.set_timezone(&zone),
            _ => date,
        })
    }

    /// `$type::createFromFormat($format, $data, $timezone)`.
    fn create_from_format(
        class: DateClass,
        format: &str,
        data: &str,
        timezone: Option<&DateTimeZone>,
    ) -> std::result::Result<std::result::Result<(DateTimeImmutable, LastErrors), LastErrors>, Thrown>
    {
        if data.contains('\0') {
            return Err(Thrown::new(
                "ValueError",
                format!(
                    "{}::createFromFormat(): Argument #2 ($datetime) must not contain any null bytes",
                    class.name()
                ),
                0,
            ));
        }
        match DateTimeImmutable::create_from_format_with_errors(format, data, timezone) {
            Ok(parsed) => Ok(Ok(parsed)),
            Err(FormatError::Failed(errors)) => Ok(Err(errors)),
            Err(FormatError::Date(error)) => Err(thrown(&error)),
        }
    }

    /// `new $type($data, $timezone)`.
    fn construct(
        class: DateClass,
        data: &str,
        timezone: Option<&DateTimeZone>,
    ) -> std::result::Result<DateTimeImmutable, Thrown> {
        if data.contains('\0') {
            return Err(Thrown::new(
                "ValueError",
                format!(
                    "{}::__construct(): Argument #1 ($datetime) must not contain any null bytes",
                    class.name()
                ),
                0,
            ));
        }
        DateTimeImmutable::new(data, timezone).map_err(|error| thrown(&error))
    }

    /// `rejectNonexistentDate($result, $data, $dateTimeFormat, $context)`:
    /// rejects dates that PHP moves to the next month with only a
    /// warning, e.g. February 30th.
    ///
    /// Other warnings, e.g. for leap seconds or for the trailing data
    /// allowed by the "+" format modifier, do not make the input invalid.
    fn reject_nonexistent_date<M: AsRef<str>>(
        warnings: &BTreeMap<usize, M>,
        data: &str,
        date_time_format: Option<&str>,
        context: &Context,
    ) -> Result<()> {
        let lines: Vec<String> = warnings
            .iter()
            .filter(|(_, warning)| warning.as_ref() == "The parsed date was invalid")
            .map(|(position, message)| format!("at position {position}: {}", message.as_ref()))
            .collect();
        if lines.is_empty() {
            return Ok(());
        }
        let using = date_time_format
            .map_or_else(String::new, |format| format!(" using format \"{format}\""));
        Err(Error::for_unexpected_data_type(
            format!(
                "Parsing datetime string \"{data}\"{using} resulted in {} warnings: \n{}",
                lines.len(),
                lines.join("\n")
            ),
            &Value::from(data),
            &["string"],
            deserialization_path(context).as_deref(),
            true,
        ))
    }

    /// The `try` block of `denormalize()`.
    fn denormalize_string(
        &self,
        data: &str,
        class: DateClass,
        subclass: Option<&str>,
        ty: &str,
        context: &Context,
    ) -> std::result::Result<Value, DenormalizeError> {
        let timezone = self
            .get_timezone(context)
            .map_err(DenormalizeError::Serializer)?;
        let context_format = context.get(&Key::from(FORMAT_KEY)).and_then(string_of);

        if let Some(format) = context_format {
            return match Self::create_from_format(class, &format, data, timezone.as_ref())
                .map_err(DenormalizeError::Php)?
            {
                Ok((parsed, last_errors)) => {
                    Self::reject_nonexistent_date(
                        &last_errors.warnings,
                        data,
                        Some(&format),
                        context,
                    )
                    .map_err(DenormalizeError::Serializer)?;
                    Ok(class.value(
                        subclass,
                        self.enforce_timezone(parsed, context)
                            .map_err(DenormalizeError::Serializer)?,
                    ))
                }
                Err(errors) => {
                    let lines: Vec<String> = errors
                        .errors
                        .iter()
                        .map(|(position, message)| format!("at position {position}: {message}"))
                        .collect();
                    Err(DenormalizeError::Serializer(
                        Error::for_unexpected_data_type(
                            format!(
                                "Parsing datetime string \"{data}\" using format \"{format}\" resulted in {} errors: \n{}",
                                errors.error_count,
                                lines.join("\n")
                            ),
                            &Value::from(data),
                            &["string"],
                            deserialization_path(context).as_deref(),
                            true,
                        ),
                    ))
                }
            };
        }

        let default_format = self
            .default_context
            .get(&Key::from(FORMAT_KEY))
            .and_then(string_of);

        if let Some(format) = &default_format
            && let Some((parsed, last_errors)) =
                match Self::create_from_format(class, format, data, timezone.as_ref()) {
                    Ok(parsed) => parsed.ok(),
                    Err(thrown) if php::is_a(&thrown.class, "Exception") => None,
                    Err(thrown) => return Err(DenormalizeError::Php(thrown)),
                }
        {
            Self::reject_nonexistent_date(&last_errors.warnings, data, Some(format), context)
                .map_err(DenormalizeError::Serializer)?;
            return Ok(class.value(
                subclass,
                self.enforce_timezone(parsed, context)
                    .map_err(DenormalizeError::Serializer)?,
            ));
        }

        let constructed =
            Self::construct(class, data, timezone.as_ref()).map_err(DenormalizeError::Php)?;
        let result = php2rs_compatibility_tools::date::date_parse(data);
        // PHP gives the same warning for ordinal dates, e.g. "2020-060", but reads them correctly
        if result.day.is_none_or(|day| day <= 31) {
            Self::reject_nonexistent_date(&result.warnings, data, None, context)
                .map_err(DenormalizeError::Serializer)?;
        }

        if let Some(format) = &default_format
            && context.get(&Key::from(FORMAT_KEY)).is_none()
        {
            symfony_deprecation_contracts::trigger_deprecation(
                b"symfony/serializer",
                b"8.1",
                format!(
                    "Parsing date \"{data}\" for type \"{ty}\" using the loose constructor is deprecated and will throw a \"Symfony\\Component\\Serializer\\Exception\\NotNormalizableValueException\" in 9.0 when it does not match the default format \"{format}\". Either fix the input to match the format, or pass \"{FORMAT_KEY}\" => null in the denormalization context to opt in to the loose parser explicitly."
                )
                .as_bytes(),
            );
        }

        Ok(class.value(
            subclass,
            self.enforce_timezone(constructed, context)
                .map_err(DenormalizeError::Serializer)?,
        ))
    }
}

/// What the `try` block of `denormalize()` throws: a serializer exception
/// goes through, a PHP one (`\Exception|\ValueError`) is wrapped.
enum DenormalizeError {
    Serializer(Error),
    Php(Thrown),
}

impl SupportedTypesInterface for DateTimeNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![
            (DATE_TIME_INTERFACE.to_owned(), Some(true)),
            (DATE_TIME_IMMUTABLE.to_owned(), Some(true)),
            (DATE_TIME.to_owned(), Some(true)),
        ]
    }
}

impl NormalizerInterface for DateTimeNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(mut object) = DateChild::date_of(data) else {
            return Err(Error::invalid_argument(
                "The object must implement the \"\\DateTimeInterface\".",
            ));
        };

        let format = self
            .option(context, FORMAT_KEY)
            .map(|v| php2rs_compatibility_tools::value::ops::to_string(v).map_err(Error::php))
            .transpose()?
            .map_or_else(String::new, |s| s.to_string_lossy().into_owned());
        if let Some(timezone) = self.get_timezone(context)? {
            object = object.set_timezone(&timezone);
        }

        let formatted = object.format(&format);
        let cast = self.option(context, CAST_KEY).and_then(string_of);
        // Before the epoch, negative whole seconds and positive fractions must be added.
        if cast.as_deref() == Some("float")
            && matches!(format.as_str(), "U.u" | "U.v")
            && formatted.starts_with('-')
            && let Some((seconds, fraction)) = formatted.split_once('.')
        {
            let float =
                |text: &str| php2rs_compatibility_tools::value::ops::to_float(&Value::from(text));
            return Ok(Value::Float(
                php2rs_compatibility_tools::value::numeric::round(
                    float(seconds) + float(&format!("0.{fraction}")),
                    i64::try_from(fraction.len()).unwrap_or(i64::MAX),
                ),
            ));
        }

        let formatted = Value::from(formatted);
        Ok(match cast.as_deref() {
            Some("int") => Value::Int(php2rs_compatibility_tools::value::ops::to_int(&formatted)),
            Some("float") => {
                Value::Float(php2rs_compatibility_tools::value::ops::to_float(&formatted))
            }
            _ => formatted,
        })
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(DateChild::date_of(data).is_some())
    }
}

/// `$data` as the `U.u` (6 digits) or `U.v` (3 digits) format reads it.
fn timestamp(data: f64, digits: usize) -> String {
    let text = format!("{data:.digits$}");
    // PHP reads "-1.250000" as -1 + 0.25, so -1.25 must be written "-2.750000".
    if let Some((seconds, fraction)) = text.split_once('.')
        && text.starts_with('-')
        && let Ok(seconds) = seconds.parse::<f64>()
        && let Ok(fraction @ 1..) = fraction.parse::<u32>()
    {
        let fraction = 10_u32.pow(u32::try_from(digits).unwrap_or(0)) - fraction;
        return format!("{:.0}.{fraction:0digits$}", seconds - 1.0);
    }
    text
}

impl DenormalizerInterface for DateTimeNormalizer {
    fn denormalize(
        &self,
        data: Value,
        ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let mut data = data;
        let format = self.option(context, FORMAT_KEY).and_then(string_of);
        // Encoders like CSV and XML return the numbers written with the "float" cast as strings
        if matches!(data, Value::String(_))
            && matches!(format.as_deref(), Some("U.u" | "U.v"))
            && self
                .option(context, CAST_KEY)
                .and_then(string_of)
                .as_deref()
                == Some("float")
            && crate::php::is_numeric(&data)
        {
            data = Value::Float(php2rs_compatibility_tools::value::ops::to_float(&data));
        }
        if matches!(data, Value::Int(_) | Value::Float(_)) {
            match format.as_deref() {
                Some("U") => {
                    data = Value::from(
                        php2rs_compatibility_tools::value::ops::to_int(&data).to_string(),
                    );
                }
                Some("U.u") => {
                    data = Value::from(timestamp(
                        php2rs_compatibility_tools::value::ops::to_float(&data),
                        6,
                    ));
                }
                Some("U.v") => {
                    data = Value::from(timestamp(
                        php2rs_compatibility_tools::value::ops::to_float(&data),
                        3,
                    ));
                }
                _ => {}
            }
        }

        let path = deserialization_path(context);
        let text = match &data {
            Value::String(s) if !php_trim(&s.to_string_lossy()).is_empty() => {
                s.to_string_lossy().into_owned()
            }
            _ => {
                return Err(Error::for_unexpected_data_type(
                    "The data is either not an string, an empty string, or null; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
                    &data,
                    &["string"],
                    path.as_deref(),
                    true,
                ));
            }
        };

        let (class, subclass) = if ty.eq_ignore_ascii_case(DATE_TIME_INTERFACE)
            || ty.eq_ignore_ascii_case(DATE_TIME_IMMUTABLE)
        {
            (DateClass::Immutable, None)
        } else if ty.eq_ignore_ascii_case(DATE_TIME) {
            (DateClass::Mutable, None)
        } else if crate::php::is_a(ty, DATE_TIME_IMMUTABLE) {
            (DateClass::Immutable, Some(ty))
        } else if crate::php::is_a(ty, DATE_TIME) {
            (DateClass::Mutable, Some(ty))
        } else {
            return Err(Error::logic(format!(
                "This port creates only \"DateTime\" and \"DateTimeImmutable\" objects, not \"{ty}\"."
            )));
        };
        let ty = if ty.eq_ignore_ascii_case(DATE_TIME_INTERFACE) {
            DATE_TIME_IMMUTABLE
        } else {
            ty
        };

        match self.denormalize_string(&text, class, subclass, ty, context) {
            Ok(value) => Ok(value),
            Err(DenormalizeError::Serializer(error)) => Err(error),
            Err(DenormalizeError::Php(thrown)) => Err(Error::for_unexpected_data_type(
                thrown.message.to_string_lossy(),
                &data,
                &["string"],
                path.as_deref(),
                false,
            )
            .with_code(thrown.code)
            .with_previous(Error::php(thrown))),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok([DATE_TIME_INTERFACE, DATE_TIME_IMMUTABLE, DATE_TIME]
            .iter()
            .any(|class| class.eq_ignore_ascii_case(ty))
            || crate::php::is_a(ty, DATE_TIME_INTERFACE))
    }
}

impl SerializerComponent for DateTimeNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\DateTimeNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
