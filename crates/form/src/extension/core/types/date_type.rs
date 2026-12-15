//! Port of Symfony\Component\Form\Extension\Core\Type\DateType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/DateType.php

use std::any::Any;
use std::sync::Arc;

use php_date::object::date_of;
use php_date::{DateTimeImmutable, DateTimeZone};
use php_intl::Locale;
use php_intl_format::{Calendar, IntlDateFormatter};
use php_value::{Key, PhpArray, Value};
use symfony_options_resolver::exception::{Class as ResolverClass, Error as ResolverError};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::intl_date_formatter_object::IntlDateFormatterObject;
use super::{array_option, choice_type, option, resolver_error, text_type};
use crate::callable::Callable;
use crate::exception::{Class, Error};
use crate::extension::core::data_transformer::{
    DatePointToDateTimeTransformer, DateTimeImmutableToDateTimeTransformer,
    DateTimeToArrayTransformer, DateTimeToLocalizedStringTransformer, DateTimeToStringTransformer,
    DateTimeToTimestampTransformer,
};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_event::listener;
use crate::form_interface::{FormRef, form_object, form_of};
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::reversed_transformer::ReversedTransformer;
use crate::{form_events, php};

/// `DateType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateType";

/// `DEFAULT_FORMAT`.
pub const DEFAULT_FORMAT: i32 = IntlDateFormatter::MEDIUM;

/// `HTML5_FORMAT`.
pub const HTML5_FORMAT: &str = "yyyy-MM-dd";

/// `ACCEPTED_FORMATS`.
const ACCEPTED_FORMATS: [i32; 4] = [
    IntlDateFormatter::FULL,
    IntlDateFormatter::LONG,
    IntlDateFormatter::MEDIUM,
    IntlDateFormatter::SHORT,
];

/// `UTC_EQUIVALENT_TIMEZONES`.
pub(crate) const UTC_EQUIVALENT_TIMEZONES: [&str; 18] = [
    "+00:00",
    "Etc/GMT",
    "Etc/GMT+0",
    "Etc/GMT-0",
    "Etc/GMT0",
    "Etc/Greenwich",
    "Etc/UCT",
    "Etc/UTC",
    "Etc/Universal",
    "Etc/Zulu",
    "GMT",
    "GMT0",
    "Greenwich",
    "UCT",
    "UTC",
    "Universal",
    "Z",
    "Zulu",
];

/// The parts of a date.
const PARTS: [&str; 3] = ["year", "month", "day"];

/// `WIDGETS[$widget]`.
fn widget_type(widget: &str) -> Option<&'static str> {
    match widget {
        "text" => Some(text_type::CLASS),
        "choice" => Some(choice_type::CLASS),
        _ => None,
    }
}

/// `DateType`: a date as one text field or as a field per part.
#[derive(Debug, Default, Clone, Copy)]
pub struct DateType;

/// `$options[$name]` as a string.
pub(crate) fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&option(options, name))?
        .to_string_lossy()
        .into_owned())
}

/// `new InvalidOptionsException($message)`.
pub(crate) fn invalid_options(message: &str) -> Error {
    resolver_error(&ResolverError::new(ResolverClass::InvalidOptions, message))
}

/// `$options['calendar'] ?? \IntlDateFormatter::GREGORIAN` as the
/// formatter's calendar.
pub(crate) fn calendar_option(options: &PhpArray) -> Option<Calendar> {
    match option(options, "calendar") {
        Value::Int(kind) => i32::try_from(kind).ok().map(Calendar::Type),
        value => super::intl_date_formatter_object::calendar_of(&value).map(Calendar::Object),
    }
}

/// `$options['model_timezone']` or `$options['view_timezone']`.
pub(crate) fn zone_option(options: &PhpArray, name: &str) -> Result<Option<String>, Error> {
    Ok(match option(options, name) {
        Value::Null => None,
        value => Some(php::string_cast(&value)?.to_string_lossy().into_owned()),
    })
}

