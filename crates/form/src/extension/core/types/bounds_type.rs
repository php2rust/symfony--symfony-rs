//! Port of Symfony\Component\Form\Extension\Core\Type\BoundsType.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/BoundsType.php

use std::any::Any;
use std::sync::Arc;

use php2rs_compatibility_tools::value::ops::spaceship;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{DefaultValue, OptionsResolver};
use symfony_translation_contracts::TranslatorInterface;

use super::{array_option, option, resolver_error, text_type};
use crate::callable::Callable;
use crate::exception::{Class, Error};
use crate::form_builder_interface::{BuilderChild, FormBuilderInterface};
use crate::form_error::FormError;
use crate::form_event::listener;
use crate::form_type_interface::FormTypeInterface;
use crate::{form_events, php};

/// `BoundsType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\BoundsType";

/// `BoundsType`: renders a lower and an upper bound of the same inner
/// type.
#[derive(Default)]
pub struct BoundsType {
    translator: Option<Arc<dyn TranslatorInterface>>,
}

impl std::fmt::Debug for BoundsType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoundsType").finish_non_exhaustive()
    }
}

impl BoundsType {
    /// `new BoundsType($translator)`.
    pub fn new(translator: Option<Arc<dyn TranslatorInterface>>) -> Self {
        Self { translator }
    }

    /// The listener that reports bounds out of order.
    fn add_compare_listener(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let compare_option = option(options, "compare");
        let callback = if compare_option.identical(&Value::Bool(true)) {
            None
        } else {
            Some(Callable::from_value(&compare_option).ok_or_else(|| {
                Error::new(
                    Class::Logic,
                    "The \"compare\" option is a callable this port cannot call.",
                )
            })?)
        };
        let message_template = php::string_cast(&option(options, "compare_message"))?;
        let translator = self.translator.clone();

        builder.add_event_listener(
            form_events::POST_SUBMIT,
            listener(move |event| {
                let from = event.get_form().get("from")?;
                let to = event.get_form().get("to")?;

                // the normalized data, not the model one: it is the shape the inner
                // type reasons in, so a DateType is ordered as a date whatever its
                // "input" option turns it into
                let lower = from.get_norm_data()?;
                let upper = to.get_norm_data()?;

                // a half-open range has nothing to order, and a bound that failed
                // to transform already reports an error of its own
                if is_empty_bound(&lower) || is_empty_bound(&upper) {
                    return Ok(());
                }

                let order = match &callback {
                    Some(callback) => callback.call(&[lower, upper])?,
                    None => Value::Int(compare(&lower, &upper)?),
                };
                if spaceship(&Value::Int(0), &order) >= 0 {
                    return Ok(());
                }

                let message = match &translator {
                    Some(translator) => translator
                        .trans(
                            Some(message_template.as_bytes()),
                            &PhpArray::new(),
                            Some("validators"),
                            None,
                        )
                        .map_err(Error::php)?,
                    None => message_template.clone(),
                };

                // report it on the lower bound, the one that has to move to make the range valid
                from.add_error(FormError::new(
                    message.to_string_lossy().into_owned(),
                    Some(&message_template.to_string_lossy()),
                    PhpArray::new(),
                    None,
                    Value::Null,
                ))
            }),
            0,
        )
    }
}

/// `isEmptyBound($bound)`.
fn is_empty_bound(bound: &Value) -> bool {
    match bound {
        Value::Null => true,
        Value::String(bound) => bound.as_bytes().is_empty(),
        Value::Array(bound) => bound.is_empty(),
        _ => false,
    }
}

/// `$enum::cases()`.
fn enum_cases(class: &str) -> Option<Vec<Value>> {
    php::enum_cases(class).or_else(|| {
        symfony_php_classes::enum_cases(class)
            .map(|cases| cases.into_iter().map(Value::Object).collect())
    })
}

/// `compare($from, $to)`.
fn compare(from: &Value, to: &Value) -> Result<i64, Error> {
    if php::instance_of(from, "DateTimeInterface") && php::instance_of(to, "DateTimeInterface") {
        return Ok(spaceship(from, to));
    }

    // enums are ordered the way they are declared, which is the order the
    // inner type lists them in; this covers pure enums as well as backed ones
    if let (Some(a), Some(b)) = (from.as_object(), to.as_object())
        && php::instance_of(from, "UnitEnum")
        && a.class().eq_ignore_ascii_case(b.class())
        && let Some(cases) = enum_cases(a.class())
    {
        let position = |case: &Value| {
            cases
                .iter()
                .position(|c| c.identical(case))
                .and_then(|position| i64::try_from(position).ok())
                .map_or(Value::Bool(false), Value::Int)
        };
        return Ok(spaceship(&position(from), &position(to)));
    }

    for bound in [from, to] {
        if !matches!(
            bound,
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_)
        ) {
            return Err(Error::new(
                Class::Logic,
                format!(
                    "The \"compare\" option cannot order bounds of type \"{}\", pass a callable comparing them instead.",
                    bound.debug_type()
                ),
            ));
        }
    }

    Ok(spaceship(from, to))
}

