//! Port of Symfony\Component\Form\Extension\Core\Type\LanguageType.php.
//!
//! symfony-intl is always there, so the "symfony/intl is required"
//! `LogicException` cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/LanguageType.php

use std::any::Any;

use php_value::{Key, PhpArray, Value};
use symfony_intl::Languages;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::intl_choices::{array_flip, closure_error, intl_error, loader, optional_string};
use super::{choice_type, resolver_error};
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::exception::{Class, Error};
use crate::form_type_interface::FormTypeInterface;

/// `LanguageType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\LanguageType";

/// `LanguageType`: a choice of the languages, by their alpha-2 (or
/// alpha-3) codes.
#[derive(Debug, Default, Clone, Copy)]
pub struct LanguageType;

/// The languages, each named in its own language
/// (`choice_self_translation`).
fn self_translated_languages(use_alpha3_codes: bool) -> Result<PhpArray, symfony_intl::Error> {
    let mut languages_list = PhpArray::new();
    for alpha2_code in Languages::get_language_codes()? {
        let entry = (|| {
            let language_code = if use_alpha3_codes {
                Languages::get_alpha3_code(&alpha2_code)?
            } else {
                alpha2_code.clone()
            };
            let name = Languages::get_name(&alpha2_code, Some(&alpha2_code))?;
            Ok::<_, symfony_intl::Error>((language_code, name))
        })();
        match entry {
            Ok((language_code, name)) => {
                languages_list.insert(Key::from(language_code.as_str()), Value::from(name));
            }
            // ignore errors like "Couldn't read the indices for the locale 'meta'"
            Err(e) if e.is_missing_resource() => {}
            Err(e) => return Err(e),
        }
    }
    Ok(languages_list)
}

impl FormTypeInterface for LanguageType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let choice_translation_locale = optional_string(options, "choice_translation_locale")?;
            let use_alpha3_codes = options.offset_get("alpha3")?.is_truthy();
            let choice_self_translation = options
                .offset_get("choice_self_translation")?
                .identical(&Value::Bool(true));
            let vary = Value::from(PhpArray::list([
                choice_translation_locale
                    .clone()
                    .map_or(Value::Null, Value::from),
                Value::Bool(use_alpha3_codes),
                Value::Bool(choice_self_translation),
            ]));
            Ok(loader(
                this,
                move || {
                    let locale = choice_translation_locale.as_deref();
                    let languages_list = if choice_self_translation {
                        self_translated_languages(use_alpha3_codes)
                    } else if use_alpha3_codes {
                        Languages::get_alpha3_names(locale)
                    } else {
                        Languages::get_names(locale)
                    };
                    languages_list
                        .map(|list| array_flip(&list))
                        .map_err(|e| intl_error(&e))
                },
                &vary,
            ))
        });
        let choice_self_translation_normalizer = OptionClosure::new(|options, value| {
            if value.identical(&Value::Bool(true))
                && options.offset_get("choice_translation_locale")?.is_truthy()
            {
                return Err(closure_error(&Error::new(
                    Class::Logic,
                    "Cannot use the \"choice_self_translation\" and \"choice_translation_locale\" options at the same time. Remove one of them.",
                )));
            }
            Ok(value)
        });
        (|| {
            resolver.set_defaults([
                ("choice_loader", choice_loader),
                ("choice_translation_domain", DefaultValue::from(false)),
                ("choice_translation_locale", DefaultValue::from(Value::Null)),
                ("alpha3", DefaultValue::from(false)),
                ("choice_self_translation", DefaultValue::from(false)),
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid language."),
                ),
            ])?;
            resolver.set_allowed_types("choice_self_translation", ["bool"])?;
            resolver.set_allowed_types("choice_translation_locale", ["null", "string"])?;
            resolver.set_allowed_types("alpha3", "bool")?;
            resolver.set_normalizer(
                "choice_self_translation",
                choice_self_translation_normalizer,
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "language".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
