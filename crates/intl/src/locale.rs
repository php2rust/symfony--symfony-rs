//! `Locale`: the fallback chain of locales.
//!
//! Upstream: symfony/intl Locale.php

use std::cell::RefCell;

use php2rs_compatibility_tools::intl::{Subtag, locale_compose, locale_parse};

thread_local! {
    /// `self::$defaultFallback`.
    static DEFAULT_FALLBACK: RefCell<Option<String>> = RefCell::new(Some("en".to_owned()));
}

/// `Locale` (`\Locale`'s own methods are php-intl's `Locale`).
#[derive(Debug)]
pub struct Locale;

impl Locale {
    /// `setDefaultFallback($locale)`.
    pub fn set_default_fallback(locale: Option<&str>) {
        DEFAULT_FALLBACK.set(locale.map(str::to_owned));
    }

    /// `getDefaultFallback()`.
    #[must_use]
    pub fn get_default_fallback() -> Option<String> {
        DEFAULT_FALLBACK.with_borrow(Clone::clone)
    }

    /// `getFallback($locale)`: the locale without its last subtag, the
    /// default fallback for a language, `root` for the default fallback
    /// itself.
    #[must_use]
    pub fn get_fallback(locale: &str) -> Option<String> {
        let default_fallback = Self::get_default_fallback();
        let mut sub_tags = locale_parse(locale)
            .unwrap_or_else(|| vec![("language".to_owned(), locale.to_owned())]);
        if sub_tags.len() == 1 {
            let language = sub_tags
                .iter()
                .find(|(k, _)| k == "language")
                .map(|(_, v)| v.as_str());
            if default_fallback.as_deref() != Some("root")
                && default_fallback.as_deref() == language
            {
                return Some("root".to_owned());
            }
            // Don't return default fallback for "root", "meta" or others
            // Normal locales have two or three letters
            if locale.len() < 4 {
                return default_fallback;
            }
            return None;
        }
        sub_tags.pop();
        let sub_tags: Vec<(&str, Subtag)> = sub_tags
            .iter()
            .map(|(k, v)| (k.as_str(), Subtag::String(v.clone())))
            .collect();
        locale_compose(&sub_tags).ok().flatten()
    }
}
