//! `Languages`: the languages, their names and their ISO 639 codes.
//!
//! Upstream: symfony/intl Languages.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::Error;
use crate::intl::Intl;
use crate::resource_bundle::{
    array_entry, asort, key, read_name, read_names, string_entry, strings,
};

/// `Languages`.
#[derive(Debug)]
pub struct Languages;

pub(crate) fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::LANGUAGE_DIR)
}

fn missing_to_false(result: Result<String, Error>) -> Result<bool, Error> {
    match result {
        Ok(_) => Ok(true),
        Err(e) if e.is_missing_resource() => Ok(false),
        Err(e) => Err(e),
    }
}

impl Languages {
    /// `getLanguageCodes()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_language_codes() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Languages"], Some("meta")).map(|a| strings(&a))
    }

    /// `exists($language)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(language: &str) -> Result<bool, Error> {
        missing_to_false(read_name(&path(), language, None, true))
    }

    /// `getName($language, $displayLocale)`: the name, else the localized
    /// name (`LocalizedNames`), else the name without the last `_` part.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown language.
    pub fn get_name(language: &str, display_locale: Option<&str>) -> Result<String, Error> {
        match read_name(&path(), language, display_locale, true) {
            Err(e) if e.is_missing_resource() => {
                match string_entry(&path(), &["LocalizedNames", language], display_locale) {
                    Err(e) if e.is_missing_resource() => match language.rfind('_') {
                        Some(i) => Self::get_name(&language[..i], display_locale),
                        None => Err(e),
                    },
                    result => result,
                }
            }
            result => result,
        }
    }

    /// `getNames($displayLocale)`: language to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        asort(&read_names(&path(), display_locale, true)?, display_locale)
    }

    /// `getAlpha3Code($language)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for a language without one.
    pub fn get_alpha3_code(language: &str) -> Result<String, Error> {
        string_entry(&path(), &["Alpha2ToAlpha3", language], Some("meta"))
    }

    /// `getAlpha2Code($language)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for a code without one.
    pub fn get_alpha2_code(language: &str) -> Result<String, Error> {
        string_entry(&path(), &["Alpha3ToAlpha2", language], Some("meta"))
    }

    /// `getAlpha3Codes()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_alpha3_codes() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Alpha3Languages"], Some("meta")).map(|a| strings(&a))
    }

    /// `alpha3CodeExists($language)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn alpha3_code_exists(language: &str) -> Result<bool, Error> {
        match Self::get_alpha2_code(language) {
            Ok(_) => Ok(true),
            Err(e) if e.is_missing_resource() => {
                // `isset(array_flip(self::getAlpha3Codes())[$language])`
                let wanted = key(language);
                Ok(Self::get_alpha3_codes()?
                    .iter()
                    .any(|code| key(code) == wanted))
            }
            Err(e) => Err(e),
        }
    }

    /// `getAlpha3Name($language, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_alpha3_name(language: &str, display_locale: Option<&str>) -> Result<String, Error> {
        match Self::get_alpha2_code(language).and_then(|c| Self::get_name(&c, display_locale)) {
            Err(e) if e.is_missing_resource() && language.len() == 3 => {
                Self::get_name(language, display_locale)
            }
            result => result,
        }
    }

    /// `getAlpha3Names($displayLocale)`: three-letter code to name, sorted
    /// by name; languages without a three-letter code are left out.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_alpha3_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        let mut alpha3_names = PhpArray::new();
        for (alpha2_code, name) in Self::get_names(display_locale)?.iter() {
            let alpha2_code = String::from_utf8_lossy(&alpha2_code.bytes()).into_owned();
            if alpha2_code.len() == 3 {
                alpha3_names.insert(key(&alpha2_code), name.clone());
                continue;
            }
            match Self::get_alpha3_code(&alpha2_code) {
                Ok(code) => alpha3_names.insert(key(&code), name.clone()),
                Err(e) if e.is_missing_resource() => {}
                Err(e) => return Err(e),
            }
        }
        Ok(alpha3_names)
    }
}
