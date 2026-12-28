//! Port of Symfony\Component\Form\Extension\Core\Type\CurrencyType.php.
//!
//! symfony-intl is always there, so the "symfony/intl is required"
//! `LogicException` cannot happen. The dates are php-date's.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/CurrencyType.php

use std::any::Any;

use php2rs_compatibility_tools::date::object::date_of;
use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_intl::{Currencies, Validity};
use symfony_options_resolver::exception::{Class as ResolverClass, Error as ResolverError};
use symfony_options_resolver::{DefaultValue, OptionsResolver};

use super::intl_choices::{array_flip, choice_translation_locale, intl_error, loader};
use super::{choice_type, resolver_error};
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::exception::Error;
use crate::form_type_interface::FormTypeInterface;

/// `CurrencyType::class`.
pub const CLASS: &str = "Symfony\\Component\\Form\\Extension\\Core\\Type\\CurrencyType";

/// `CurrencyType`: a choice of the currencies.
#[derive(Debug, Default, Clone, Copy)]
pub struct CurrencyType;

/// The filters of the currencies.
#[derive(Debug, Clone)]
struct Filters {
    choice_translation_locale: String,
    active_at: Option<DateTimeImmutable>,
    not_active_at: Option<DateTimeImmutable>,
    legal_tender: Option<bool>,
    include_undated: bool,
}

impl Filters {
    /// The currency names by their codes, flipped.
    fn choices(&self) -> Result<PhpArray, symfony_intl::Error> {
        let locale = Some(self.choice_translation_locale.as_str());
        if self.active_at.is_none() && self.not_active_at.is_none() && self.legal_tender.is_none() {
            return Ok(array_flip(&Currencies::get_names(locale)?));
        }

        let mut filtered_currency_names = PhpArray::new();

        let active = if self.active_at.is_some() {
            Some(true)
        } else if self.not_active_at.is_some() {
            Some(false)
        } else {
            None
        };
        let today;
        let date = match (&self.active_at, &self.not_active_at) {
            (Some(date), _) | (None, Some(date)) => date,
            (None, None) => {
                today = DateTimeImmutable::create_from_timestamp(
                    php2rs_compatibility_tools::value::clock::time(),
                )?;
                &today
            }
        };
        let validity = Validity {
            legal_tender: self.legal_tender,
            active,
            date: Some(date),
            include_undated: self.include_undated,
        };

        for code in Currencies::get_currency_codes()? {
            if !Currencies::is_valid_in_any_country(&code, &validity)? {
                continue;
            }

            filtered_currency_names.insert(
                Key::from(code.as_str()),
                Value::from(Currencies::get_name(&code, locale)?),
            );
        }

        Ok(array_flip(&filtered_currency_names))
    }

    /// `$choiceTranslationLocale.$dateCacheKey.$legalTenderCacheKey.(int)
    /// $includeUndated`.
    fn vary(&self) -> String {
        let legal_tender_cache_key = match self.legal_tender {
            None => "X",
            Some(true) => "1",
            Some(false) => "0",
        };

        // The date alone is ambiguous: "active_at" and "not_active_at" select opposite
        // sets of currencies, so the key must record which one the date came from.
        let date_cache_key = match (&self.active_at, &self.not_active_at) {
            (Some(date), _) => format!("A{}", date.format("Y-m-d\\TH:i:s")),
            (None, Some(date)) => format!("N{}", date.format("Y-m-d\\TH:i:s")),
            (None, None) => "X".to_owned(),
        };

        format!(
            "{}{date_cache_key}{legal_tender_cache_key}{}",
            self.choice_translation_locale,
            i64::from(self.include_undated)
        )
    }
}

/// `$options[$name]` as an optional date.
fn optional_date(
    options: &OptionsResolver,
    name: &str,
) -> Result<Option<DateTimeImmutable>, ResolverError> {
    Ok(date_of(&options.offset_get(name)?))
}

/// A date error as this component's error.
fn date_error(error: &php2rs_compatibility_tools::date::DateError) -> Error {
    Error::php(php2rs_compatibility_tools::date::object::thrown(error))
}

impl FormTypeInterface for CurrencyType {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn configure_options(&self, resolver: &OptionsResolver) -> Result<(), Error> {
        let this = object_id(self);
        let choice_loader = DefaultValue::lazy(move |options| {
            let filters = Filters {
                choice_translation_locale: choice_translation_locale(options)?,
                active_at: optional_date(options, "active_at")?,
                not_active_at: optional_date(options, "not_active_at")?,
                legal_tender: match options.offset_get("legal_tender")? {
                    Value::Bool(legal_tender) => Some(legal_tender),
                    _ => None,
                },
                include_undated: options.offset_get("include_undated")?.is_truthy(),
            };

            if filters.active_at.is_some() && filters.not_active_at.is_some() {
                return Err(ResolverError::new(
                    ResolverClass::InvalidOptions,
                    "The \"active_at\" and \"not_active_at\" options cannot be used together.",
                ));
            }

            let vary = Value::from(filters.vary());
            Ok(loader(
                this,
                move || filters.choices().map_err(|e| intl_error(&e)),
                &vary,
            ))
        });
        let utc = DateTimeZone::new("Etc/UTC").map_err(|e| date_error(&e))?;
        // new \DateTimeImmutable(gmdate('Y-m-d'), new \DateTimeZone('Etc/UTC'))
        let midnight = php2rs_compatibility_tools::value::clock::time().div_euclid(86_400) * 86_400;
        let today = DateTimeImmutable::create_from_timestamp(midnight)
            .map_err(|e| date_error(&e))?
            .set_timezone(&utc);
        (|| {
            resolver.set_defaults([
                ("choice_loader", choice_loader),
                ("choice_translation_domain", DefaultValue::from(false)),
                ("choice_translation_locale", DefaultValue::from(Value::Null)),
                ("active_at", DefaultValue::from(Value::new_object(today))),
                ("not_active_at", DefaultValue::from(Value::Null)),
                ("include_undated", DefaultValue::from(true)),
                ("legal_tender", DefaultValue::from(true)),
                (
                    "invalid_message",
                    DefaultValue::from("Please select a valid currency."),
                ),
            ])?;
            resolver.set_allowed_types("choice_translation_locale", ["null", "string"])?;
            resolver.set_allowed_types("active_at", ["\\DateTimeInterface", "null"])?;
            resolver.set_allowed_types("not_active_at", ["\\DateTimeInterface", "null"])?;
            resolver.set_allowed_types("legal_tender", ["bool", "null"])?;
            resolver.set_allowed_types("include_undated", "bool")?;
            Ok(())
        })()
        .map_err(|e| resolver_error(&e))
    }

    fn get_parent(&self) -> Option<String> {
        Some(choice_type::CLASS.to_owned())
    }

    fn get_block_prefix(&self) -> String {
        "currency".to_owned()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
