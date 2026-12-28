//! `Countries`: the regions, their names and their ISO 3166 codes.
//!
//! Upstream: symfony/intl Countries.php

use std::cell::Cell;
use std::env;

use php2rs_compatibility_tools::value::filter::{FILTER_VALIDATE_BOOLEAN, filter_var};
use php2rs_compatibility_tools::value::{PhpArray, Value};

use crate::Error;
use crate::data::bundle::reader::array_merge;
use crate::intl::Intl;
use crate::resource_bundle::{
    array_entry, asort, key, read_name, read_names, string_entry, strings,
};

thread_local! {
    /// `self::$withUserAssigned`.
    static WITH_USER_ASSIGNED: Cell<Option<bool>> = const { Cell::new(None) };
}

/// `Countries`.
#[derive(Debug)]
pub struct Countries;

pub(crate) fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::REGION_DIR)
}

fn meta(index: &str) -> Result<PhpArray, Error> {
    array_entry(&path(), &[index], Some("meta"))
}

fn exists(result: Result<String, Error>) -> Result<bool, Error> {
    match result {
        Ok(_) => Ok(true),
        Err(e) if e.is_missing_resource() => Ok(false),
        Err(e) => Err(e),
    }
}

/// The user-assigned entry first (with them), then the ISO one.
fn with_user_assigned(
    user_assigned: &[&str],
    iso: &[&str],
    locale: Option<&str>,
) -> Result<String, Error> {
    if Countries::with_user_assigned(None) {
        match string_entry(&path(), user_assigned, locale) {
            Err(e) if e.is_missing_resource() => {}
            result => return result,
        }
    }
    string_entry(&path(), iso, locale)
}

impl Countries {
    /// `getCountryCodes()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_country_codes() -> Result<Vec<String>, Error> {
        Self::merged("Regions", "UserAssignedRegions").map(|a| strings(&a))
    }

    fn merged(iso: &str, user_assigned: &str) -> Result<PhpArray, Error> {
        let codes = meta(iso)?;
        if !Self::with_user_assigned(None) {
            return Ok(codes);
        }
        Ok(array_merge(&codes, &meta(user_assigned)?))
    }

    /// `getAlpha3Codes()`: alpha-2 to alpha-3 code.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_alpha3_codes() -> Result<PhpArray, Error> {
        Self::merged("Alpha2ToAlpha3", "UserAssignedAlpha2ToAlpha3")
    }

    /// `getNumericCodes()`: alpha-2 to numeric code.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_numeric_codes() -> Result<PhpArray, Error> {
        Self::merged("Alpha2ToNumeric", "UserAssignedAlpha2ToNumeric")
    }

    /// `getAlpha3Code($alpha2Code)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_alpha3_code(alpha2_code: &str) -> Result<String, Error> {
        with_user_assigned(
            &["UserAssignedAlpha2ToAlpha3", alpha2_code],
            &["Alpha2ToAlpha3", alpha2_code],
            Some("meta"),
        )
    }

    /// `getAlpha2Code($alpha3Code)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_alpha2_code(alpha3_code: &str) -> Result<String, Error> {
        with_user_assigned(
            &["UserAssignedAlpha3ToAlpha2", alpha3_code],
            &["Alpha3ToAlpha2", alpha3_code],
            Some("meta"),
        )
    }

    /// `getNumericCode($alpha2Code)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_numeric_code(alpha2_code: &str) -> Result<String, Error> {
        with_user_assigned(
            &["UserAssignedAlpha2ToNumeric", alpha2_code],
            &["Alpha2ToNumeric", alpha2_code],
            Some("meta"),
        )
    }

    /// `getAlpha2FromNumeric($numericCode)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_alpha2_from_numeric(numeric_code: &str) -> Result<String, Error> {
        // Use an underscore prefix to force numeric strings with leading
        // zeros to remain as strings
        let index = format!("_{numeric_code}");
        with_user_assigned(
            &["UserAssignedNumericToAlpha2", &index],
            &["NumericToAlpha2", &index],
            Some("meta"),
        )
    }

    /// `exists($alpha2Code)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(alpha2_code: &str) -> Result<bool, Error> {
        exists(Self::get_alpha3_code(alpha2_code))
    }

    /// `alpha3CodeExists($alpha3Code)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn alpha3_code_exists(alpha3_code: &str) -> Result<bool, Error> {
        exists(Self::get_alpha2_code(alpha3_code))
    }

    /// `numericCodeExists($numericCode)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn numeric_code_exists(numeric_code: &str) -> Result<bool, Error> {
        exists(Self::get_alpha2_from_numeric(numeric_code))
    }

    /// `getName($country, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown country.
    pub fn get_name(country: &str, display_locale: Option<&str>) -> Result<String, Error> {
        if Self::with_user_assigned(None) {
            match string_entry(&path(), &["UserAssignedNames", country], display_locale) {
                Err(e) if e.is_missing_resource() => {}
                result => return result,
            }
        }
        read_name(&path(), country, display_locale, true)
    }

    /// `getAlpha3Name($alpha3Code, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown code.
    pub fn get_alpha3_name(
        alpha3_code: &str,
        display_locale: Option<&str>,
    ) -> Result<String, Error> {
        Self::get_name(&Self::get_alpha2_code(alpha3_code)?, display_locale)
    }

    /// `getNames($displayLocale)`: alpha-2 code to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        let names = read_names(&path(), display_locale, true)?;
        if !Self::with_user_assigned(None) {
            return asort(&names, display_locale);
        }
        let user_assigned = array_entry(&path(), &["UserAssignedNames"], display_locale)?;
        asort(&array_merge(&names, &user_assigned), display_locale)
    }

    /// `getAlpha3Names($displayLocale)`: alpha-3 code to name, sorted by
    /// name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_alpha3_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        let mut alpha3_names = PhpArray::new();
        for (alpha2_code, name) in Self::get_names(display_locale)?.iter() {
            let code = Self::get_alpha3_code(&String::from_utf8_lossy(&alpha2_code.bytes()))?;
            alpha3_names.insert(key(&code), name.clone());
        }
        Ok(alpha3_names)
    }

    /// `withUserAssigned($withUserAssigned)`: with `None`, whether the
    /// user-assigned codes (`XK`, Kosovo) are included, read once from the
    /// `SYMFONY_INTL_WITH_USER_ASSIGNED` environment variable
    /// (`FILTER_VALIDATE_BOOLEAN`); with a value, sets it.
    pub fn with_user_assigned(with_user_assigned: Option<bool>) -> bool {
        WITH_USER_ASSIGNED.with(|cell| {
            if let Some(value) = with_user_assigned {
                cell.set(Some(value));
                return value;
            }
            if let Some(value) = cell.get() {
                return value;
            }
            let variable = env::var("SYMFONY_INTL_WITH_USER_ASSIGNED")
                .map_or(Value::Bool(false), |v| Value::String(v.as_str().into()));
            let value = matches!(
                filter_var(&variable, FILTER_VALIDATE_BOOLEAN, &Value::Null),
                Ok(Value::Bool(true))
            );
            cell.set(Some(value));
            value
        })
    }
}
