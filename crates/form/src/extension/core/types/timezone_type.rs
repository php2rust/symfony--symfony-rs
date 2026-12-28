//! Port of Symfony\Component\Form\Extension\Core\Type\TimezoneType.php.
//!
//! symfony-intl and the intl extension (php-intl's `IntlTimeZone`) are
//! always there, so the "is required" `LogicException`s cannot happen.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/Type/TimezoneType.php

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::intl::{IntlTimeZone, UNKNOWN_ZONE_ID};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value};
use symfony_intl::Timezones;
use symfony_options_resolver::{DefaultValue, OptionClosure, OptionsResolver};

use super::intl_choices::{choice_translation_locale, closure_error, intl_error};
use super::{choice_type, option, resolver_error};
use crate::callable::Callable;
use crate::choice_list::factory::caching_factory_decorator::object_id;
use crate::choice_list::loader::choice_loader_interface::{ChoiceLoaderInterface, ChoiceLoaderRef};
use crate::choice_list::loader::{CallbackChoiceLoader, IntlCallbackChoiceLoader};
use crate::choice_list::values::choice_loader_value;
use crate::choice_list::{ChoiceList, ChoiceListRef};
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

/// `\DateTimeZone::listIdentifiers(\DateTimeZone::ALL)`.
fn list_identifiers() -> Result<Vec<String>, Error> {
    DateTimeZone::list_identifiers(DateTimeZone::ALL, None)
        .map_err(|e| Error::php(Thrown::new("ValueError", e.to_string(), 0)))
}

/// `getPhpTimezones($input)`.
fn get_php_timezones(input: &str) -> Result<PhpArray, Error> {
    let mut timezones = PhpArray::new();

    for timezone in list_identifiers()? {
        if input == "intltimezone" && is_unknown_to_intl(&timezone)? {
            continue;
        }

        let name = timezone.replace('/', " / ").replace('_', " ");
        timezones.insert(Key::from(name.as_str()), Value::from(timezone));
    }

    Ok(timezones)
}

/// The names of the time zones, each with its identifiers.
type Zones = Vec<(Key, Vec<PhpString>)>;

/// `getIntlZones($locale)`: the identifiers by their name.
fn get_intl_zones(locale: &str) -> Result<Zones, Error> {
    let mut zones = Zones::new();
    let mut positions = HashMap::new();

    let names = Timezones::get_names(Some(locale)).map_err(|e| intl_error(&e))?;
    for (timezone, name) in names.iter() {
        let Some(name) = Key::from_value(name) else {
            continue;
        };
        let timezone = PhpString::from(timezone.bytes().into_owned());
        let position = *positions.entry(name.clone()).or_insert_with(|| {
            zones.push((name, Vec::new()));
            zones.len() - 1
        });
        if let Some((_, identifiers)) = zones.get_mut(position) {
            identifiers.push(timezone);
        }
    }

    Ok(zones)
}

/// `getOfferedIntlTimezones($zones, $input)`: the offered identifier by
/// the name of the zone.
fn get_offered_intl_timezones(zones: &Zones, input: &str) -> Result<PhpArray, Error> {
    let canonical: HashSet<Vec<u8>> = list_identifiers()?
        .into_iter()
        .map(String::into_bytes)
        .collect();
    let mut timezones = PhpArray::new();

    for (name, identifiers) in zones {
        let offered = identifiers
            .iter()
            .rfind(|identifier| canonical.contains(identifier.as_bytes()))
            .or_else(|| identifiers.first());
        let Some(timezone) = offered else {
            continue;
        };

        if input != "intltimezone" || !is_unknown_to_intl(&timezone.to_string_lossy())? {
            timezones.insert(name.clone(), Value::String(timezone.clone()));
        }
    }

    Ok(timezones)
}

/// `getIntlTimezones($input, $locale)`.
fn get_intl_timezones(input: &str, locale: &str) -> Result<PhpArray, Error> {
    get_offered_intl_timezones(&get_intl_zones(locale)?, input)
}

/// "UTC" and "Etc/UTC", the same zone.
fn utc_group() -> Vec<PhpString> {
    vec![PhpString::from("UTC"), PhpString::from("Etc/UTC")]
}

/// The offered identifiers of a zone's other identifiers.
type Aliases = HashMap<PhpString, PhpString>;

/// `getIntlIdentifierAliases($input, $locale)`.
///
/// ICU keys a zone and its legacy aliases under one display name, of which
/// the choice list can offer only one identifier. The others are mapped to
/// the offered one so that a value stored before it was picked keeps
/// designating the same choice.
///
/// "UTC" is the only identifier of the PHP list the ICU data does not
/// carry; it lists "Etc/UTC" for that zone instead, so the pair has to be
/// told apart from the data.
fn get_intl_identifier_aliases(input: &str, locale: &str) -> Result<Aliases, Error> {
    let zones = get_intl_zones(locale)?;
    let offered = get_offered_intl_timezones(&zones, input)?;

    let mut groups: Vec<_> = zones
        .into_iter()
        .map(|(_, identifiers)| identifiers)
        .collect();
    groups.push(utc_group());

    Ok(map_to_offered_identifier(&groups, &offered))
}

