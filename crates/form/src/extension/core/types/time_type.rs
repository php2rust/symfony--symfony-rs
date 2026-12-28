//! Port of Symfony\Component\Form\Extension\Core\Type\TimeType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TimeType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::date_type::{
    add_input_transformer, add_timezone_check, part_empty_data, range, string_option, zone_option,
};
use super::{array_option, choice_type, option, resolver_error, text_type};
use crate::exception::{Class, Error};
use crate::extension::core::data_transformer::{
    DateTimeToArrayTransformer, DateTimeToStringTransformer,
};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_event::listener;
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::{form_events, php};

/// `TimeType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimeType";

/// The parts of a time.
const PARTS: [&str; 3] = ["hour", "minute", "second"];

/// `WIDGETS[$widget]`.
fn widget_type(widget: &str) -> Option<&'static str> {
    match widget {
        "text" => Some(text_type::CLASS),
        "choice" => Some(choice_type::CLASS),
        _ => None,
    }
}

/// `TimeType`: a time as one text field or as a field per part.
#[derive(Debug, Default, Clone, Copy)]
pub struct TimeType;

/// `$options[$name]` is truthy.
fn flag(options: &PhpArray, name: &str) -> bool {
    option(options, name).is_truthy()
}

/// `new InvalidConfigurationException($message)`.
fn invalid_configuration(message: impl Into<String>) -> Error {
    Error::new(Class::InvalidConfiguration, message)
}

/// `$options['reference_date']`.
fn reference_date(options: &PhpArray) -> Option<DateTimeImmutable> {
    date_of(&option(options, "reference_date"))
}

/// `preg_match('/^(?P<hours>\d{2}):(?P<minutes>\d{2})(?::(?P<seconds>\d{2})(?:\.\d+)?)?$/', $data, $matches)`:
/// the hours, the minutes and the seconds (when given).
fn time_parts(data: &[u8]) -> Option<(&str, &str, Option<&str>)> {
    let text = std::str::from_utf8(data).ok()?;
    let text = text.strip_suffix('\n').unwrap_or(text);
    let digits = |s: &str| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit());
    let (hours, rest) = (text.get(..2)?, text.get(2..)?);
    let rest = rest.strip_prefix(':')?;
    let (minutes, rest) = (rest.get(..2)?, rest.get(2..)?);
    if !digits(hours) || !digits(minutes) {
        return None;
    }
    if rest.is_empty() {
        return Some((hours, minutes, None));
    }
    let rest = rest.strip_prefix(':')?;
    let (seconds, fraction) = (rest.get(..2)?, rest.get(2..)?);
    if !digits(seconds) {
        return None;
    }
    if !fraction.is_empty() {
        let fraction = fraction.strip_prefix('.')?;
        if fraction.is_empty() || !fraction.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
    }
    Some((hours, minutes, Some(seconds)))
}

/// `preg_match('/^\d{2}:\d{2}(:\d{2})?$/', $data)`.
fn is_short_time(data: &[u8]) -> bool {
    let data = data.strip_suffix(b"\n").unwrap_or(data);
    let shape: &[&[u8]] = &[b"dd:dd", b"dd:dd:dd"];
    shape.iter().any(|shape| {
        shape.len() == data.len()
            && shape.iter().zip(data).all(|(s, d)| {
                if *s == b'd' {
                    d.is_ascii_digit()
                } else {
                    s == d
                }
            })
    })
}

/// `str_pad($value, 2, '0', STR_PAD_LEFT)` of each value, as the keys of
/// the choices.
fn padded_choices(values: &PhpArray) -> Result<PhpArray, Error> {
    let mut choices = PhpArray::new();
    for value in values.values() {
        let text = php::string_cast(value)?.to_string_lossy().into_owned();
        let padded = if text.len() < 2 {
            format!("{text:0>2}")
        } else {
            text
        };
        choices.insert(Key::from(padded), value.clone());
    }
    Ok(choices)
}

