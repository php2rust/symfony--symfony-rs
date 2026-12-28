//! Port of Symfony\Component\Form\Extension\Core\Type\DateTimeType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/DateTimeType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::{Calendar, IntlDateFormatter};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::date_type::{
    self, add_input_transformer, add_timezone_check, invalid_options, part_empty_data,
    string_option, zone_option,
};
use super::{option, resolver_error, time_type};
use crate::callable::Callable;
use crate::exception::Error;
use crate::extension::core::data_transformer::{
    ArrayToPartsTransformer, DataTransformerChain, DateTimeToArrayTransformer,
    DateTimeToHtml5LocalDateTimeTransformer, DateTimeToLocalizedStringTransformer,
};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::php;

/// `DateTimeType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateTimeType";

/// `DEFAULT_DATE_FORMAT`.
pub const DEFAULT_DATE_FORMAT: i32 = IntlDateFormatter::MEDIUM;

/// `DEFAULT_TIME_FORMAT`.
pub const DEFAULT_TIME_FORMAT: i32 = IntlDateFormatter::MEDIUM;

/// The HTML5 datetime-local format as defined in
/// <http://w3c.github.io/html-reference/datatypes.html#form.data.datetime-local>.
pub const HTML5_FORMAT: &str = "yyyy-MM-dd'T'HH:mm:ss";

/// `ACCEPTED_FORMATS`.
const ACCEPTED_FORMATS: [i32; 4] = [
    IntlDateFormatter::FULL,
    IntlDateFormatter::LONG,
    IntlDateFormatter::MEDIUM,
    IntlDateFormatter::SHORT,
];

/// The options of the date field (`array_intersect_key()`).
const DATE_OPTIONS: [&str; 10] = [
    "years",
    "months",
    "days",
    "placeholder",
    "choice_translation_domain",
    "required",
    "translation_domain",
    "html5",
    "invalid_message",
    "invalid_message_parameters",
];

/// The options of the time field (`array_intersect_key()`).
const TIME_OPTIONS: [&str; 12] = [
    "hours",
    "minutes",
    "seconds",
    "with_minutes",
    "with_seconds",
    "placeholder",
    "choice_translation_domain",
    "required",
    "translation_domain",
    "html5",
    "invalid_message",
    "invalid_message_parameters",
];

/// `DateTimeType`: a date and a time as one text field, or as a date
/// field and a time field.
#[derive(Debug, Default, Clone, Copy)]
pub struct DateTimeType;

/// `$options[$name]` is truthy.
fn flag(options: &PhpArray, name: &str) -> bool {
    option(options, name).is_truthy()
}

