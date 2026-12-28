//! Port of Symfony\Component\Form\Extension\Core\Type\LocaleType.php.
//!
//! symfony-intl is always there, so the "symfony/intl is required"
//! `LogicException` cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/LocaleType.php

use std::any::Any;
use std::collections::HashMap;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_intl::Locales;
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::intl_choices::{choice_translation_locale, intl_error, loader};
use super::{choice_type, resolver_error};
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `LocaleType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\LocaleType";

/// `LocaleType`: a choice of the locales.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocaleType;

/// The codes by the names of the locales. A name that several locales have
/// gets the code.
fn labelled(names: &PhpArray) -> PhpArray {
    let mut counts: HashMap<Key, usize> = HashMap::new();
    for name in names.values().filter_map(Key::from_value) {
        *counts.entry(name).or_default() += 1;
    }
    let mut choices = PhpArray::new();
    for (code, name) in names.iter() {
        let Some(name) = Key::from_value(name) else {
            continue;
        };
        let label = if counts.get(&name).is_some_and(|count| *count > 1) {
            let mut label = name.bytes().into_owned();
            label.extend_from_slice(b" (");
            label.extend_from_slice(&code.bytes());
            label.push(b')');
            Key::from_bytes(&label)
        } else {
            name
        };
        choices.insert(label, Value::from(code.clone()));
    }
    choices
}

impl FormTypeInterface for LocaleType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let choice_translation_locale = choice_translation_locale(options)?;
            let vary = Value::from(choice_translation_locale.as_str());
            Ok(loader(
                this,
                move || {
                    Locales::get_names(Some(&choice_translation_locale))
                        .map(|names| labelled(&names))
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
