//! `Scripts`: the writing systems and their names.
//!
//! Upstream: symfony/intl Scripts.php

use php_value::PhpArray;

use crate::Error;
use crate::intl::Intl;
use crate::resource_bundle::{array_entry, asort, string_entry, strings};

/// `Scripts`.
#[derive(Debug)]
pub struct Scripts;

fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::SCRIPT_DIR)
}

impl Scripts {
    /// `getScriptCodes()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_script_codes() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Scripts"], Some("meta")).map(|a| strings(&a))
    }

    /// `exists($script)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(script: &str) -> Result<bool, Error> {
        match string_entry(&path(), &["Names", script], None) {
            Ok(_) => Ok(true),
            Err(e) if e.is_missing_resource() => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// `getName($script, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown script.
    pub fn get_name(script: &str, display_locale: Option<&str>) -> Result<String, Error> {
        string_entry(&path(), &["Names", script], display_locale)
    }

    /// `getNames($displayLocale)`: script to name, sorted by name.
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
