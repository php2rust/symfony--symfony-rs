//! Port of Symfony\Component\HttpKernel\Controller\ArgumentResolver\DateTimeValueResolver.php,
//! with Attribute/MapDateTime.php: a `\DateTimeInterface` controller
//! argument from a request attribute (a date text, a Unix timestamp or a
//! date object), parsed with an optional `#[MapDateTime(format: ...)]`;
//! a 404 when the text is not a date.
//!
//! PHP knows every class by name. Here `\DateTimeInterface`,
//! `\DateTimeImmutable` and `\DateTime` are built in, and a subclass of
//! `\DateTimeImmutable` (such as `DatePoint`) is declared with
//! [`DateTimeValueResolver::with_class`], which says how to make one of
//! its objects from a date.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel Controller/ArgumentResolver/DateTimeValueResolver.php Attribute/MapDateTime.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::date::object::{DateTime, date_of};
use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, FormatError, date_parse,
};
use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_INT, filter_var};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use symfony_clock::PsrClockInterface;
use symfony_http_foundation::request_stack::RequestHandle;

use crate::argument_resolver::{VALUE_RESOLVER_CLASS, ValueResolverInterface};
use crate::controller_metadata::ArgumentMetadata;
use crate::exception::{HttpArgs, HttpException, PhpClass, PhpException, Throwable};

const DATE_TIME_INTERFACE: &str = "DateTimeInterface";
const DATE_TIME_IMMUTABLE: &str = "DateTimeImmutable";
const DATE_TIME: &str = "DateTime";

/// `#[MapDateTime($format, $disabled, $resolver)]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapDateTime {
    /// The `DateTime` format to use, see <https://php.net/datetime.format>.
    pub format: Option<String>,
    /// Whether this value resolver is disabled; this allows to enable a
    /// value resolver globally while disabling it in specific cases.
    pub disabled: bool,
    /// The name of the resolver to use.
    pub resolver: String,
}

impl Default for MapDateTime {
    fn default() -> Self {
        Self {
            format: None,
            disabled: false,
            resolver: DateTimeValueResolver::CLASS.to_owned(),
        }
    }
}

impl MapDateTime {
    /// `Symfony\Component\HttpKernel\Attribute\MapDateTime`.
    pub const CLASS: &'static str = "Symfony\\Component\\HttpKernel\\Attribute\\MapDateTime";

    /// `new MapDateTime($format)`.
    pub fn new(format: Option<&str>) -> Self {
        Self {
            format: format.map(str::to_owned),
            ..Self::default()
        }
    }

    /// As an attribute object.
    pub fn object(self) -> Value {
        Value::Object(Arc::new(self))
    }
}

impl php2rs_compatibility_tools::value::PhpObject for MapDateTime {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn properties(&self) -> PhpArray {
        php_array! {
            "resolver" => Value::string(self.resolver.as_str()),
            "disabled" => Value::Bool(self.disabled),
            "format" => self.format.as_deref().map_or(Value::Null, Value::string),
        }
    }

    fn instance_of(&self, class: &str) -> bool {
        let class = class.trim_start_matches('\\');
        class.eq_ignore_ascii_case(Self::CLASS) || class.eq_ignore_ascii_case(VALUE_RESOLVER_CLASS)
    }
}

/// The `format` of a `MapDateTime` attribute, from the ported struct or
/// another object's properties.
fn format_of(attribute: &Value) -> Option<String> {
    let Value::Object(o) = attribute else {
        return None;
    };
    if let Some(a) = o.downcast_ref::<MapDateTime>() {
        return a.format.clone();
    }
    o.properties()
        .get(&Key::from("format"))
        .and_then(Value::to_php_string)
        .map(|format| format.to_string_lossy().into_owned())
}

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

impl DateTimeValueResolver {
    /// The class name.
    pub const CLASS: &'static str =
        "Symfony\\Component\\HttpKernel\\Controller\\ArgumentResolver\\DateTimeValueResolver";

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

    /// Takes the fields that $value leaves out from the clock instead of
    /// from the system time.
    fn fill_from_clock(
        clock_now: &DateTimeImmutable,
        date: DateTimeImmutable,
        value: &str,
        format: Option<&str>,
    ) -> Result<Option<DateTimeImmutable>, Throwable> {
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
                .map(|created| created.map(|(created, _)| created));
        }

        let parsed = date_parse(value);

        // $date does not depend on the system time when $value sets the full date
        if parsed.year.is_some() && parsed.month.is_some() && parsed.day.is_some() {
            return Ok(Some(date));
        }

        // The constructor starts from midnight when $value has a date but no time, and resets the microseconds when $value sets any field. modify() does neither.
        let (now, value) = if parsed.hour.is_none()
            && (parsed.month.is_some() || parsed.day.is_some())
        {
            (now, format!("midnight {value}"))
        } else if parsed.fraction.is_none() && (parsed.year.is_some() || parsed.hour.is_some()) {
            (now.set_timestamp(now.get_timestamp()), value.to_owned())
        } else {
            (now, value.to_owned())
        };

