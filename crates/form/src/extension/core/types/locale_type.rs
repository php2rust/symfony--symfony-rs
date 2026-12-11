//! Port of Symfony\Component\Form\Extension\Core\Type\LocaleType.php.
//!
//! symfony-intl is always there, so the "symfony/intl is required"
//! `LogicException` cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/LocaleType.php

use std::any::Any;

use php_value::Value;
use symfony_intl::Locales;
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::intl_choices::{array_flip, intl_error, loader, optional_string};
use super::{choice_type, resolver_error};
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `LocaleType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\LocaleType";

/// `LocaleType`: a choice of the locales.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocaleType;

impl FormTypeInterface for LocaleType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let choice_translation_locale = optional_string(options, "choice_translation_locale")?;
            let vary = choice_translation_locale
                .clone()
                .map_or(Value::Null, Value::from);
            Ok(loader(
                this,
                move || {
                    Locales::get_names(choice_translation_locale.as_deref())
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
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid locale."),
                ),
            ])?;
            resolver.set_allowed_types("choice_translation_locale", ["null", "string"])?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "locale".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
