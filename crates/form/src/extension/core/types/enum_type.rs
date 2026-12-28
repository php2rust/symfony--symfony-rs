//! Port of Symfony\Component\Form\Extension\Core\Type\EnumType.php.
//!
//! The enums are the ones declared with [`crate::php::register_enum`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/EnumType.php

use std::any::Any;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_options_resolver::{AllowedValue, DefaultValue, OptionsResolver};

use super::base_type::TRANSLATABLE_INTERFACE;
use super::intl_choices::closure_error;
use super::{choice_type, resolver_error};
use crate::callable::Callable;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;
use crate::php;

/// `EnumType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\EnumType";

/// `EnumType`: a choice of the cases of an enum.
#[derive(Debug, Default, Clone, Copy)]
pub struct EnumType;

/// `$case->$property` of an enum case.
fn case_property(case: &Value, property: &str) -> Value {
    case.as_object()
        .and_then(|object| object.properties().get(&Key::from(property)).cloned())
        .unwrap_or(Value::Null)
}

/// `$options['class']` as a string.
fn class_option(options: &OptionsResolver) -> Result<String, Error> {
    match options.offset_get("class") {
        Ok(Value::String(class)) => Ok(class.to_string_lossy().into_owned()),
        Ok(_) => Ok(String::new()),
        Err(e) => Err(resolver_error(&e)),
    }
}

/// `static function (\UnitEnum $choice, int|string $key): string|TranslatableInterface`.
fn choice_label(arguments: &[Value]) -> Value {
    let choice = arguments.first().cloned().unwrap_or(Value::Null);
    match arguments.get(1) {
        // Key is an integer, use the enum's name (or translatable)
        Some(Value::Int(_)) => {
            if php::instance_of(&choice, TRANSLATABLE_INTERFACE) {
                choice
            } else {
                case_property(&choice, "name")
            }
        }
        // Key is a string, use it as the label
        Some(key) => key.clone(),
        None => Value::Null,
    }
}

impl FormTypeInterface for EnumType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let choices = DefaultValue::lazy(|options| {
            let class = class_option(options).map_err(|e| closure_error(&e))?;
            Ok(Value::from(PhpArray::list(
                php::enum_cases(&class).unwrap_or_default(),
            )))
        });
        let choice_label = DefaultValue::lazy(|_| {
            Ok(Callable::new(|arguments| Ok(choice_label(arguments))).to_value())
        });
        let choice_value = DefaultValue::lazy(|options| {
            let class = class_option(options).map_err(|e| closure_error(&e))?;
            if !php::is_backed_enum(&class) {
                return Ok(Value::Null);
            }

            Ok(Callable::new(|arguments| {
                let choice = arguments.first().cloned().unwrap_or(Value::Null);
                if matches!(choice, Value::Null) {
                    return Ok(Value::Null);
                }

                Ok(case_property(&choice, "value")
                    .to_php_string()
                    .map_or(Value::Null, Value::String))
            })
            .to_value())
        });
        (|| {
            resolver.set_required("class")?;
            resolver.set_allowed_types("class", "string")?;
            resolver.set_allowed_values(
                "class",
                AllowedValue::closure(|class| {
                    Ok(match class {
                        Value::String(class) => php::enum_exists(&class.to_string_lossy()),
                        _ => false,
                    })
                }),
            )?;
            resolver.set_default("choices", choices)?;
            resolver.set_default("choice_label", choice_label)?;
            resolver.set_default("choice_value", choice_value)?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
