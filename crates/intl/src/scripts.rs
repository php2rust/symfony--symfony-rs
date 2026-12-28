//! `Scripts`: the writing systems and their names.
//!
//! Upstream: symfony/intl Scripts.php

use php2rs_compatibility_tools::value::PhpArray;

use crate::Error;
use crate::intl::Intl;
use crate::resource_bundle::{array_entry, asort, read_name, read_names, strings};

/// `Scripts`.
#[derive(Debug)]
pub struct Scripts;

pub(crate) fn path() -> String {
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
        match read_name(&path(), script, None, true) {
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
        read_name(&path(), script, display_locale, true)
    }

    /// `getNames($displayLocale)`: script to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        asort(&read_names(&path(), display_locale, true)?, display_locale)
    }
}
