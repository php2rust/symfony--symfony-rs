//! Port of Symfony\Component\Form\Extension\Core\Type\DateIntervalType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/DateIntervalType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::intl_format::NumberFormatter;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::date_type::part_empty_data;
use super::{
    array_option, checkbox_type, choice_type, integer_type, option, resolver_error, text_type,
};
use crate::callable::Callable;
use crate::exception::{Class, Error};
use crate::extension::core::data_transformer::{
    DateIntervalToArrayTransformer, DateIntervalToStringTransformer,
    IntegerToLocalizedStringTransformer,
};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::php;
use crate::reversed_transformer::ReversedTransformer;

/// `DateIntervalType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\DateIntervalType";

/// `TIME_PARTS`.
const TIME_PARTS: [&str; 7] = [
    "years", "months", "weeks", "days", "hours", "minutes", "seconds",
];

/// `WIDGETS[$widget]`.
fn widget_type(widget: &str) -> Option<&'static str> {
    match widget {
        "text" => Some(text_type::CLASS),
        "integer" => Some(integer_type::CLASS),
        "choice" => Some(choice_type::CLASS),
        _ => None,
    }
}

/// `DateIntervalType`: a `DateInterval` as one text field or as a field
/// per part.
#[derive(Debug, Default, Clone, Copy)]
pub struct DateIntervalType;

/// `$options[$name]` is truthy.
fn flag(options: &PhpArray, name: &str) -> bool {
    option(options, name).is_truthy()
}

/// `$options[$name]` as a string.
fn string_option(options: &PhpArray, name: &str) -> Result<String, Error> {
    Ok(php::string_cast(&option(options, name))?
        .to_string_lossy()
        .into_owned())
}

/// `new InvalidConfigurationException($message)`.
fn invalid_configuration(message: &str) -> Error {
    Error::new(Class::InvalidConfiguration, message)
}

/// `range($from, $to)`.
fn range(from: i64, to: i64) -> DefaultValue {
    DefaultValue::from(PhpArray::list((from..=to).map(Value::from)))
}

/// The part fields of `buildForm()` (and the `invert` checkbox).
fn add_children(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    widget: &str,
) -> Result<(), Error> {
    let labels = array_option(options, "labels");
    let empty_data = builder.get_empty_data();
    let lazy = Callable::from_value(&empty_data).is_some();
    let placeholder = array_option(options, "placeholder");
    for part in TIME_PARTS {
        if !flag(options, &format!("with_{part}")) {
            continue;
        }
        let mut child_options = PhpArray::new();
        child_options.insert("error_bubbling", Value::Bool(true));
        child_options.insert(
            "label",
            labels.get(&Key::from(part)).cloned().unwrap_or(Value::Null),
        );
        // Append generic carry-along options
        child_options.insert("required", option(options, "required"));
        child_options.insert("translation_domain", option(options, "translation_domain"));
        // when compound the array entries are ignored, we need to cascade the configuration here
        child_options.insert(
            "empty_data",
            if lazy {
                part_empty_data(&empty_data, part)
            } else {
                php::isset_offset(&empty_data, &Key::from(part)).unwrap_or(Value::Null)
            },
        );
        if widget == "choice" {
            child_options.insert("choice_translation_domain", Value::Bool(false));
            child_options.insert("choices", option(options, part));
            child_options.insert(
                "placeholder",
                placeholder
                    .get(&Key::from(part))
                    .cloned()
                    .unwrap_or(Value::Null),
            );
        }
        let child_form = builder.create(part, widget_type(widget), child_options)?;
        if widget == "integer" {
            child_form.add_model_transformer(
                Arc::new(ReversedTransformer::new(Arc::new(
                    IntegerToLocalizedStringTransformer::new(
                        Some(false),
                        Some(NumberFormatter::ROUND_DOWN),
                        Some("en"),
                    ),
                ))),
                false,
            )?;
        }
        builder.add(BuilderChild::Builder(child_form), None, PhpArray::new())?;
    }
    if flag(options, "with_invert") {
        let mut invert_options = PhpArray::new();
        invert_options.insert(
            "label",
            labels
                .get(&Key::from("invert"))
                .cloned()
                .unwrap_or(Value::Null),
        );
        invert_options.insert("error_bubbling", Value::Bool(true));
        invert_options.insert("required", Value::Bool(false));
        invert_options.insert("translation_domain", option(options, "translation_domain"));
        builder.add(
            BuilderChild::from("invert"),
            Some(checkbox_type::CLASS),
            invert_options,
        )?;
    }
    Ok(())
}

