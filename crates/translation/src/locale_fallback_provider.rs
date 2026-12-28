//! Port of Symfony\Component\Translation\LocaleFallbackProvider.php: the
//! fallback locales of a locale, from ICU's parent locales
//! (`Resources/data/parents.json`, upstream's `parents.php` recorded as
//! JSON by `scripts/record.sh translation-translator`), then by dropping
//! the last sub-tag with `locale_parse()`/`locale_compose()` (the intl
//! extension's functions, which upstream uses when they exist), then the
//! configured ultimate fallbacks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation LocaleFallbackProvider.php

use std::collections::HashMap;
use std::sync::LazyLock;

use php2rs_compatibility_tools::intl::{Subtag, locale_compose, locale_parse};

use crate::exception::{Class, Error};

/// `Resources/data/parents.php`: a locale's ICU parent (`root` ends the
/// chain).
static PARENT_LOCALES: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../Resources/data/parents.json")).unwrap_or_default()
});

/// `LocaleFallbackProvider`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocaleFallbackProvider {
    locale_fallbacks: Vec<String>,
}

impl LocaleFallbackProvider {
    /// `new LocaleFallbackProvider($localeFallbacks)`: each one validated.
    pub fn new(locale_fallbacks: Vec<String>) -> Result<Self, Error> {
        for locale in &locale_fallbacks {
            Self::validate_locale(locale)?;
        }
        Ok(Self { locale_fallbacks })
    }

    /// `computeFallbackLocales($locale)`.
    pub fn compute_fallback_locales(&self, locale: &str) -> Result<Vec<String>, Error> {
        Self::validate_locale(locale)?;
        let origin = locale;
        let mut locales: Vec<String> = Vec::new();
        let add = |locale: String, locales: &mut Vec<String>| {
            if !locales.contains(&locale) {
                locales.push(locale);
            }
        };

        let mut current = Some(locale.to_owned());
        // `while ($locale)`: `""` and `"0"` end it
        while let Some(locale) = current.take().filter(|l| !l.is_empty() && l != "0") {
            let next = match PARENT_LOCALES
                .get(&locale)
                .filter(|p| !p.is_empty() && *p != "0")
            {
                Some(parent) => (parent != "root").then(|| parent.clone()),
                None => parent_by_subtags(&locale),
            };
            if let Some(next) = &next {
                add(next.clone(), &mut locales);
            }
            current = next;
        }

        for fallback in &self.locale_fallbacks {
            if fallback == origin {
                continue;
            }
            add(fallback.clone(), &mut locales);
        }
        Ok(locales)
    }

    /// `validateLocale($locale)`: `/^[a-z0-9@_\.\-]*$/i`.
    pub fn validate_locale(locale: &str) -> Result<(), Error> {
        let valid = locale
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'_' | b'.' | b'-'));
        if valid {
            Ok(())
        } else {
            Err(Error::new(
                Class::InvalidArgument,
                format!("Invalid \"{locale}\" locale."),
            ))
        }
    }
}

/// `locale_parse()`, its last sub-tag dropped, `locale_compose()`d; `None`
/// for a single sub-tag (or `false`/`""` from `locale_compose()`).
fn parent_by_subtags(locale: &str) -> Option<String> {
    let mut subtags = locale_parse(locale)?;
    if subtags.len() < 2 {
        return None;
    }
    subtags.pop();
    let subtags: Vec<(&str, Subtag)> = subtags
        .iter()
        .map(|(k, v)| (k.as_str(), Subtag::String(v.clone())))
        .collect();
    locale_compose(&subtags)
        .ok()
        .flatten()
        .filter(|l| !l.is_empty() && l != "0")
}