/// The single text widget: its `PRE_SUBMIT` listeners and the view
/// transformer.
fn build_single_text(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    format: &str,
) -> Result<(), Error> {
    let with_seconds = flag(options, "with_seconds");
    builder.add_event_listener(
        form_events::PRE_SUBMIT,
        listener(move |event| {
            let data = event.get_data().clone();
            if !data.is_truthy() {
                return Ok(());
            }
            let Value::String(data) = data else {
                return Ok(());
            };
            if let Some((hours, minutes, seconds)) = time_parts(data.as_bytes()) {
                if with_seconds {
                    // handle seconds ignored by user's browser when with_seconds enabled
                    // https://codereview.chromium.org/450533009/
                    event.set_data(Value::from(format!(
                        "{hours}:{minutes}:{}",
                        seconds.unwrap_or("00")
                    )))?;
                } else {
                    event.set_data(Value::from(format!("{hours}:{minutes}")))?;
                }
            }
            Ok(())
        }),
        0,
    )?;

    let mut parse_format = None;

    if let Some(reference_date) = reference_date(options) {
        parse_format = Some(format!("Y-m-d {format}"));

        builder.add_event_listener(
            form_events::PRE_SUBMIT,
            listener(move |event| {
                if let Value::String(data) = event.get_data().clone()
                    && is_short_time(data.as_bytes())
                {
                    event.set_data(Value::from(format!(
                        "{}{}",
                        reference_date.format("Y-m-d "),
                        data.to_string_lossy()
                    )))?;
                }
                Ok(())
            }),
            0,
        )?;
    }

    builder.add_view_transformer(
        Arc::new(DateTimeToStringTransformer::new(
            zone_option(options, "model_timezone")?.as_deref(),
            zone_option(options, "view_timezone")?.as_deref(),
            Some(format),
            parse_format.as_deref(),
        )?),
        false,
    )
}

/// The part fields of a compound time and its view transformer.
fn build_compound(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    widget: &str,
    parts: &[&str],
) -> Result<(), Error> {
    // when the form is compound the entries of the array are ignored in favor of children data
    // so we need to handle the cascade setting here
    let empty_data = match builder.get_empty_data() {
        value if !value.is_truthy() => Value::Array(PhpArray::new()),
        value => value,
    };
    let placeholder = array_option(options, "placeholder");
    let choice_translation_domain = array_option(options, "choice_translation_domain");

    for part in PARTS {
        let enabled = match part {
            "minute" => flag(options, "with_minutes"),
            "second" => flag(options, "with_seconds"),
            _ => true,
        };
        let mut part_options = PhpArray::new();
        part_options.insert("error_bubbling", Value::Bool(true));
        part_options.insert("empty_data", part_empty_data(&empty_data, part));
        for name in ["invalid_message", "invalid_message_parameters"] {
            if !matches!(option(options, name), Value::Null) {
                part_options.insert(name, option(options, name));
            }
        }
        if widget == "choice" && enabled {
            // Only pass a subset of the options to children
            let values = array_option(options, &format!("{part}s"));
            part_options.insert("choices", Value::Array(padded_choices(&values)?));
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
            // Append generic carry-along options
            for name in ["required", "translation_domain"] {
                part_options.insert(name, option(options, name));
            }
        }
        if enabled {
            builder.add(BuilderChild::from(part), widget_type(widget), part_options)?;
        }
    }

    builder.add_view_transformer(
        Arc::new(DateTimeToArrayTransformer::new(
            zone_option(options, "model_timezone")?.as_deref(),
            zone_option(options, "view_timezone")?.as_deref(),
            Some(parts.iter().map(|&p| p.to_owned()).collect()),
            widget == "text",
            reference_date(options),
        )?),
        false,
    )
}

