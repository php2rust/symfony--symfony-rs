//! Port of Symfony\Component\Console\ArgumentResolver\ValueResolver\DateTimeValueResolver.php:
//! a `\DateTime*` instance as a command input argument or option (a date
//! text, a Unix timestamp or a date object), parsed with an optional
//! `#[MapDateTime(format: ...)]`.
//!
//! PHP knows every class by name. Here `\DateTimeInterface`,
//! `\DateTimeImmutable` and `\DateTime` are built in, and a subclass of
//! `\DateTimeImmutable` (such as `DatePoint`) is declared with
//! [`DateTimeValueResolver::with_class`], which says how to make one of
//! its objects from a date.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console ArgumentResolver/ValueResolver/DateTimeValueResolver.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, FormatError, date_parse,
};
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_INT, filter_var};
use php2rs_compatibility_tools::value::{Thrown, Value, php_array};
use symfony_clock::PsrClockInterface;

use super::input_file_value_resolver::is_missing;
use super::value_resolver_interface::ValueResolverInterface;
use crate::attribute::argument::Argument;
use crate::attribute::map_date_time::MapDateTime;
use crate::attribute::option::Option as OptionAttribute;
use crate::attribute::reflection::reflection_member::ReflectionMember;
use crate::exception::{ConsoleError, Result};
use crate::input::input::Input;

const DATE_TIME_INTERFACE: &str = "DateTimeInterface";
const DATE_TIME_IMMUTABLE: &str = "DateTimeImmutable";
const DATE_TIME: &str = "DateTime";

/// Makes an object of a declared `\DateTimeImmutable` subclass from a
/// date (`$class::createFromInterface($date)`).
pub type DateClassFactory = Arc<dyn Fn(DateTimeImmutable) -> Value + Send + Sync>;

/// The `?ClockInterface $clock` the resolver takes.
pub type ResolverClock = Arc<dyn PsrClockInterface>;

/// `DateTimeValueResolver`.
#[derive(Clone, Default)]
pub struct DateTimeValueResolver {
    clock: Option<ResolverClock>,
    classes: HashMap<String, (String, DateClassFactory)>,
}

impl fmt::Debug for DateTimeValueResolver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DateTimeValueResolver")
            .field("clock", &self.clock)
            .field("classes", &self.classes.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// The class to make: a built-in one or a declared subclass.
enum DateClass<'a> {
    Immutable,
    Mutable,
    Declared(&'a str, &'a DateClassFactory),
}

impl DateClass<'_> {
    fn name(&self) -> &str {
        match self {
            Self::Immutable => DATE_TIME_IMMUTABLE,
            Self::Mutable => DATE_TIME,
            Self::Declared(name, _) => name,
        }
    }

    fn object(&self, date: DateTimeImmutable) -> Value {
        match self {
            Self::Immutable => Value::new_object(date),
            Self::Mutable => DateTime::object(date),
            Self::Declared(_, factory) => factory(date),
        }
    }
}

/// A date error as the exception PHP throws.
fn date_error(error: &DateError) -> ConsoleError {
    ConsoleError::Thrown(php2rs_compatibility_tools::date::object::thrown(error))
}

/// `(array) $value`.
fn to_list(value: Value) -> Vec<Value> {
    match value {
        Value::Null => Vec::new(),
        Value::Array(array) => array.values().cloned().collect(),
        other => vec![other],
    }
}

impl DateTimeValueResolver {
    /// `DateTimeValueResolver::class`.
    pub const CLASS: &'static str =
        "Symfony\\Component\\Console\\ArgumentResolver\\ValueResolver\\DateTimeValueResolver";

    /// `new DateTimeValueResolver($clock)`.
    pub fn new(clock: Option<ResolverClock>) -> Self {
        Self {
            clock,
            classes: HashMap::new(),
        }
    }

    /// Declares `class`, a subclass of `\DateTimeImmutable`, and how to
    /// make one of its objects from a date.
    #[must_use]
    pub fn with_class(mut self, class: &str, factory: DateClassFactory) -> Self {
        let class = class.trim_start_matches('\\');
        self.classes
            .insert(class.to_ascii_lowercase(), (class.to_owned(), factory));
        self
    }

