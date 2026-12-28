//! `Intl`: the data directory and the ICU versions.
//!
//! Upstream: symfony/intl Intl.php

use crate::Error;

/// `Intl`.
#[derive(Debug)]
pub struct Intl;

impl Intl {
    /// The number of resource bundles to buffer.
    pub const BUFFER_SIZE: usize = 10;
    /// The directory name of the currency data.
    pub const CURRENCY_DIR: &str = "currencies";
    /// The directory name of the language data.
    pub const LANGUAGE_DIR: &str = "languages";
    /// The directory name of the script data.
    pub const SCRIPT_DIR: &str = "scripts";
    /// The directory name of the locale data.
    pub const LOCALE_DIR: &str = "locales";
    /// The directory name of the region data.
    pub const REGION_DIR: &str = "regions";
    /// The directory name of the timezone data.
    pub const TIMEZONE_DIR: &str = "timezones";

    /// `isExtensionLoaded()`: ext/intl's place is taken by php2rust-intl
    /// and Rust's ICU4X, so it is.
    #[must_use]
    pub const fn is_extension_loaded() -> bool {
        true
    }

    /// `getIcuVersion()`: `INTL_ICU_VERSION` of the PHP this port follows
    /// (8.4.27 on ICU 78.3).
    #[must_use]
    #[expect(clippy::unnecessary_wraps, reason = "PHP's ?string")]
    pub const fn get_icu_version() -> Option<&'static str> {
        Some("78.3")
    }

    /// `getIcuDataVersion()`: the ICU version of the data
    /// (`Resources/data/version.txt`).
    ///
    /// # Errors
    ///
    /// None: the file is compiled in. PHP warns and returns `""` when it
    /// cannot read the file.
    #[expect(clippy::unnecessary_wraps, reason = "the callers handle an error")]
    pub fn get_icu_data_version() -> Result<String, Error> {
        Ok(include_str!("../Resources/data/version.txt")
            .trim()
            .to_owned())
    }

    /// `getIcuStubVersion()`.
    #[must_use]
    pub const fn get_icu_stub_version() -> &'static str {
        "79.1"
    }

    /// `getDataDirectory()`: `Resources/data` of this crate.
    #[must_use]
    pub const fn get_data_directory() -> &'static str {
        concat!(env!("CARGO_MANIFEST_DIR"), "/Resources/data")
    }
}
