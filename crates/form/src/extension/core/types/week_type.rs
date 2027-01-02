//! Port of Symfony\Component\Form\Extension\Core\Type\WeekType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/WeekType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::date_type::{current_year, part_empty_data, range, string_option};
use super::{array_option, choice_type, integer_type, option, resolver_error};
use crate::callback_transformer::CallbackTransformer;
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::Error;
use crate::extension::core::data_transformer::WeekToArrayTransformer;
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_interface::FormRef;
use crate::form_type_interface::FormTypeInterface;
use crate::form_view::FormViewRef;
use crate::php;
use crate::reversed_transformer::ReversedTransformer;

/// `WeekType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\WeekType";

/// The parts of a week.
const PARTS: [&str; 2] = ["year", "week"];

/// `WIDGETS[$widget]`.
fn widget_type(widget: &str) -> Option<&'static str> {
    match widget {
        "text" => Some(integer_type::CLASS),
        "choice" => Some(choice_type::CLASS),
        _ => None,
    }
}

/// `WeekType`: a week as one text field or as a year and a week field.
#[derive(Debug, Default, Clone, Copy)]
pub struct WeekType;

/// `array_combine($values, $values)`.
fn combine(values: &PhpArray) -> Result<PhpArray, Error> {
    let mut combined = PhpArray::new();
    for value in values.values() {
        combined.insert(php::array_key(value)?, value.clone());
    }
    Ok(combined)
}

/// The year and week fields of a compound week.
fn build_compound(
    builder: &dyn FormBuilderInterface,
    options: &PhpArray,
    widget: &str,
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
        let mut part_options = PhpArray::new();
        part_options.insert("error_bubbling", Value::Bool(true));
        part_options.insert("empty_data", part_empty_data(&empty_data, part));
        for name in ["invalid_message", "invalid_message_parameters"] {
            if !option(options, name).is_null() {
                part_options.insert(name, option(options, name));
            }
        }
        if widget == "choice" {
            // Only pass a subset of the options to children
            let values = array_option(options, &format!("{part}s"));
            part_options.insert("choices", Value::Array(combine(&values)?));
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
        builder.add(BuilderChild::from(part), widget_type(widget), part_options)?;
    }

    if string_option(options, "input")? == "array" {
        // the "string" input and the "single_text" widget already reject weeks that don't exist in the given year;
        // partial submissions (year or week missing) are left to the existing handling
        builder.add_view_transformer(
            Arc::new(CallbackTransformer::new(
                |value| Ok(value.clone()),
                |value| {
                    if let Value::Array(array) = value {
                        let week: PhpArray = PARTS
                            .iter()
                            .filter_map(|part| {
                                let value = array.get(&Key::from(*part))?;
                                (!value.is_null()).then(|| (Key::from(*part), value.clone()))
                            })
                            .collect();
                        if week.len() == PARTS.len() {
                            WeekToArrayTransformer.reverse_transform(&Value::Array(week))?;
                        }
                    }

                    Ok(value.clone())
                },
            )),
            false,
        )?;
    }
    Ok(())
}

impl FormTypeInterface for WeekType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        if string_option(options, "input")? == "string" {
            builder.add_model_transformer(Arc::new(WeekToArrayTransformer), false)?;
        }

        let widget = string_option(options, "widget")?;
        if widget == "single_text" {
            builder.add_view_transformer(
                Arc::new(ReversedTransformer::new(Arc::new(WeekToArrayTransformer))),
                false,
            )
        } else {
            build_compound(builder, options, &widget)
        }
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

            if option(options, "html5").is_truthy() {
                vars.insert(Key::from("type"), Value::from("week"));
            }
        });
        Ok(())
    }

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

        let html5 = DefaultValue::lazy(|options| {
            Ok(Value::Bool(
                options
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

        let html5_normalizer = OptionClosure::new(|options, html5| {
            if html5.is_truthy()
                && !options
                    .offset_get("widget")?
                    .identical(&Value::from("single_text"))
            {
                return Err(super::date_type::logic_error(format!(
                    "The \"widget\" option of \"{CLASS}\" must be set to \"single_text\" when the \"html5\" option is enabled."
                )));
            }

            Ok(html5)
        });

        let weeks: PhpArray = (1..=53)
            .map(|week| (Key::Int(week), Value::Int(week)))
            .collect();
        let year = current_year();
        let list =
            |values: &[&str]| Value::from(PhpArray::list(values.iter().map(|v| Value::from(*v))));

        (|| {
            resolver.set_defaults([
                ("years", range(year - 10, year + 10)),
                ("weeks", DefaultValue::from(weeks)),
                ("widget", DefaultValue::from("single_text")),
                ("input", DefaultValue::from("array")),
                ("placeholder", placeholder_default),
                ("html5", html5),
                ("error_bubbling", DefaultValue::from(false)),
                ("empty_data", empty_data),
                ("compound", compound),
                ("choice_translation_domain", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please enter a valid week."),
                ),
            ])?;

            resolver.set_normalizer("placeholder", placeholder_normalizer)?;
            resolver.set_normalizer(
                "choice_translation_domain",
                choice_translation_domain_normalizer,
            )?;
            resolver.set_normalizer("html5", html5_normalizer)?;

            resolver.set_allowed_values("input", list(&["string", "array"]))?;
            resolver.set_allowed_values("widget", list(&["single_text", "text", "choice"]))?;

            resolver.set_allowed_types("years", "int[]")?;
            resolver.set_allowed_types("weeks", "int[]")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "week".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// `['year' => $value, 'week' => $value]`.
fn fill(value: &Value) -> PhpArray {
    let mut filled = PhpArray::new();
    for part in PARTS {
        filled.insert(part, value.clone());
    }
    filled
}