impl FormTypeInterface for BoundsType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let mut from_options = PhpArray::new();
        let mut to_options = PhpArray::new();

        // when the form is compound the entries of the array are ignored in favor of children
        // data, so we need to handle the cascade setting here. A bound the parent says
        // nothing about keeps the empty data of the inner type. An empty data that is not
        // an array describes the range as a whole, the way the one FormType derives from
        // "data_class" does, and a lazy empty data per bound goes through
        // "from_options" / "to_options".
        if let Value::Array(empty_data) = builder.get_empty_data() {
            for (name, bound_options) in [("from", &mut from_options), ("to", &mut to_options)] {
                if let Some(empty) = empty_data.get(&Key::from(name)).filter(|e| !e.is_null()) {
                    bound_options.insert("empty_data", empty.clone());
                }
            }
        }

        // Append generic carry-along options. A bound that bubbles its errors moves them to
        // the range, away from the bound they are about, so error_bubbling goes down too.
        for pass_opt in ["required", "translation_domain", "error_bubbling"] {
            from_options.insert(pass_opt, option(options, pass_opt));
            to_options.insert(pass_opt, option(options, pass_opt));
        }

        let type_ = php::string_cast(&option(options, "type"))?
            .to_string_lossy()
            .into_owned();
        let common = array_option(options, "options");
        for (name, bound_options, own) in [
            ("from", from_options, "from_options"),
            ("to", to_options, "to_options"),
        ] {
            builder.add(
                BuilderChild::from(name),
                Some(&type_),
                php::array_merge(&[&bound_options, &common, &array_option(options, own)]),
            )?;
        }

        builder.add_event_listener(
            form_events::SUBMIT,
            listener(|event| {
                // an object is kept even when both bounds are empty, as FormType does
                if !matches!(event.get_data(), Value::Array(_)) {
                    return Ok(());
                }

                for name in ["from", "to"] {
                    if !is_empty_bound(&event.get_form().get(name)?.get_data()?) {
                        return Ok(());
                    }
                }

                event.set_data(Value::Null)
            }),
            0,
        )?;

        if !option(options, "compare").identical(&Value::Bool(false)) {
            self.add_compare_listener(builder, options)?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        (|| {
            resolver.set_defaults([
                ("type", DefaultValue::from(text_type::CLASS)),
                ("options", DefaultValue::from(PhpArray::new())),
                ("from_options", DefaultValue::from(PhpArray::new())),
                ("to_options", DefaultValue::from(PhpArray::new())),
                ("compare", DefaultValue::from(false)),
                (
                    "compare_message",
                    DefaultValue::from("The lower bound must not be greater than the upper bound."),
                ),
                ("error_bubbling", DefaultValue::from(false)),
            ])?;

            resolver.set_allowed_types("type", "string")?;
            resolver.set_allowed_types("options", "array")?;
            resolver.set_allowed_types("from_options", "array")?;
            resolver.set_allowed_types("to_options", "array")?;
            resolver.set_allowed_types("compare", ["bool", "callable"])?;
            resolver.set_allowed_types("compare_message", "string")?;
            resolver.set_allowed_values("compound", true)?;

            resolver.set_info("type", "The form type rendered for both bounds.")?;
            resolver.set_info("options", "The options passed to both bounds.")?;
            resolver.set_info(
                "from_options",
                "The options passed to the lower bound only. Merged over \"options\".",
            )?;
            resolver.set_info(
                "to_options",
                "The options passed to the upper bound only. Merged over \"options\".",
            )?;
            resolver.set_info(
                "compare",
                "Whether to check that the lower bound is not greater than the upper one. Scalars, DateTimeInterface and enums are ordered natively; any other inner type needs a callable comparing the two bounds the way \"<=>\" does.",
            )?;
            resolver.set_info(
                "compare_message",
                "The message reported on the lower bound when the bounds are out of order.",
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_block_prefix(&self) -> String {
        "bounds".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
