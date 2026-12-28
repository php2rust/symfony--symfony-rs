//! PHP's `\Collator` with `NUMERIC_COLLATION` on: `new \Collator($locale)`,
//! `setAttribute(\Collator::NUMERIC_COLLATION, \Collator::ON)` and
//! `asort()`, on ICU4X's collation (php-intl's `Collator` has no
//! attributes).
//!
//! A POSIX locale (`en_US_POSIX`, ICU's default without `LANG`) sorts by
//! the root collation: ICU4X has no POSIX collation.
//!
//! Upstream: none

use std::cmp::Ordering;

use icu_collator::options::CollatorOptions;
use icu_collator::preferences::CollationNumericOrdering;
use icu_collator::{CollatorBorrowed, CollatorPreferences};
use icu_locale_core::Locale;
use php2rs_compatibility_tools::intl::{locale_parse, zend_sort};
use php2rs_compatibility_tools::value::numeric::numeric_value;
use php2rs_compatibility_tools::value::{PhpString, Thrown, Value, ops};

use crate::exception::Error;

/// A `\Collator` of a locale that compares digits by their value.
pub(crate) struct NumericCollator {
    inner: CollatorBorrowed<'static>,
}

/// `new \Collator()` failed.
fn constructor_failed() -> Error {
    Error::php(Thrown::new("IntlException", "Constructor failed", 0))
}

/// The ICU4X locale of an ICU locale string, `None` when ICU cannot read
/// it.
fn icu_locale(locale: &str) -> Option<Locale> {
    let parts = locale_parse(locale)?;
    let get = |key: &str| {
        parts
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    };
    let mut tag = get("language").unwrap_or("und").to_owned();
    for part in ["script", "region"].into_iter().filter_map(get) {
        tag.push('-');
        tag.push_str(part);
    }

    // "de@collation=phonebook"
    let collation = locale
        .split_once('@')
        .into_iter()
        .flat_map(|(_, keywords)| keywords.split(';'))
        .filter_map(|keyword| keyword.split_once('='))
        .find(|(key, _)| key.trim().eq_ignore_ascii_case("collation"))
        .map(|(_, value)| value.trim().to_ascii_lowercase());
    if let Some(collation) = collation {
        tag.push_str("-u-co-");
        tag.push_str(match collation.as_str() {
            "phonebook" => "phonebk",
            "traditional" => "trad",
            "dictionary" => "dict",
            "gb2312han" => "gb2312",
            other => other,
        });
    }

    Locale::try_from_str(&tag)
        .or_else(|_| Locale::try_from_str("und"))
        .ok()
}

impl NumericCollator {
    /// `new \Collator($locale)` with the numeric collation on.
    pub(crate) fn new(locale: &str) -> Result<Self, Error> {
        let locale = icu_locale(locale).ok_or_else(constructor_failed)?;
        let mut preferences = CollatorPreferences::from(&locale);
        preferences.numeric_ordering = Some(CollationNumericOrdering::True);
        let inner = CollatorBorrowed::try_new(preferences, CollatorOptions::default())
            .map_err(|_| constructor_failed())?;
        Ok(Self { inner })
    }

    /// How `asort()` compares two strings: numeric strings as numbers, as
    /// PHP's `<=>`, all others by the collation.
    fn compare(&self, a: &PhpString, b: &PhpString) -> Ordering {
        if numeric_value(a.as_bytes()).is_some() && numeric_value(b.as_bytes()).is_some() {
            return ops::spaceship(&Value::String(a.clone()), &Value::String(b.clone())).cmp(&0);
        }
        self.inner
            .compare(&a.to_string_lossy(), &b.to_string_lossy())
    }

    /// `asort($array)`: the entries by their string.
    pub(crate) fn asort<T>(&self, entries: &mut [(PhpString, T)]) {
        zend_sort(entries, |(a, _), (b, _)| self.compare(a, b));
    }
}
