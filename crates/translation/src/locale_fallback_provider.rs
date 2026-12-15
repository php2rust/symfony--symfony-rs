//! Port of Symfony\Component\Translation\LocaleFallbackProvider.php: the
//! locales a translation falls back to, from ICU's parent locales, then
//! the locale with its last subtag removed (`locale_parse()` and
//! `locale_compose()`, the intl extension being loaded), then the
//! configured fallbacks.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation LocaleFallbackProvider.php

use php_intl::{Subtag, locale_compose, locale_parse};
use php_value::PhpString;

use crate::exception::{Class, Error};
use crate::resources::parents::PARENTS;

/// `LocaleFallbackProvider`.
#[derive(Clone, Debug, Default)]
pub struct LocaleFallbackProvider {
    locale_fallbacks: Vec<PhpString>,
}

impl LocaleFallbackProvider {
    /// `new LocaleFallbackProvider($localeFallbacks)`: the fallback locales
    /// to add _after_ the ones derived from ICU information; an invalid one
    /// throws.
    pub fn new(locale_fallbacks: Vec<PhpString>) -> Result<Self, Error> {
        for locale in &locale_fallbacks {
            Self::validate_locale(locale.as_bytes())?;
        }
        Ok(Self { locale_fallbacks })
    }

    /// `computeFallbackLocales($locale)`.
    pub fn compute_fallback_locales(&self, locale: &[u8]) -> Result<Vec<PhpString>, Error> {
        Self::validate_locale(locale)?;

        let origin_locale = locale;
        let mut locales: Vec<PhpString> = Vec::new();
        let mut add = |locale: PhpString| {
            if !locales.contains(&locale) {
                locales.push(locale);
            }
        };

        let mut current = Some(locale.to_vec());
        while let Some(locale) = current.take().filter(|l| !l.is_empty() && l != b"0") {
            current = if let Some(parent) = parent_of(&locale) {
                (parent != "root").then(|| parent.as_bytes().to_vec())
            } else {
                shortened(&locale)
            };

            if let Some(locale) = &current {
                add(PhpString::from(locale.as_slice()));
            }
        }

        for fallback in &self.locale_fallbacks {
            if fallback.as_bytes() == origin_locale {
                continue;
            }

            add(fallback.clone());
        }

        Ok(locales)
    }

    /// `validateLocale($locale)`: throws if the locale contains invalid
    /// characters (`/^[a-z0-9@_\.\-]*$/i`).
    pub fn validate_locale(locale: &[u8]) -> Result<(), Error> {
        // `$` also matches before a final newline.
        let body = locale.strip_suffix(b"\n").unwrap_or(locale);
        if body
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'_' | b'.' | b'-'))
        {
            return Ok(());
        }
        let mut message = b"Invalid \"".to_vec();
        message.extend_from_slice(locale);
        message.extend_from_slice(b"\" locale.");
        Err(Error::new(Class::InvalidArgument, message))
    }
}

/// `$parentLocales[$locale] ?? null`.
fn parent_of(locale: &[u8]) -> Option<&'static str> {
    PARENTS
        .binary_search_by(|(l, _)| l.as_bytes().cmp(locale))
        .ok()
        .map(|i| PARENTS[i].1)
}

/// `locale_compose()` of `locale_parse($locale)` without its last subtag;
/// `None` for a single subtag or an empty composition.
fn shortened(locale: &[u8]) -> Option<Vec<u8>> {
    let mut sub_tags = locale_parse(&String::from_utf8_lossy(locale))?;
    if sub_tags.len() <= 1 {
        return None;
    }
    sub_tags.pop();
    let sub_tags: Vec<(&str, Subtag)> = sub_tags
        .iter()
        .map(|(k, v)| (k.as_str(), Subtag::String(v.clone())))
        .collect();
    locale_compose(&sub_tags)
        .ok()
        .flatten()
        .filter(|l| !l.is_empty() && l != "0")
        .map(String::into_bytes)
}