    /// `is_a($type, \DateTimeInterface::class, true)`, and the class to
    /// make (`\DateTimeImmutable` for `\DateTimeInterface`).
    fn date_class(&self, type_name: &str) -> Option<DateClass<'_>> {
        let type_name = type_name.trim_start_matches('\\');
        if type_name.eq_ignore_ascii_case(DATE_TIME_INTERFACE)
            || type_name.eq_ignore_ascii_case(DATE_TIME_IMMUTABLE)
        {
            return Some(DateClass::Immutable);
        }
        if type_name.eq_ignore_ascii_case(DATE_TIME) {
            return Some(DateClass::Mutable);
        }
        self.classes
            .get(&type_name.to_ascii_lowercase())
            .map(|(name, factory)| DateClass::Declared(name, factory))
    }

    fn clock_now(&self) -> Option<DateTimeImmutable> {
        self.clock.as_ref().map(|clock| clock.now())
    }

    /// `resolveDate()`.
    fn resolve_date(
        &self,
        value: Value,
        class: &DateClass<'_>,
        format: Option<&str>,
        argument_name: &str,
        member: &ReflectionMember<'_>,
    ) -> Result<Value> {
        if let Value::Object(object) = &value
            && object.instance_of(DATE_TIME_INTERFACE)
        {
            if object.instance_of(class.name()) {
                return Ok(value);
            }
            let date = date_of(&value).ok_or_else(|| {
                ConsoleError::Thrown(Thrown::new(
                    "LogicException",
                    format!("Cannot read the date of a \"{}\" object.", object.class()),
                    0,
                ))
            })?;
            return Ok(class.object(date));
        }

        let text = value.to_php_string().ok_or_else(|| {
            ConsoleError::Thrown(Thrown::new(
                "TypeError",
                format!(
                    "{}::__construct(): Argument #1 ($datetime) must be of type string, {} given",
                    class.name(),
                    value.debug_type()
                ),
                0,
            ))
        })?;
        let mut text = text.to_string_lossy().into_owned();

        let clock_now = self.clock_now();
        let zone = clock_now.as_ref().map(DateTimeImmutable::get_timezone);
        let date = if let Some(format) = format {
            create_from_format(format, &text, zone.as_ref())
                .or_else(|e| match e {
                    // A text this port does not read is not PHP's exception.
                    FormatError::Date(e @ DateError::Unsupported(_)) => Err(date_error(&e)),
                    _ => Ok(None),
                })?
                .filter(|(_, warnings)| *warnings == 0)
                .map(|(date, _)| date)
        } else {
            let options = Value::Array(php_array! { "options" => php_array! { "min_range" => 0 } });
            if filter_var(&Value::string(text.as_str()), FILTER_VALIDATE_INT, &options)
                .is_ok_and(|valid| !matches!(valid, Value::Bool(false)))
            {
                text = format!("@{text}");
            }
            match DateTimeImmutable::new(&text, zone.as_ref()) {
                Ok(date) => (!is_nonexistent_date(&text)).then_some(date),
                // A text this port does not read is not PHP's exception.
                Err(e @ DateError::Unsupported(_)) => return Err(date_error(&e)),
                Err(_) => None,
            }
        };

        let Some(date) = date else {
            let expected = format
                .filter(|f| !f.is_empty() && *f != "0")
                .map_or_else(String::new, |format| {
                    format!(" Expected format: \"{format}\".")
                });
            let mut message = format!(
                "Invalid date given for {} \"${argument_name}\".{expected}",
                member.get_member_name()
            );
            if member.is_parameter() {
                message.push_str(
                    " Use #[MapDateTime(format: 'your-format')] to specify a custom format.",
                );
            }

            return Err(ConsoleError::Thrown(Thrown::new(
                "RuntimeException",
                message,
                0,
            )));
        };

        let date = match &clock_now {
            Some(now) => fill_from_clock(now, date, &text, format)?,
            None => Some(date),
        };
        // `createFromFormat()` in fillFromClock() can give `false`.
        Ok(date.map_or(Value::Bool(false), |date| class.object(date)))
    }
}

/// Whether the text names a day that its month does not have (30
/// February), which the constructor moves to the next month.
fn is_nonexistent_date(text: &str) -> bool {
    let parsed = date_parse(text);
    parsed
        .warnings
        .values()
        .any(|warning| *warning == "The parsed date was invalid")
        && parsed.year.is_some()
        && parsed.day.is_none_or(|day| day <= 31)
}

/// Takes the fields that $value leaves out from the clock instead of from
/// the system time.
fn fill_from_clock(
    clock_now: &DateTimeImmutable,
    date: DateTimeImmutable,
    value: &str,
    format: Option<&str>,
) -> Result<Option<DateTimeImmutable>> {
    let now = clock_now.set_timezone(&date.get_timezone());

    if let Some(format) = format {
        // createFromFormat() takes the fields that $format does not parse from the system time, so we prepend them from the clock
        let parsed = parsed_format_fields(format);
        let mut now_format = String::new();
        let mut now_value = String::new();

        for (set, char) in parsed.iter().zip(["Y", "m", "d", "H", "i", "s"]) {
            if !set {
                now_format.push_str(char);
                now_format.push('-');
                now_value.push_str(&now.format(char));
                now_value.push('-');
            }
        }

        if now_format.is_empty() {
            return Ok(Some(date));
        }
        now_format.push_str(format);
        now_value.push_str(value);
        return create_from_format(&now_format, &now_value, Some(&date.get_timezone()))
            .map(|created| created.map(|(created, _)| created))
            .map_err(|e| match e {
                FormatError::Failed(_) => ConsoleError::Thrown(Thrown::new("Error", "", 0)),
                FormatError::Date(e) => date_error(&e),
            });
    }

    let parsed = date_parse(value);

    // $date does not depend on the system time when $value sets the full date
    if parsed.year.is_some() && parsed.month.is_some() && parsed.day.is_some() {
        return Ok(Some(date));
    }

    // The constructor starts from midnight when $value has a date but no time, and resets the microseconds when $value sets any field. modify() does neither.
    let (now, value) = if parsed.hour.is_none() && (parsed.month.is_some() || parsed.day.is_some())
    {
        (now, format!("midnight {value}"))
    } else if parsed.fraction.is_none() && (parsed.year.is_some() || parsed.hour.is_some()) {
        (now.set_timestamp(now.get_timestamp()), value.to_owned())
    } else {
        (now, value.to_owned())
    };

    now.modify(&value).map(Some).map_err(|e| date_error(&e))
}