/// `array_intersect_key($options, array_flip($names))`, in the order of
/// `$options`.
fn intersect(options: &PhpArray, names: &[&str]) -> PhpArray {
    options
        .iter()
        .filter(|(key, _)| names.iter().any(|name| *key == &Key::from(*name)))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

/// `$options[$a] ?? $options[$b] ?? 'choice'`.
fn coalesce(options: &PhpArray, names: &[&str]) -> Value {
    names
        .iter()
        .map(|name| option(options, name))
        .find(|value| !value.is_null())
        .unwrap_or_else(|| Value::from("choice"))
}

/// The date and time fields of a compound date and time.
fn build_compound(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    parts: &[&str],
    date_parts: &[&str],
    time_parts: &[&str],
) -> Result<(), Error> {
    // when the form is compound the entries of the array are ignored in favor of children data
    // so we need to handle the cascade setting here
    let empty_data = match builder.get_empty_data() {
        value if !value.is_truthy() => Value::Array(PhpArray::new()),
        value => value,
    };

    // Only pass a subset of the options to children
    let mut date_options = intersect(options, &DATE_OPTIONS);
    let mut time_options = intersect(options, &TIME_OPTIONS);
    for (part_options, part) in [(&mut date_options, "date"), (&mut time_options, "time")] {
        if Callable::from_value(&empty_data).is_some() {
            part_options.insert("empty_data", part_empty_data(&empty_data, part));
        } else if let Some(part_empty_data) = php::isset_offset(&empty_data, &Key::from(part)) {
            part_options.insert("empty_data", part_empty_data);
        }
    }

    if option(options, "label").identical(&Value::Bool(false)) {
        date_options.insert("label", Value::Bool(false));
        time_options.insert("label", Value::Bool(false));
    }

    date_options.insert("widget", coalesce(options, &["date_widget", "widget"]));
    time_options.insert("widget", coalesce(options, &["time_widget", "widget"]));

    if !option(options, "date_label").is_null() {
        date_options.insert("label", option(options, "date_label"));
    }

    if !option(options, "time_label").is_null() {
        time_options.insert("label", option(options, "time_label"));
    }

    if !option(options, "date_format").is_null() {
        date_options.insert("format", option(options, "date_format"));
    }

    for part_options in [&mut date_options, &mut time_options] {
        part_options.insert("input", Value::from("array"));
        part_options.insert("error_bubbling", Value::Bool(true));
    }

    let keys = |names: &[&str]| names.iter().map(|&name| Key::from(name)).collect();
    builder.add_view_transformer(
        Arc::new(DataTransformerChain::new(vec![
            Arc::new(DateTimeToArrayTransformer::new(
                zone_option(options, "model_timezone")?.as_deref(),
                zone_option(options, "view_timezone")?.as_deref(),
                Some(parts.iter().map(|&p| p.to_owned()).collect()),
                false,
                None,
            )?),
            Arc::new(ArrayToPartsTransformer::new(vec![
                (Key::from("date"), keys(date_parts)),
                (Key::from("time"), keys(time_parts)),
            ])),
        ])),
        false,
    )?;
    builder.add(
        BuilderChild::from("date"),
        Some(date_type::CLASS),
        date_options,
    )?;
    builder.add(
        BuilderChild::from("time"),
        Some(time_type::CLASS),
        time_options,
    )?;
    Ok(())
}

impl FormTypeInterface for DateTimeType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let mut parts = vec!["year", "month", "day", "hour"];
        let date_parts = ["year", "month", "day"];
        let mut time_parts = vec!["hour"];

        if flag(options, "with_minutes") {
            parts.push("minute");
            time_parts.push("minute");
        }

        if flag(options, "with_seconds") {
            parts.push("second");
            time_parts.push("second");
        }

        let date_format = match option(options, "date_format") {
            Value::Int(format) => i32::try_from(format).unwrap_or(i32::MAX),
            _ => DEFAULT_DATE_FORMAT,
        };
        let time_format = DEFAULT_TIME_FORMAT;
        let calendar = Calendar::Type(IntlDateFormatter::GREGORIAN);
        let pattern = match option(options, "format") {
            Value::String(pattern) => Some(pattern.to_string_lossy().into_owned()),
            _ => None,
        };

        if !ACCEPTED_FORMATS.contains(&date_format) {
            return Err(invalid_options(
                "The \"date_format\" option must be one of the IntlDateFormatter constants (FULL, LONG, MEDIUM, SHORT) or a string representing a custom format.",
            ));
        }

        let model_timezone = zone_option(options, "model_timezone")?;
        let view_timezone = zone_option(options, "view_timezone")?;
        if string_option(options, "widget")? == "single_text" {
            if pattern.as_deref() == Some(HTML5_FORMAT) {
                builder.add_view_transformer(
                    Arc::new(DateTimeToHtml5LocalDateTimeTransformer::new(
                        model_timezone.as_deref(),
                        view_timezone.as_deref(),
                        flag(options, "with_seconds"),
                    )?),
                    false,
                )?;
            } else {
                builder.add_view_transformer(
                    Arc::new(DateTimeToLocalizedStringTransformer::new(
                        model_timezone.as_deref(),
                        view_timezone.as_deref(),
                        Some(date_format),
                        Some(time_format),
                        Some(calendar),
                        pattern.as_deref(),
                    )?),
                    false,
                )?;
            }
        } else {
            build_compound(builder, options, &parts, &date_parts, &time_parts)?;
        }

        add_input_transformer(builder, options, &parts, false, None)?;
        add_timezone_check(builder, options)
    }

    fn build_view(
        &self,
        view: &FormViewRef,
        form: &FormRef,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let _ = form;
        view.with_vars(|vars| {
            vars.insert(Key::from("widget"), option(options, "widget"));

            // Change the input to an HTML5 datetime input if
            //  * the widget is set to "single_text"
            //  * the format matches the one expected by HTML5
            //  * the html5 is set to true
            if flag(options, "html5")
                && option(options, "widget").identical(&Value::from("single_text"))
                && option(options, "format").identical(&Value::from(HTML5_FORMAT))
            {
                vars.insert(Key::from("type"), Value::from("datetime-local"));

                // we need to force the browser to display the seconds by
                // adding the HTML attribute step if not already defined.
                // Otherwise the browser will not display and so not send the seconds
                // therefore the value will always be considered as invalid.
                let mut attr = match vars.get(&Key::from("attr")) {
                    Some(Value::Array(attr)) => attr.clone(),
                    _ => PhpArray::new(),
                };
                if attr.get(&Key::from("step")).is_none_or(Value::is_null) {
                    if flag(options, "with_seconds") {
                        attr.insert("step", Value::Int(1));
                    } else if !flag(options, "with_minutes") {
                        attr.insert("step", Value::Int(3600));
                    }
                    vars.insert(Key::from("attr"), Value::Array(attr));
                }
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

        let empty_data = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("compound")?.is_truthy() {
                Value::Array(PhpArray::new())
            } else {
                Value::from("")
            })
        });

        let logic = |message: String| super::date_type::logic_error(message);

        let date_format_normalizer = OptionClosure::new(move |options, date_format| {
            if !date_format.is_null()
                && options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text"))
                && options
                    .offset_get("format")?
                    .identical(&Value::from(HTML5_FORMAT))
            {
                return Err(logic(format!(
                    "Cannot use the \"date_format\" option of the \"{CLASS}\" with an HTML5 date."
                )));
            }

            Ok(date_format)
        });

        let widget_normalizer = OptionClosure::new(move |options, widget| {
            if widget.identical(&Value::from("single_text")) {
                if !options.offset_get("date_widget")?.is_null() {
                    return Err(logic(format!(
                        "Cannot use the \"date_widget\" option of the \"{CLASS}\" when the \"widget\" option is set to \"single_text\"."
                    )));
                }

                if !options.offset_get("time_widget")?.is_null() {
                    return Err(logic(format!(
                        "Cannot use the \"time_widget\" option of the \"{CLASS}\" when the \"widget\" option is set to \"single_text\"."
                    )));
                }
            } else if widget.is_null()
                && options.offset_get("date_widget")?.is_null()
                && options.offset_get("time_widget")?.is_null()
            {
                return Ok(Value::from("single_text"));
            }

            Ok(widget)
        });

        let html5_normalizer = OptionClosure::new(move |options, html5| {
            if html5.is_truthy()
                && !options
                    .offset_get("format")?
                    .identical(&Value::from(HTML5_FORMAT))
            {
                return Err(logic(format!(
                    "Cannot use the \"format\" option of \"{CLASS}\" when the \"html5\" option is enabled."
                )));
            }

            Ok(html5)
        });

        let list =
            |values: &[&str]| Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))));
        let widgets = || {
            Value::from(PhpArray::list([
                Value::Null,
                Value::from("single_text"),
                Value::from("text"),
                Value::from("choice"),
            ]))
        };

        (|| {
            resolver.set_defaults([
                ("input", DefaultValue::from("datetime")),
                ("model_timezone", DefaultValue::from(Value::Null)),
                ("view_timezone", DefaultValue::from(Value::Null)),
                ("format", DefaultValue::from(HTML5_FORMAT)),
                ("date_format", DefaultValue::from(Value::Null)),
                ("widget", DefaultValue::from(Value::Null)),
                ("date_widget", DefaultValue::from(Value::Null)),
                ("time_widget", DefaultValue::from(Value::Null)),
                ("with_minutes", DefaultValue::from(true)),
                ("with_seconds", DefaultValue::from(false)),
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
                ("date_label", DefaultValue::from(Value::Null)),
                ("time_label", DefaultValue::from(Value::Null)),
                ("empty_data", empty_data),
                ("input_format", DefaultValue::from("Y-m-d H:i:s")),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid date and time."),
                ),
            ])?;

            // Don't add some defaults in order to preserve the defaults
            // set in DateType and TimeType
            resolver.set_defined([
                "placeholder",
                "choice_translation_domain",
                "years",
                "months",
                "days",
                "hours",
                "minutes",
                "seconds",
            ])?;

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
            // null: inherit default from DateType
            resolver.set_allowed_values("date_widget", widgets())?;
            // null: inherit default from TimeType
            resolver.set_allowed_values("time_widget", widgets())?;
            // This option will overwrite "date_widget" and "time_widget" options
            // (null: default, don't overwrite options)
            resolver.set_allowed_values("widget", widgets())?;

            resolver.set_allowed_types("input_format", "string")?;

            resolver.set_normalizer("date_format", date_format_normalizer)?;
            resolver.set_normalizer("widget", widget_normalizer)?;
            resolver.set_normalizer("html5", html5_normalizer)?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "datetime".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