        now.modify(&value).map(Some).map_err(|e| date_error(&e))
    }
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

/// A date error as the exception PHP throws.
fn date_error(error: &DateError) -> Throwable {
    Arc::new(php2rs_compatibility_tools::date::object::thrown(error))
}

/// `$class::createFromFormat($format, $value, $timezone)` with
/// `getLastErrors()`: `None` for PHP's `false`.
fn create_from_format(
    format: &str,
    value: &str,
    timezone: Option<&DateTimeZone>,
) -> Result<Option<(DateTimeImmutable, usize)>, Throwable> {
    match DateTimeImmutable::create_from_format_with_errors(format, value, timezone) {
        Ok((date, errors)) => Ok(Some((date, errors.warning_count))),
        Err(FormatError::Failed(_)) => Ok(None),
        Err(FormatError::Date(e)) => Err(date_error(&e)),
    }
}

impl ValueResolverInterface for DateTimeValueResolver {
    fn class(&self) -> &str {
        Self::CLASS
    }

    fn resolve(
        &self,
        request: &RequestHandle,
        argument: &ArgumentMetadata,
    ) -> Result<Vec<Value>, Throwable> {
        let name = argument.get_name();
        let Some(class) = argument.get_type().and_then(|t| self.date_class(t)) else {
            return Ok(Vec::new());
        };
        let Some(mut value) = request.with(|r| {
            r.attributes()
                .has(name)
                .then(|| r.attributes().get(name, Value::Null))
        }) else {
            return Ok(Vec::new());
        };

        if value.is_null() || matches!(&value, Value::String(text) if text.is_empty()) {
            if argument.is_nullable() {
                return Ok(vec![Value::Null]);
            }
            match self.clock_now() {
                None => return Ok(vec![class.object(DateTimeImmutable::now())]),
                Some(now) => value = Value::new_object(now),
            }
        }

        if let Value::Object(object) = &value
            && object.instance_of(DATE_TIME_INTERFACE)
        {
            if object.instance_of(class.name()) {
                return Ok(vec![value]);
            }
            let date = date_of(&value).ok_or_else(|| {
                PhpException::new(
                    PhpClass::LogicException,
                    format!("Cannot read the date of a \"{}\" object.", object.class()),
                )
                .throwable()
            })?;
            return Ok(vec![class.object(date)]);
        }

        let text = value.to_php_string().ok_or_else(|| {
            PhpException::new(
                PhpClass::TypeError,
                format!(
                    "{}::__construct(): Argument #1 ($datetime) must be of type string, {} given",
                    class.name(),
                    value.debug_type()
                ),
            )
            .throwable()
        })?;
        let mut text = text.to_string_lossy().into_owned();

        let format = argument
            .get_attributes_of_type(MapDateTime::CLASS, ArgumentMetadata::IS_INSTANCEOF)
            .first()
            .and_then(format_of);

        let clock_now = self.clock_now();
        let zone = clock_now.as_ref().map(DateTimeImmutable::get_timezone);
        let date = if let Some(format) = &format {
            // createFromFormat() throws a \ValueError for a value with a null byte
            if text.contains('\0') {
                None
            } else {
                create_from_format(format, &text, zone.as_ref())?
                    .filter(|(_, warnings)| *warnings == 0)
                    .map(|(date, _)| date)
            }
        } else {
            let options = Value::Array(php_array! { "options" => php_array! { "min_range" => 0 } });
            if filter_var(&Value::string(text.as_str()), FILTER_VALIDATE_INT, &options)
                .is_ok_and(|valid| !matches!(valid, Value::Bool(false)))
            {
                text = format!("@{text}");
            }
            // the parser moves a date that does not exist, like February 29 of
            // a common year, to the next month
            let parsed = date_parse(&text);
            let is_nonexistent = parsed.year.is_some()
                && parsed.day.is_none_or(|day| day <= 31)
                && parsed
                    .warnings
                    .iter()
                    .any(|(_, warning)| *warning == "The parsed date was invalid");
            match DateTimeImmutable::new(&text, zone.as_ref()) {
                Ok(date) => (!is_nonexistent).then_some(date),
                // A text this port does not read is not PHP's exception.
                Err(e @ DateError::Unsupported(_)) => return Err(date_error(&e)),
                Err(_) => None,
            }
        };

        let Some(date) = date else {
            return Err(HttpException::not_found(HttpArgs::message(format!(
                "Invalid date given for parameter \"{name}\"."
            )))
            .throwable());
        };

        let date = match &clock_now {
            Some(now) => Self::fill_from_clock(now, date, &text, format.as_deref())?,
            None => Some(date),
        };
        // `createFromFormat()` in fillFromClock() can give `false`.
        Ok(vec![
            date.map_or(Value::Bool(false), |date| class.object(date)),
        ])
    }
}