impl FormTypeInterface for DateIntervalType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if TIME_PARTS
            .iter()
            .all(|part| !flag(options, &format!("with_{part}")))
        {
            return Err(invalid_configuration(
                "You must enable at least one interval field.",
            ));
        }
        let widget = string_option(options, "widget")?;
        if flag(options, "with_invert") && widget == "single_text" {
            return Err(invalid_configuration(
                "The single_text widget does not support invertible intervals.",
            ));
        }
        if flag(options, "with_weeks") && flag(options, "with_days") {
            return Err(invalid_configuration(
                "You cannot enable weeks and days fields together.",
            ));
        }
        let mut format = String::from("P");
        let mut parts = Vec::new();
        for (part, spec) in [
            ("years", "%yY"),
            ("months", "%mM"),
            ("weeks", "%wW"),
            ("days", "%dD"),
        ] {
            if flag(options, &format!("with_{part}")) {
                format.push_str(spec);
                parts.push(part.to_owned());
            }
        }
        if flag(options, "with_hours")
            || flag(options, "with_minutes")
            || flag(options, "with_seconds")
        {
            format.push('T');
        }
        for (part, spec) in [("hours", "%hH"), ("minutes", "%iM"), ("seconds", "%sS")] {
            if flag(options, &format!("with_{part}")) {
                format.push_str(spec);
                parts.push(part.to_owned());
            }
        }
        if flag(options, "with_invert") {
            parts.push("invert".to_owned());
        }
        if widget == "single_text" {
            builder.add_view_transformer(
                Arc::new(DateIntervalToStringTransformer::new(&format)),
                false,
            )?;
        } else {
            add_children(builder, options, &widget)?;
            builder.add_view_transformer(
                Arc::new(DateIntervalToArrayTransformer::new(
                    Some(parts.clone()),
                    widget == "text",
                )),
                false,
            )?;
        }
        match string_option(options, "input")?.as_str() {
            "string" => builder.add_model_transformer(
                Arc::new(ReversedTransformer::new(Arc::new(
                    DateIntervalToStringTransformer::new(&format),
                ))),
                false,
            )?,
            "array" => builder.add_model_transformer(
                Arc::new(ReversedTransformer::new(Arc::new(
                    DateIntervalToArrayTransformer::new(Some(parts), false),
                ))),
                false,
            )?,
            _ => {}
        }
        Ok(())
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
            vars.insert(Key::from("with_invert"), option(options, "with_invert"));
            for part in TIME_PARTS {
                let name = format!("with_{part}");
                vars.insert(Key::from(name.as_str()), option(options, &name));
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
            Ok(
                if options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text"))
                {
                    Value::from("")
                } else {
                    Value::Array(PhpArray::new())
                },
            )
        });

        let placeholder_default = DefaultValue::lazy(|options| {
            Ok(if options.offset_get("required")?.is_truthy() {
                Value::Null
            } else {
                Value::from("")
            })
        });

        let placeholder_normalizer = OptionClosure::new(|options, placeholder| {
            let fill = |value: &Value| {
                let mut filled = PhpArray::new();
                for part in TIME_PARTS {
                    filled.insert(part, value.clone());
                }
                filled
            };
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

        let labels_normalizer = OptionClosure::new(|_options, labels| {
            let mut defaults = PhpArray::new();
            for part in [
                "years", "months", "days", "weeks", "hours", "minutes", "seconds",
            ] {
                defaults.insert(part, Value::Null);
            }
            defaults.insert("invert", Value::from("Negative interval"));
            let labels: PhpArray = match &labels {
                Value::Array(labels) => labels
                    .iter()
                    .filter(|(_, label)| !matches!(label, Value::Null))
                    .map(|(key, label)| (key.clone(), label.clone()))
                    .collect(),
                _ => PhpArray::new(),
            };
            Ok(Value::Array(php::array_replace(&defaults, &[&labels])))
        });

        let list =
            |values: &[&str]| Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))));

        (|| {
            resolver.set_defaults([
                ("with_years", DefaultValue::from(true)),
                ("with_months", DefaultValue::from(true)),
                ("with_days", DefaultValue::from(true)),
                ("with_weeks", DefaultValue::from(false)),
                ("with_hours", DefaultValue::from(false)),
                ("with_minutes", DefaultValue::from(false)),
                ("with_seconds", DefaultValue::from(false)),
                ("with_invert", DefaultValue::from(false)),
                ("years", range(0, 100)),
                ("months", range(0, 12)),
                ("weeks", range(0, 52)),
                ("days", range(0, 31)),
                ("hours", range(0, 24)),
                ("minutes", range(0, 60)),
                ("seconds", range(0, 60)),
                ("widget", DefaultValue::from("choice")),
                ("input", DefaultValue::from("dateinterval")),
                ("placeholder", placeholder_default),
                ("by_reference", DefaultValue::from(true)),
                ("error_bubbling", DefaultValue::from(false)),
                // If initialized with a \DateInterval object, FormType initializes
                // this option to "\DateInterval". Since the internal, normalized
                // representation is not \DateInterval, but an array, we need to unset
                // this option.
                ("data_class", DefaultValue::from(Value::Null)),
                ("compound", compound),
                ("empty_data", empty_data),
                ("labels", DefaultValue::from(PhpArray::new())),
                (
                    "invalid_message",
                    DefaultValue::from("Please choose a valid date interval."),
                ),
            ])?;
            resolver.set_normalizer("placeholder", placeholder_normalizer)?;
            resolver.set_normalizer("labels", labels_normalizer)?;

            resolver.set_allowed_values("input", list(&["dateinterval", "string", "array"]))?;
            resolver.set_allowed_values(
                "widget",
                list(&["single_text", "text", "integer", "choice"]),
            )?;
            // Don't clone \DateInterval classes, as i.e. format()
            // does not work after that
            resolver.set_allowed_values("by_reference", Value::Bool(true))?;

            for name in TIME_PARTS {
                resolver.set_allowed_types(name, "array")?;
            }
            for part in TIME_PARTS {
                resolver.set_allowed_types(format!("with_{part}").as_str(), "bool")?;
            }
            resolver.set_allowed_types("with_invert", "bool")?;
            resolver.set_allowed_types("labels", "array")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "dateinterval".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
