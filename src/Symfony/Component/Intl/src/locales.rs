//! `Locales`: the locales and their names.
//!
//! Upstream: symfony/intl Locales.php

use php_value::{PhpArray, Value};

use crate::Error;
use crate::intl::Intl;
use crate::resource_bundle::{array_entry, asort, string_entry, strings};

/// `Locales`.
#[derive(Debug)]
pub struct Locales;

fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::LOCALE_DIR)
}

impl Locales {
    /// `getLocales()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_locales() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Locales"], Some("meta")).map(|a| strings(&a))
    }

    /// `getAliases()`: alias to locale.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_aliases() -> Result<PhpArray, Error> {
        array_entry(&path(), &["Aliases"], Some("meta"))
    }

    /// `exists($locale)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(locale: &str) -> Result<bool, Error> {
        match string_entry(&path(), &["Names", locale], None) {
            Ok(_) => Ok(true),
            Err(e) if e.is_missing_resource() => Ok(Self::get_aliases()?
                .values()
                .any(|v| matches!(v, Value::String(s) if s.as_bytes() == locale.as_bytes()))),
            Err(e) => Err(e),
        }
    }

    /// `getName($locale, $displayLocale)`: an alias by its locale's name.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown locale.
    pub fn get_name(locale: &str, display_locale: Option<&str>) -> Result<String, Error> {
        match string_entry(&path(), &["Names", locale], display_locale) {
            Err(e) if e.is_missing_resource() => {
                let aliases = Self::get_aliases()?;
                let Some((alias_key, _)) = aliases.iter().find(
                    |(_, v)| matches!(v, Value::String(s) if s.as_bytes() == locale.as_bytes()),
                ) else {
                    return Err(e);
                };
                let target = String::from_utf8_lossy(&alias_key.bytes()).into_owned();
                string_entry(&path(), &["Names", &target], display_locale)
            }
            result => result,
        }
    }

    /// `getNames($displayLocale)`: locale to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        asort(
            &array_entry(&path(), &["Names"], display_locale)?,
            display_locale,
        )
    }
}
