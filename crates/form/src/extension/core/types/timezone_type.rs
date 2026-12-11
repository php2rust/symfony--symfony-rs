//! Port of Symfony\Component\Form\Extension\Core\Type\TimezoneType.php.
//!
//! symfony-intl and the intl extension (php-intl's `IntlTimeZone`) are
//! always there, so the "is required" `LogicException`s cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TimezoneType.php

use std::any::Any;
use std::sync::Arc;

use php_date::DateTimeZone;
use php_intl::{IntlTimeZone, UNKNOWN_ZONE_ID};
use php_value::{Key, PhpArray, Thrown, Value};
use symfony_intl::Timezones;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::intl_choices::{array_flip, closure_error, intl_error, loader, optional_string};
use super::{choice_type, option, resolver_error};
use crate::callable::Callable;
use crate::choice_list::ChoiceList;
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::choice_list::values::choice_loader_value;
use crate::exception::{Class, Error};
use crate::extension::core::data_transformer::{
    DateTimeZoneToStringTransformer, IntlTimeZoneToStringTransformer,
};
use crate::form_builder_interface::FormBuilderInterface;
use crate::form_type_interface::FormTypeInterface;

/// `TimezoneType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\TimezoneType";

/// `TimezoneType`: a choice of the time zones.
#[derive(Debug, Default, Clone, Copy)]
pub struct TimezoneType;

/// `'Etc/Unknown' === \IntlTimeZone::createTimeZone($timezone)->getID()`.
fn is_unknown_to_intl(timezone: &str) -> Result<bool, Error> {
    let zone = IntlTimeZone::create_time_zone(timezone)
        .map_err(|e| Error::php(Thrown::new("Unsupported", e.to_string(), 0)))?;
    Ok(zone.get_id() == UNKNOWN_ZONE_ID)
}

/// `getPhpTimezones($input)`.
fn get_php_timezones(input: &str) -> Result<PhpArray, Error> {
    let mut timezones = PhpArray::new();

    let identifiers = DateTimeZone::list_identifiers(DateTimeZone::ALL, None)
        .map_err(|e| Error::php(Thrown::new("ValueError", e.to_string(), 0)))?;
    for timezone in identifiers {
        if input == "intltimezone" && is_unknown_to_intl(&timezone)? {
            continue;
        }

        let name = timezone.replace('/', " / ").replace('_', " ");
        timezones.insert(Key::from(name.as_str()), Value::from(timezone));
    }

    Ok(timezones)
}

/// `getIntlTimezones($input, $locale)`.
fn get_intl_timezones(input: &str, locale: Option<&str>) -> Result<PhpArray, Error> {
    let mut timezones = array_flip(&Timezones::get_names(locale).map_err(|e| intl_error(&e))?);

    if input == "intltimezone" {
        for (name, timezone) in timezones.clone().iter() {
            if is_unknown_to_intl(
                &timezone
                    .to_php_string()
                    .unwrap_or_default()
                    .to_string_lossy(),
            )? {
                timezones.remove(name);
            }
        }
    }

    Ok(timezones)
}

impl FormTypeInterface for TimezoneType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn build_form(
        &self,
        builder: &dyn FormBuilderInterface,
        options: &PhpArray,
    ) -> Result<(), Error> {
        let multiple = option(options, "multiple").is_truthy();
        let input = option(options, "input");
        if input.identical(&Value::from("datetimezone")) {
            builder.add_model_transformer(
                Arc::new(DateTimeZoneToStringTransformer::new(multiple)),
                false,
            )?;
        } else if input.identical(&Value::from("intltimezone")) {
            builder.add_model_transformer(
                Arc::new(IntlTimeZoneToStringTransformer::new(multiple)),
                false,
            )?;
        }
        Ok(())
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let input = options
                .offset_get("input")?
                .to_php_string()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();

            if options.offset_get("intl")?.is_truthy() {
                let choice_translation_locale =
                    optional_string(options, "choice_translation_locale")?;
                let vary = Value::from(PhpArray::list([
                    Value::from(input.as_str()),
                    choice_translation_locale
                        .clone()
                        .map_or(Value::Null, Value::from),
                ]));
                return Ok(loader(
                    this,
                    move || get_intl_timezones(&input, choice_translation_locale.as_deref()),
                    &vary,
                ));
            }

            let vary = Value::from(input.as_str());
            Ok(choice_loader_value(ChoiceList::lazy_for_id(
                this,
                Callable::new(move |_| get_php_timezones(&input).map(Value::from)),
                &vary,
            )))
        });
        let choice_translation_locale_normalizer = OptionClosure::new(|options, value| {
            if !matches!(value, Value::Null) && !options.offset_get("intl")?.is_truthy() {
                return Err(closure_error(&Error::new(
                    Class::Logic,
                    "The \"choice_translation_locale\" option can only be used if the \"intl\" option is set to true.",
                )));
            }

            Ok(value)
        });
        (|| {
            resolver.set_defaults([
                ("intl", DefaultValue::from(false)),
                ("choice_loader", choice_loader),
                ("choice_translation_domain", DefaultValue::from(false)),
                ("choice_translation_locale", DefaultValue::from(Value::Null)),
                ("input", DefaultValue::from("string")),
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid timezone."),
                ),
                ("regions", DefaultValue::from(DateTimeZone::ALL)),
            ])?;

            resolver.set_allowed_types("intl", ["bool"])?;

            resolver.set_allowed_types("choice_translation_locale", ["null", "string"])?;
            resolver.set_normalizer(
                "choice_translation_locale",
                choice_translation_locale_normalizer,
            )?;

            resolver.set_allowed_values(
                "input",
                Value::from(PhpArray::list([
                    Value::from("string"),
                    Value::from("datetimezone"),
                    Value::from("intltimezone"),
                ])),
            )?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "timezone".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