/// `getPhpIdentifierAliases($input)`.
fn get_php_identifier_aliases(input: &str) -> Result<Aliases, Error> {
    Ok(map_to_offered_identifier(
        &[utc_group()],
        &get_php_timezones(input)?,
    ))
}

/// `mapToOfferedIdentifier($groups, array_flip($offered))`.
fn map_to_offered_identifier(groups: &[Vec<PhpString>], offered: &PhpArray) -> Aliases {
    let offered: HashSet<PhpString> = offered.values().filter_map(Value::to_php_string).collect();
    let mut aliases = Aliases::new();

    for group in groups {
        if let Some(timezone) = group.iter().find(|timezone| offered.contains(*timezone)) {
            for alias in group.iter().filter(|alias| *alias != timezone) {
                aliases.insert(alias.clone(), timezone.clone());
            }
        }
    }

    aliases
}

/// The loader of `resolveIdentifiers($loader, $aliases)`: the aliases of an
/// offered identifier stand for it.
struct IdentifierResolver {
    loader: ChoiceLoaderRef,
    identifiers: Box<dyn Fn() -> Result<Aliases, Error> + Send + Sync>,
    aliases: OnceLock<Aliases>,
}

impl IdentifierResolver {
    fn create(
        loader: ChoiceLoaderRef,
        identifiers: impl Fn() -> Result<Aliases, Error> + Send + Sync + 'static,
    ) -> ChoiceLoaderRef {
        Arc::new(Self {
            loader,
            identifiers: Box::new(identifiers),
            aliases: OnceLock::new(),
        })
    }

    /// `resolve($timezones)`.
    fn resolve(&self, timezones: &PhpArray) -> Result<PhpArray, Error> {
        let aliases = if let Some(aliases) = self.aliases.get() {
            aliases
        } else {
            let aliases = (self.identifiers)()?;
            self.aliases.get_or_init(|| aliases)
        };

        let mut resolved = PhpArray::new();
        for (key, timezone) in timezones.iter() {
            let timezone = match timezone {
                Value::String(alias) => aliases.get(alias).map_or_else(
                    || timezone.clone(),
                    |offered| Value::String(offered.clone()),
                ),
                _ => timezone.clone(),
            };
            resolved.insert(key.clone(), timezone);
        }
        Ok(resolved)
    }
}

impl ChoiceLoaderInterface for IdentifierResolver {
    fn load_choice_list(&self, value: Option<&Callable>) -> Result<ChoiceListRef, Error> {
        self.loader.load_choice_list(value)
    }

    fn load_choices_for_values(
        &self,
        values: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.loader
            .load_choices_for_values(&self.resolve(values)?, value)
    }

    fn load_values_for_choices(
        &self,
        choices: &PhpArray,
        value: Option<&Callable>,
    ) -> Result<PhpArray, Error> {
        self.loader
            .load_values_for_choices(&self.resolve(choices)?, value)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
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
                let choice_translation_locale = choice_translation_locale(options)?;
                let vary = Value::from(PhpArray::list([
                    Value::from(input.as_str()),
                    Value::from(choice_translation_locale.as_str()),
                ]));
                let (alias_input, alias_locale) =
                    (input.clone(), choice_translation_locale.clone());
                let loader = IntlCallbackChoiceLoader::new(Callable::new(move |_| {
                    get_intl_timezones(&input, &choice_translation_locale).map(Value::from)
                }));
                return Ok(choice_loader_value(ChoiceList::loader_for_id(
                    this,
                    IdentifierResolver::create(Arc::new(loader), move || {
                        get_intl_identifier_aliases(&alias_input, &alias_locale)
                    }),
                    &vary,
                )));
            }

            let vary = Value::from(input.as_str());
            let alias_input = input.clone();
            let loader = CallbackChoiceLoader::new(Callable::new(move |_| {
                get_php_timezones(&input).map(Value::from)
            }));
            Ok(choice_loader_value(ChoiceList::loader_for_id(
                this,
                IdentifierResolver::create(Arc::new(loader), move || {
                    get_php_identifier_aliases(&alias_input)
                }),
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

            resolver.set_deprecated(
                "regions",
                "symfony/form",
                "8.2",
                "The \"%name%\" option is deprecated. It has had no effect since 5.0 and will be removed in 9.0.",
            )?;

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