impl FormTypeInterface for TimeType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let mut parts = vec!["hour"];
        let mut format = String::from("H");

        if flag(options, "with_seconds") && !flag(options, "with_minutes") {
            return Err(invalid_configuration(
                "You cannot disable minutes if you have enabled seconds.",
            ));
        }

        if let Some(reference_date) = reference_date(options) {
            let reference_zone = reference_date.get_timezone().get_name();
            let model_timezone = zone_option(options, "model_timezone")?;
            if model_timezone.as_deref() != Some(reference_zone.as_str()) {
                return Err(invalid_configuration(format!(
                    "The configured \"model_timezone\" ({}) must match the timezone of the \"reference_date\" ({reference_zone}).",
                    model_timezone.unwrap_or_default()
                )));
            }
        }

        if flag(options, "with_minutes") {
            format.push_str(":i");
            parts.push("minute");
        }

        if flag(options, "with_seconds") {
            format.push_str(":s");
            parts.push("second");
        }

        let widget = string_option(options, "widget")?;
        if widget == "single_text" {
            build_single_text(builder, options, &format)?;
        } else {
            build_compound(builder, options, &widget, &parts)?;
        }

        add_input_transformer(
            builder,
            options,
            &parts,
            widget == "text",
            reference_date(options),
        )?;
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
            for name in ["widget", "with_minutes", "with_seconds"] {
                vars.insert(Key::from(name), option(options, name));
            }

            // Change the input to an HTML5 time input if
            //  * the widget is set to "single_text"
            //  * the html5 is set to true
            if flag(options, "html5")
                && option(options, "widget").identical(&Value::from("single_text"))
            {
                vars.insert(Key::from("type"), Value::from("time"));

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

        let model_timezone = DefaultValue::lazy_with_previous(|options, value| {
            if !value.is_null() {
                return Ok(value);
            }

            let reference_date = options.offset_get("reference_date")?;
            if let Some(reference_date) = date_of(&reference_date) {
                return Ok(Value::from(reference_date.get_timezone().get_name()));
            }

            Ok(Value::Null)
        });

        let view_timezone = DefaultValue::lazy_with_previous(|options, value| {
            if !value.is_null() {
                return Ok(value);
            }

            let model_timezone = options.offset_get("model_timezone")?;
            if !model_timezone.is_null() && options.offset_get("reference_date")?.is_null() {
                return Ok(model_timezone);
            }

            Ok(Value::Null)
        });

        let empty_data = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("compound")?.is_truthy() {
                Value::Array(PhpArray::new())
            } else {
                Value::from("")
            })
        });

        let view_timezone_normalizer = OptionClosure::new(|options, view_timezone| {
            let model_timezone = options.offset_get("model_timezone")?;
            if !model_timezone.is_null()
                && !view_timezone.identical(&model_timezone)
                && options.offset_get("reference_date")?.is_null()
            {
                return Err(super::date_type::logic_error(
                    "Using different values for the \"model_timezone\" and \"view_timezone\" options without configuring a reference date is not supported.",
                ));
            }

            Ok(view_timezone)
        });

        let list =
            |values: &[&str]| Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))));

        (|| {
            resolver.set_defaults([
                ("hours", range(0, 23)),
                ("minutes", range(0, 59)),
                ("seconds", range(0, 59)),
                ("widget", DefaultValue::from("single_text")),
                ("input", DefaultValue::from("datetime")),
                ("input_format", DefaultValue::from("H:i:s")),
                ("with_minutes", DefaultValue::from(true)),
                ("with_seconds", DefaultValue::from(false)),
                ("model_timezone", model_timezone),
                ("view_timezone", view_timezone),
                ("reference_date", DefaultValue::from(Value::Null)),
                ("placeholder", placeholder_default),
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
                ("empty_data", empty_data),
                ("compound", compound),
                ("choice_translation_domain", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid time."),
                ),
            ])?;

            resolver.set_normalizer("view_timezone", view_timezone_normalizer)?;

            resolver.set_normalizer("placeholder", placeholder_normalizer)?;
            resolver.set_normalizer(
                "choice_translation_domain",
                choice_translation_domain_normalizer,
            )?;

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

            resolver.set_allowed_types("hours", "array")?;
            resolver.set_allowed_types("minutes", "array")?;
            resolver.set_allowed_types("seconds", "array")?;
            resolver.set_allowed_types("input_format", "string")?;
            resolver.set_allowed_types("model_timezone", ["null", "string"])?;
            resolver.set_allowed_types("view_timezone", ["null", "string"])?;
            resolver.set_allowed_types("reference_date", ["null", "\\DateTimeInterface"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "time".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `['hour' => $value, 'minute' => $value, 'second' => $value]`.
fn fill(value: &Value) -> PhpArray {
    let mut filled = PhpArray::new();
    for part in PARTS {
        filled.insert(part, value.clone());
    }
    filled
}