/// Which of year, month, day, hour, minute and second
/// `date_parse_from_format($format, $value)` gives (not `false`) for a
/// value that `createFromFormat()` reads: a field its format character
/// reads, every time field once one is read, every field after `U`, `!`
/// or `|`.
fn parsed_format_fields(format: &str) -> [bool; 6] {
    let mut fields = [false; 6];
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            'Y' => fields[0] = true,
            'm' | 'n' | 'F' | 'M' => fields[1] = true,
            'd' | 'j' => fields[2] = true,
            'H' | 'G' | 'i' | 's' | 'u' | 'v' => {
                fields[3] = true;
                fields[4] = true;
                fields[5] = true;
            }
            'U' | '!' | '|' => fields = [true; 6],
            _ => {}
        }
    }
    fields
}

/// `$class::createFromFormat($format, $value, $timezone)` with
/// `getLastErrors()`: `None` for PHP's `false`.
fn create_from_format(
    format: &str,
    value: &str,
    timezone: Option<&DateTimeZone>,
) -> std::result::Result<Option<(DateTimeImmutable, usize)>, FormatError> {
    match DateTimeImmutable::create_from_format_with_errors(format, value, timezone) {
        Ok((date, errors)) => Ok(Some((date, errors.warning_count))),
        Err(FormatError::Failed(_)) => Ok(None),
        Err(e @ FormatError::Date(_)) => Err(e),
    }
}

/// The value of the argument or the option the member names: with its
/// `#[MapDateTime]`, its `#[Argument]` or `#[Option]`, else its own name.
fn input_value(
    attribute: Option<&MapDateTime>,
    input: &Input,
    member: &ReflectionMember<'_>,
) -> Result<Value> {
    let argument = |name: &str| {
        if input.has_argument(name) {
            input.get_argument(name)
        } else {
            Ok(Value::Null)
        }
    };
    let option = |name: &str| {
        if input.has_option(name) {
            input.get_option(name)
        } else {
            Ok(Value::Null)
        }
    };

    if let Some(name) = attribute.and_then(|a| a.argument.as_deref()) {
        return argument(name);
    }
    if let Some(name) = attribute.and_then(|a| a.option.as_deref()) {
        return option(name);
    }
    if let Some(attribute) = Argument::try_from(member)? {
        return argument(&attribute.name);
    }
    if let Some(attribute) = OptionAttribute::try_from(member)? {
        return option(&attribute.name);
    }

    let input_name = member.get_input_name();
    if input.has_argument(&input_name) {
        input.get_argument(&input_name)
    } else {
        option(&input_name)
    }
}

impl ValueResolverInterface for DateTimeValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        argument_name: &str,
        input: &Input,
        member: &ReflectionMember<'_>,
    ) -> Result<Vec<Value>> {
        // A `\ReflectionNamedType` (`T` or `?T`).
        let Some(class) = member.get_type_name().and_then(|t| self.date_class(t)) else {
            return Ok(Vec::new());
        };

        let attribute = member
            .parameter()
            .attributes
            .iter()
            .find_map(MapDateTime::of)
            .cloned();
        let format = attribute.as_ref().and_then(|a| a.format.clone());

        let mut value = input_value(attribute.as_ref(), input, member)?;

        if member.is_variadic() {
            return to_list(value)
                .into_iter()
                .map(|value| {
                    self.resolve_date(value, &class, format.as_deref(), argument_name, member)
                })
                .collect();
        }

        if is_missing(&value) {
            if member.is_nullable() {
                return Ok(vec![Value::Null]);
            }
            match self.clock_now() {
                None => return Ok(vec![class.object(DateTimeImmutable::now())]),
                Some(now) => value = Value::new_object(now),
            }
        }

        Ok(vec![self.resolve_date(
            value,
            &class,
            format.as_deref(),
            argument_name,
            member,
        )?])
    }
}