/// The `empty_data` of the part `part`: the one of the date, lazily
/// when it is a closure.
pub(crate) fn part_empty_data(empty_data: &Value, part: &'static str) -> Value {
    if let Some(closure) = Callable::from_value(empty_data) {
        // `static fn ($option) => static function (FormInterface $form) use ($emptyData, $option) {...}`
        return Callable::new(move |arguments| {
            let parent = arguments
                .first()
                .and_then(form_of)
                .and_then(|form| form.get_parent());
            let parent = parent.as_ref().map_or(Value::Null, form_object);
            let empty_data = closure.call(&[parent])?;

            Ok(php::isset_offset(&empty_data, &Key::from(part)).unwrap_or_else(|| Value::from("")))
        })
        .to_value();
    }
    php::isset_offset(empty_data, &Key::from(part)).unwrap_or_else(|| Value::from(""))
}

/// A `LogicException` thrown by an options closure.
pub(crate) fn logic_error(message: impl Into<String>) -> ResolverError {
    super::intl_choices::closure_error(&Error::new(crate::exception::Class::Logic, message.into()))
}

/// The options of the part fields of `buildForm()`.
fn part_options(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    widget: &str,
    formatter: &mut IntlDateFormatter,
) -> Result<[PhpArray; 3], Error> {
    // when the form is compound the entries of the array are ignored in favor of children data
    // so we need to handle the cascade setting here
    let empty_data = match builder.get_empty_data() {
        value if !value.is_truthy() => Value::Array(PhpArray::new()),
        value => value,
    };
    let placeholder = array_option(options, "placeholder");
    let choice_translation_domain = array_option(options, "choice_translation_domain");
    let labels = array_option(options, "labels");
    let choices = if widget == "choice" {
        let years = list_years(&array_option(options, "years"))?;
        let months = list_months(&array_option(options, "months"))?;
        let days = list_days(&array_option(options, "days"))?;
        Some([
            format_timestamps(formatter, &['y'], &years)?,
            format_timestamps(formatter, &['M', '|', 'L'], &months)?,
            format_timestamps(formatter, &['d'], &days)?,
        ])
    } else {
        None
    };

    let mut all = [PhpArray::new(), PhpArray::new(), PhpArray::new()];
    for (index, part) in PARTS.into_iter().enumerate() {
        let part_options = &mut all[index];
        part_options.insert("error_bubbling", Value::Bool(true));
        part_options.insert("empty_data", part_empty_data(&empty_data, part));
        for name in ["invalid_message", "invalid_message_parameters"] {
            if !matches!(option(options, name), Value::Null) {
                part_options.insert(name, option(options, name));
            }
        }
        if let Some(choices) = &choices {
            // Only pass a subset of the options to children
            part_options.insert("choices", Value::Array(choices[index].clone()));
            part_options.insert(
                "placeholder",
                placeholder
                    .get(&Key::from(part))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            part_options.insert(
                "choice_translation_domain",
                choice_translation_domain
                    .get(&Key::from(part))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
        }
        // Append generic carry-along options
        for name in ["required", "translation_domain"] {
            part_options.insert(name, option(options, name));
        }
        part_options.insert(
            "label",
            labels.get(&Key::from(part)).cloned().unwrap_or(Value::Null),
        );
    }
    Ok(all)
}

/// The model transformer of the `input` option, shared with `TimeType`
/// and `DateTimeType`: `fields`, `pad` and `reference_date` are the
/// arguments of the `array` input's transformer.
pub(crate) fn add_input_transformer(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    fields: &[&str],
    pad: bool,
    reference_date: Option<DateTimeImmutable>,
) -> Result<(), Error> {
    let model_timezone = zone_option(options, "model_timezone")?;
    let model_timezone = model_timezone.as_deref();
    match string_option(options, "input")?.as_str() {
        "date_point" => {
            builder.add_model_transformer(Arc::new(DatePointToDateTimeTransformer), false)
        }
        "datetime_immutable" => {
            builder.add_model_transformer(Arc::new(DateTimeImmutableToDateTimeTransformer), false)
        }
        "string" => {
            let input_format = string_option(options, "input_format")?;
            builder.add_model_transformer(
                Arc::new(ReversedTransformer::new(Arc::new(
                    DateTimeToStringTransformer::new(
                        model_timezone,
                        model_timezone,
                        Some(&input_format),
                        None,
                    )?,
                ))),
                false,
            )
        }
        "timestamp" => builder.add_model_transformer(
            Arc::new(ReversedTransformer::new(Arc::new(
                DateTimeToTimestampTransformer::new(model_timezone, model_timezone)?,
            ))),
            false,
        ),
        "array" => builder.add_model_transformer(
            Arc::new(ReversedTransformer::new(Arc::new(
                DateTimeToArrayTransformer::new(
                    model_timezone,
                    model_timezone,
                    Some(fields.iter().map(|&f| f.to_owned()).collect()),
                    pad,
                    reference_date,
                )?,
            ))),
            false,
        ),
        _ => Ok(()),
    }
}

/// The `POST_SET_DATA` listener that refuses a date of another time zone
/// than `model_timezone` (unless both are UTC).
pub(crate) fn add_timezone_check(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
) -> Result<(), Error> {
    let input = string_option(options, "input")?;
    let Some(model_timezone) = zone_option(options, "model_timezone")? else {
        return Ok(());
    };
    if !["datetime", "datetime_immutable", "date_point"].contains(&input.as_str()) {
        return Ok(());
    }
    builder.add_event_listener(
        form_events::POST_SET_DATA,
        listener(move |event| {
            let value = event.get_data();
            let Some(date) = date_of(value) else {
                return Ok(());
            };

            let timezone = date.get_timezone().get_name();

            if timezone != model_timezone
                && !(UTC_EQUIVALENT_TIMEZONES.contains(&timezone.as_str())
                    && UTC_EQUIVALENT_TIMEZONES.contains(&model_timezone.as_str()))
            {
                return Err(Error::new(
                    Class::Logic,
                    format!(
                        "Using a \"{}\" instance with a timezone (\"{timezone}\") not matching the configured model timezone \"{model_timezone}\" is not supported.",
                        value.debug_type()
                    ),
                ));
            }
            Ok(())
        }),
        0,
    )
}

impl FormTypeInterface for DateType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let format = option(options, "format");
        let date_format = match format {
            Value::Int(format) => i32::try_from(format).unwrap_or(i32::MAX),
            _ => DEFAULT_FORMAT,
        };
        let time_format = IntlDateFormatter::NONE;
        let calendar = calendar_option(options);
        let pattern = match &format {
            Value::String(pattern) => pattern.to_string_lossy().into_owned(),
            _ => String::new(),
        };

        if !ACCEPTED_FORMATS.contains(&date_format) {
            return Err(invalid_options(
                "The \"format\" option must be one of the IntlDateFormatter constants (FULL, LONG, MEDIUM, SHORT) or a string representing a custom format.",
            ));
        }

        let widget = string_option(options, "widget")?;
        let model_timezone = zone_option(options, "model_timezone")?;
        let view_timezone = zone_option(options, "view_timezone")?;
        if widget == "single_text" {
            if !pattern.is_empty()
                && !pattern.contains('y')
                && !pattern.contains('M')
                && !pattern.contains('d')
            {
                return Err(invalid_options(&format!(
                    "The \"format\" option should contain the letters \"y\", \"M\" or \"d\". Its current value is \"{pattern}\"."
                )));
            }

            builder.add_view_transformer(
                Arc::new(DateTimeToLocalizedStringTransformer::new(
                    model_timezone.as_deref(),
                    view_timezone.as_deref(),
                    Some(date_format),
                    Some(time_format),
                    calendar,
                    Some(&pattern),
                )?),
                false,
            )?;
        } else {
            if !pattern.is_empty()
                && (!pattern.contains('y') || !pattern.contains('M') || !pattern.contains('d'))
            {
                return Err(invalid_options(&format!(
                    "The \"format\" option should contain the letters \"y\", \"M\" and \"d\". Its current value is \"{pattern}\"."
                )));
            }

            let locale = Locale::get_default();
            let pattern = Some(pattern.as_str());
            let mut formatter = match calendar {
                Some(Calendar::Object(calendar)) => IntlDateFormatter::new_with_calendar(
                    Some(&locale),
                    date_format,
                    time_format,
                    None,
                    calendar,
                    pattern,
                ),
                Some(Calendar::Type(kind)) => IntlDateFormatter::new(
                    Some(&locale),
                    date_format,
                    time_format,
                    None,
                    Some(kind),
                    pattern,
                ),
                None => IntlDateFormatter::new(
                    Some(&locale),
                    date_format,
                    time_format,
                    None,
                    Some(IntlDateFormatter::GREGORIAN),
                    pattern,
                ),
            }
            .map_err(php::intl_error)?;

            formatter.set_lenient(false);

            let [year_options, month_options, day_options] =
                part_options(builder, options, &widget, &mut formatter)?;
            let type_ = widget_type(&widget);
            builder.add(BuilderChild::from("year"), type_, year_options)?;
            builder.add(BuilderChild::from("month"), type_, month_options)?;
            builder.add(BuilderChild::from("day"), type_, day_options)?;
            builder.add_view_transformer(
                Arc::new(DateTimeToArrayTransformer::new(
                    model_timezone.as_deref(),
                    view_timezone.as_deref(),
                    Some(PARTS.map(ToOwned::to_owned).to_vec()),
                    false,
                    None,
                )?),
                false,
            )?;
            builder.set_attribute("formatter", IntlDateFormatterObject::value(&formatter))?;
        }

        add_input_transformer(builder, options, &PARTS, false, None)?;
        add_timezone_check(builder, options)
    }

    fn finish_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let format = option(options, "format");
        let html5_format =
            matches!(&format, Value::String(f) if f.as_bytes() == HTML5_FORMAT.as_bytes());
        let config = form.get_config();
        let formatter = config.get_attribute("formatter", Value::Null);
        view.with_vars(|vars| {
            vars.insert(Key::from("widget"), option(options, "widget"));

            // Change the input to an HTML5 date input if
            //  * the widget is set to "single_text"
            //  * the format matches the one expected by HTML5
            //  * the html5 is set to true
            if option(options, "html5").is_truthy()
                && option(options, "widget").identical(&Value::from("single_text"))
                && html5_format
            {
                vars.insert(Key::from("type"), Value::from("date"));
            }

            if config.has_attribute("formatter") {
                let mut pattern = IntlDateFormatterObject::of(&formatter)
                    .map_or_else(String::new, IntlDateFormatterObject::get_pattern);

                // remove special characters unless the format was explicitly specified
                if !matches!(format, Value::String(_)) {
                    // remove quoted strings first
                    pattern = remove_quoted(&pattern);

                    // remove remaining special chars
                    pattern.retain(|c| matches!(c, 'y' | 'M' | 'd'));
                }

                // set right order with respect to locale (e.g.: de_DE=dd.MM.yy; en_US=M/d/yy)
                // lookup various formats at http://userguide.icu-project.org/formatparse/datetime
                let pattern = date_pattern(&pattern)
                    .unwrap_or_else(|| "{{ year }}{{ month }}{{ day }}".to_owned());

                vars.insert(Key::from("date_pattern"), Value::from(pattern));
            }
        });
        Ok(())
    }

    #[expect(
        clippy::too_many_lines,
        reason = "the defaults, normalizers and allowed values of the PHP method"
    )]
    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let compound = DefaultValue::lazy(|options| {
            Ok(Value::Bool(
                !options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text")),
            ))
        });

        let placeholder_default = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("required")?.is_truthy() {
                Value::Null
            } else {
                Value::from("")
            })
        });

        let placeholder_normalizer = OptionClosure::new(|options, placeholder| {
            if let Value::Array(placeholder) = &placeholder {
                let default = if options.offset_get("required")?.is_truthy() {
                    Value::Null
                } else {
                    Value::from("")
                };

                return Ok(Value::Array(php::array_merge(&[
                    &fill(&default),
                    placeholder,
                ])));
            }

            Ok(Value::Array(fill(&placeholder)))
        });

        let choice_translation_domain_normalizer =
            OptionClosure::new(|_options, choice_translation_domain| {
                if let Value::Array(choice_translation_domain) = &choice_translation_domain {
                    return Ok(Value::Array(php::array_replace(
                        &fill(&Value::Bool(false)),
                        &[choice_translation_domain],
                    )));
                }

                Ok(Value::Array(fill(&choice_translation_domain)))
            });

        let labels_normalizer = OptionClosure::new(|_options, labels| {
            let labels: PhpArray = match &labels {
                Value::Array(labels) => labels
                    .iter()
                    .filter(|(_, label)| !matches!(label, Value::Null))
                    .map(|(key, label)| (key.clone(), label.clone()))
                    .collect(),
                _ => PhpArray::new(),
            };
            Ok(Value::Array(php::array_replace(
                &fill(&Value::Null),
                &[&labels],
            )))
        });

        let format = DefaultValue::lazy(|options| {
            Ok(
                if options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text"))
                {
                    Value::from(HTML5_FORMAT)
                } else {
                    Value::from(i64::from(DEFAULT_FORMAT))
                },
            )
        });

        let empty_data = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("compound")?.is_truthy() {
                Value::Array(PhpArray::new())
            } else {
                Value::from("")
            })
        });

        let html5_normalizer = OptionClosure::new(|options, html5| {
            if html5.is_truthy()
                && options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text"))
                && !options
                    .offset_get("format")?
                    .identical(&Value::from(HTML5_FORMAT))
            {
                return Err(logic_error(format!(
                    "Cannot use the \"format\" option of \"{CLASS}\" when the \"html5\" option is enabled."
                )));
            }

            Ok(html5)
        });

        let year = current_year();
        let list =
            |values: &[&str]| Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))));

        (|| {
            resolver.set_defaults([
                ("years", range(year - 5, year + 5)),
                ("months", range(1, 12)),
                ("days", range(1, 31)),
                ("widget", DefaultValue::from("single_text")),
                ("input", DefaultValue::from("datetime")),
                ("format", format),
                ("model_timezone", DefaultValue::from(Value::Null)),
                ("view_timezone", DefaultValue::from(Value::Null)),
                ("calendar", DefaultValue::from(Value::Null)),
                ("placeholder", placeholder_default),
                ("labels", DefaultValue::from(PhpArray::new())),
                ("html5", DefaultValue::from(true)),
                // Don't modify \DateTime classes by reference, we treat
                // them like immutable value objects
                ("by_reference", DefaultValue::from(false)),
                ("error_bubbling", DefaultValue::from(false)),
                // If initialized with a \DateTime object, FormType initializes
                // this option to "\DateTime". Since the internal, normalized
                // representation is not \DateTime, but an array, we need to unset
                // this option.
                ("data_class", DefaultValue::from(Value::Null)),
                ("compound", compound),
                ("empty_data", empty_data),
                ("choice_translation_domain", DefaultValue::from(false)),
                ("input_format", DefaultValue::from("Y-m-d")),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid date."),
                ),
            ])?;

            resolver.set_normalizer("placeholder", placeholder_normalizer)?;
            resolver.set_normalizer(
                "choice_translation_domain",
                choice_translation_domain_normalizer,
            )?;
            resolver.set_normalizer("labels", labels_normalizer)?;
            resolver.set_allowed_types("labels", "array")?;

            resolver.set_allowed_values(
                "input",
                list(&[
                    "datetime",
                    "datetime_immutable",
                    "date_point",
                    "string",
                    "timestamp",
                    "array",
                ]),
            )?;
            resolver.set_allowed_values("widget", list(&["single_text", "text", "choice"]))?;

            resolver.set_allowed_types("format", ["int", "string"])?;
            resolver.set_allowed_types("years", "array")?;
            resolver.set_allowed_types("months", "array")?;
            resolver.set_allowed_types("days", "array")?;
            resolver.set_allowed_types("input_format", "string")?;
            resolver.set_allowed_types("calendar", ["null", "int", "\\IntlCalendar"])?;

            resolver.set_info(
                "calendar",
                "The calendar to use for formatting and parsing the date. The value should be an instance of \\IntlCalendar. By default, the Gregorian calendar with the default locale is used.",
            )?;

            resolver.set_normalizer("html5", html5_normalizer)?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "date".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `['year' => $value, 'month' => $value, 'day' => $value]`.
fn fill(value: &Value) -> PhpArray {
    let mut filled = PhpArray::new();
    for part in PARTS {
        filled.insert(part, value.clone());
    }
    filled
}

/// `range($from, $to)`.
pub(crate) fn range(from: i64, to: i64) -> DefaultValue {
    DefaultValue::from(PhpArray::list((from..=to).map(Value::from)))
}

/// `(int) date('Y')`.
pub(crate) fn current_year() -> i64 {
    DateTimeImmutable::now().format("Y").parse().unwrap_or(1970)
}

/// `preg_replace('/\'[^\']+\'/', '', $pattern)`.
pub(crate) fn remove_quoted(pattern: &str) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(start) = rest.find('\'') {
        let after = &rest[start + 1..];
        match after.find('\'') {
            Some(end) if end > 0 => {
                out.push_str(&rest[..start]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// `preg_match('/^([yMd]+)[^yMd]*([yMd]+)[^yMd]*([yMd]+)$/', $pattern)`,
/// then `y+`, `M+` and `d+` replaced with `{{ year }}`, `{{ month }}`
/// and `{{ day }}`.
fn date_pattern(pattern: &str) -> Option<String> {
    let is_field = |c: char| matches!(c, 'y' | 'M' | 'd');
    // The regex matches three groups of letters: the letters start and
    // end the pattern, in at most three runs, and are at least three.
    let mut runs = 0;
    let mut in_run = false;
    for c in pattern.chars() {
        if is_field(c) && !in_run {
            runs += 1;
        }
        in_run = is_field(c);
    }
    let letters = pattern.chars().filter(|&c| is_field(c)).count();
    if !pattern.starts_with(is_field) || !pattern.ends_with(is_field) || runs > 3 || letters < 3 {
        return None;
    }
    let mut out = String::new();
    let mut previous = None;
    for c in pattern.chars() {
        let name = match c {
            'y' => Some("{{ year }}"),
            'M' => Some("{{ month }}"),
            'd' => Some("{{ day }}"),
            _ => None,
        };
        match name {
            Some(_) if previous == Some(c) => {}
            Some(name) => out.push_str(name),
            None => out.push(c),
        }
        previous = Some(c);
    }
    Some(out)
}

/// `formatTimestamps($formatter, $regex, $timestamps)`: the first run of
/// the letters `letters` in the pattern formats each timestamp, in UTC.
fn format_timestamps(
    formatter: &mut IntlDateFormatter,
    letters: &[char],
    timestamps: &[(i64, Value)],
) -> Result<PhpArray, Error> {
    let pattern = formatter.get_pattern().to_owned();
    let timezone = formatter.get_time_zone_id().to_owned();
    let mut formatted_timestamps = PhpArray::new();

    formatter
        .set_time_zone(Some("UTC"))
        .map_err(php::intl_error)?;

    if let Some(start) = pattern.find(|c| letters.contains(&c)) {
        let length = pattern[start..]
            .find(|c| !letters.contains(&c))
            .unwrap_or(pattern.len() - start);
        formatter
            .set_pattern(&pattern[start..start + length])
            .map_err(php::intl_error)?;

        for (timestamp, choice) in timestamps {
            #[expect(
                clippy::cast_precision_loss,
                reason = "timestamps of the years PHP's gmmktime() gives"
            )]
            let label = formatter
                .format_timestamp(*timestamp as f64)
                .map_err(php::intl_error)?;
            formatted_timestamps.insert(Key::from(label), choice.clone());
        }

        // I'd like to clone the formatter above, but then we get a
        // segmentation fault, so let's restore the old state instead
        formatter.set_pattern(&pattern).map_err(php::intl_error)?;
    }

    formatter
        .set_time_zone(Some(&timezone))
        .map_err(php::intl_error)?;

    Ok(formatted_timestamps)
}

/// `gmmktime(0, 0, 0, $month, $day, $year)`: two-digit years (0 to 100)
/// are 1970 to 2069, and no year is this year.
pub(crate) fn gmmktime(month: i64, day: i64, year: Option<i64>) -> Result<i64, Error> {
    let utc = DateTimeZone::new("UTC").map_err(|e| Error::php(php_date::object::thrown(&e)))?;
    let now = DateTimeImmutable::now().set_timezone(&utc);
    let year = match year {
        None => current_year(),
        Some(year @ 0..70) => year + 2000,
        Some(year @ 70..=100) => year + 1900,
        Some(year) => year,
    };
    let date = now
        .set_date(year, month, day)
        .and_then(|date| date.set_time(0, 0, 0, 0))
        .map_err(|e| Error::php(php_date::object::thrown(&e)))?;
    Ok(date.get_timestamp())
}

/// `listYears($years)`.
fn list_years(years: &PhpArray) -> Result<Vec<(i64, Value)>, Error> {
    years
        .values()
        .map(|year| {
            Ok((
                gmmktime(6, 15, Some(php_value::ops::to_int(year)))?,
                year.clone(),
            ))
        })
        .collect()
}

/// `listMonths($months)`.
fn list_months(months: &PhpArray) -> Result<Vec<(i64, Value)>, Error> {
    months
        .values()
        .map(|month| {
            Ok((
                gmmktime(php_value::ops::to_int(month), 15, None)?,
                month.clone(),
            ))
        })
        .collect()
}

/// `listDays($days)`.
fn list_days(days: &PhpArray) -> Result<Vec<(i64, Value)>, Error> {
    days.values()
        .map(|day| Ok((gmmktime(5, php_value::ops::to_int(day), None)?, day.clone())))
        .collect()
}
