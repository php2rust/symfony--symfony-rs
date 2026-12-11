//! Port of Symfony\Component\Form\Extension\Core\Type\CountryType.php.
//!
//! symfony-intl is always there, so the "symfony/intl is required"
//! `LogicException` cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/CountryType.php

use std::any::Any;

use php_value::{PhpArray, Value};
use symfony_intl::Countries;
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::intl_choices::{array_flip, intl_error, loader, optional_string};
use super::{choice_type, resolver_error};
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `CountryType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\CountryType";

/// `CountryType`: a choice of the countries, by their alpha-2 (or alpha-3)
/// codes.
#[derive(Debug, Default, Clone, Copy)]
pub struct CountryType;

impl FormTypeInterface for CountryType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let choice_translation_locale = optional_string(options, "choice_translation_locale")?;
            let alpha3 = options.offset_get("alpha3")?.is_truthy();
            let vary = Value::from(PhpArray::list([
                choice_translation_locale
                    .clone()
                    .map_or(Value::Null, Value::from),
                Value::Bool(alpha3),
            ]));
            Ok(loader(
                this,
                move || {
                    let locale = choice_translation_locale.as_deref();
                    let names = if alpha3 {
                        Countries::get_alpha3_names(locale)
                    } else {
                        Countries::get_names(locale)
                    };
                    names
                        .map(|names| array_flip(&names))
                        .map_err(|e| intl_error(&e))
                },
                &vary,
            ))
        });
        (|| {
            resolver.set_defaults([
                ("choice_loader", choice_loader),
                ("choice_translation_domain", DefaultValue::from(false)),
                ("choice_translation_locale", DefaultValue::from(Value::Null)),
                ("alpha3", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid country."),
                ),
            ])?;
            resolver.set_allowed_types("choice_translation_locale", ["null", "string"])?;
            resolver.set_allowed_types("alpha3", "bool")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "country".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
