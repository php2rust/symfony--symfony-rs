//! Port of Symfony\Component\String\Slugger\AsciiSlugger.php.
//!
//! `withEmoji()` needs symfony/emoji (feature `emoji`); without it,
//! `with_emoji()` refuses anything but `false` with upstream's
//! `LogicException`, as PHP does without the package.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/string Slugger/AsciiSlugger.php

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use icu_transliterator::Transliterator;
#[cfg(feature = "emoji")]
use symfony_emoji::EmojiTransliterator;
use symfony_translation_contracts::LocaleAwareInterface;

use super::SluggerInterface;
use crate::UnicodeString;
use crate::abstract_string::{AbstractString, Replacement};
use crate::abstract_unicode_string::AsciiRule;
use crate::exception::{Error, Result};
use crate::preg::Regex;

const LOCALE_TO_TRANSLITERATOR_ID: [(&str, &str); 27] = [
    ("am", "Amharic-Latin"),
    ("ar", "Arabic-Latin"),
    ("az", "Azerbaijani-Latin"),
    ("be", "Belarusian-Latin"),
    ("bg", "Bulgarian-Latin"),
    ("bn", "Bengali-Latin"),
    ("de", "de-ASCII"),
    ("el", "Greek-Latin"),
    ("fa", "Persian-Latin"),
    ("he", "Hebrew-Latin"),
    ("hy", "Armenian-Latin"),
    ("ka", "Georgian-Latin"),
    ("kk", "Kazakh-Latin"),
    ("ky", "Kirghiz-Latin"),
    ("ko", "Korean-Latin"),
    ("mk", "Macedonian-Latin"),
    ("mn", "Mongolian-Latin"),
    ("or", "Oriya-Latin"),
    ("ps", "Pashto-Latin"),
    ("ru", "Russian-Latin"),
    ("sr", "Serbian-Latin"),
    ("sr_Cyrl", "Serbian-Latin"),
    ("th", "Thai-Latin"),
    ("tk", "Turkmen-Latin"),
    ("uk", "Ukrainian-Latin"),
    ("uz", "Uzbek-Latin"),
    ("zh", "Han-Latin"),
];

/// A `$symbolsMap` closure: `fn(string, locale) -> string`.
pub type SymbolsClosure = Arc<dyn Fn(&str, Option<&str>) -> String + Send + Sync>;

/// `$symbolsMap`: replacements per locale, or a closure of the string and
/// the locale.
#[derive(Clone)]
pub enum SymbolsMap {
    /// `[locale => [symbol => replacement]]`, in PHP's array order.
    Map(Vec<(String, Vec<(String, String)>)>),
    Closure(SymbolsClosure),
}

impl std::fmt::Debug for SymbolsMap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Map(map) => f.debug_tuple("Map").field(map).finish(),
            Self::Closure(_) => f.write_str("Closure"),
        }
    }
}

impl Default for SymbolsMap {
    /// `['en' => ['@' => 'at', '&' => 'and']]`.
    fn default() -> Self {
        Self::Map(vec![(
            "en".to_owned(),
            vec![
                ("@".to_owned(), "at".to_owned()),
                ("&".to_owned(), "and".to_owned()),
            ],
        )])
    }
}

/// `$emoji`: `false`, `true` (the slug's locale) or a locale.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Emoji {
    /// `false`: no emoji transliterator.
    #[default]
    Off,
    /// `true`: the emoji names of the slug's locale.
    SameLocale,
    /// A locale whose emoji names are used.
    Locale(String),
}

impl From<bool> for Emoji {
    fn from(emoji: bool) -> Self {
        if emoji { Self::SameLocale } else { Self::Off }
    }
}

impl From<&str> for Emoji {
    fn from(locale: &str) -> Self {
        Self::Locale(locale.to_owned())
    }
}

/// `AsciiSlugger`.
#[derive(Debug)]
pub struct AsciiSlugger {
    default_locale: Option<String>,
    emoji: Emoji,
    symbols_map: SymbolsMap,
    /// `$transliterators`: the transliterator of each locale (`None`: the
    /// locale has none).
    transliterators: Mutex<HashMap<String, Option<Transliterator>>>,
}

impl Clone for AsciiSlugger {
    fn clone(&self) -> Self {
        Self {
            default_locale: self.default_locale.clone(),
            emoji: self.emoji.clone(),
            symbols_map: self.symbols_map.clone(),
            transliterators: Mutex::new(self.cache().clone()),
        }
    }
}

impl Default for AsciiSlugger {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl AsciiSlugger {
    /// `new AsciiSlugger($defaultLocale, $symbolsMap)`.
    #[must_use]
    pub fn new(default_locale: Option<&str>, symbols_map: Option<SymbolsMap>) -> Self {
        Self {
            default_locale: default_locale.map(str::to_owned),
            emoji: Emoji::Off,
            symbols_map: symbols_map.unwrap_or_default(),
            transliterators: Mutex::new(HashMap::new()),
        }
    }

    fn cache(&self) -> std::sync::MutexGuard<'_, HashMap<String, Option<Transliterator>>> {
        self.transliterators
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `withEmoji($emoji)`: `true` uses the slug's locale, `false`
    /// disables emoji, and a locale uses that locale.
    ///
    /// # Errors
    ///
    /// Upstream's `LogicException` for anything but `false` without
    /// symfony/emoji (feature `emoji`).
    pub fn with_emoji(&self, emoji: impl Into<Emoji>) -> Result<Self> {
        let emoji = emoji.into();
        if emoji != Emoji::Off && !cfg!(feature = "emoji") {
            return Err(Error::Logic(
                "You cannot use the \"Symfony\\Component\\String\\Slugger\\AsciiSlugger::withEmoji()\" method as the \"symfony/emoji\" package is not installed. Try running \"composer require symfony/emoji\".".to_owned(),
            ));
        }
        let mut new = self.clone();
        new.emoji = emoji;
        Ok(new)
    }

    /// `createEmojiTransliterator($locale)`.
    #[cfg(feature = "emoji")]
    fn create_emoji_transliterator(&self, locale: Option<&str>) -> Option<EmojiTransliterator> {
        let locale = match &self.emoji {
            Emoji::Off => return None,
            Emoji::SameLocale => locale,
            Emoji::Locale(locale) => Some(locale.as_str()),
        };
        let mut locale = locale.map(|l| l.replace('-', "_"));
        while let Some(l) = locale {
            if let Ok(transliterator) =
                EmojiTransliterator::create(&format!("emoji-{l}"), EmojiTransliterator::FORWARD)
            {
                return Some(transliterator);
            }
            locale = parent_locale(Some(&l));
        }
        None
    }

    /// `createTransliterator($locale)`.
    fn create_transliterator(&self, locale: &str) -> Option<Transliterator> {
        let locale = locale.replace('-', "_");
        let mut cache = self.cache();
        if let Some(found) = cache.get(&locale) {
            return found.clone();
        }
        let create = |id: &str| {
            Transliterator::create(&format!("{id}/BGN")).or_else(|| Transliterator::create(id))
        };
        if let Some(id) = transliterator_id(&locale) {
            let transliterator = create(id);
            cache.insert(locale, transliterator.clone());
            return transliterator;
        }
        // Locale not supported and no parent, fallback to any-latin
        let Some(parent) = parent_locale(Some(&locale)) else {
            cache.insert(locale, None);
            return None;
        };
        // Try to use the parent locale (ie. try "de" for "de_AT") and cache both locales
        if let Some(id) = transliterator_id(&parent) {
            let transliterator = create(id);
            cache.insert(locale, transliterator.clone());
            cache.insert(parent, transliterator.clone());
            return transliterator;
        }
        cache.insert(locale, None);
        None
    }
}

fn transliterator_id(locale: &str) -> Option<&'static str> {
    LOCALE_TO_TRANSLITERATOR_ID
        .iter()
        .find(|(l, _)| *l == locale)
        .map(|(_, id)| *id)
}

/// `getParentLocale($locale)`.
fn parent_locale(locale: Option<&str>) -> Option<String> {
    let locale = locale.filter(|l| !l.is_empty() && *l != "0")?;
    let i = locale.replace('-', "_").rfind('_')?;
    Some(locale[..i].to_owned())
}

impl SluggerInterface for AsciiSlugger {
    fn slug(&self, string: &str, separator: &str, locale: Option<&str>) -> Result<UnicodeString> {
        let locale = locale.or(self.default_locale.as_deref());
        let truthy = locale.filter(|l| !l.is_empty() && *l != "0");

        let mut transliterator = Vec::new();
        if truthy.is_some_and(|l| l == "de" || l.starts_with("de_") || l.starts_with("de-")) {
            // Use the shortcut for German in UnicodeString::ascii() if possible (faster and no requirement on intl)
            transliterator.push(AsciiRule::rule("de-ASCII"));
        } else if let Some(l) = truthy {
            transliterator.extend(self.create_transliterator(l).map(AsciiRule::Transliterator));
        }

        #[cfg(feature = "emoji")]
        if let Some(emoji_transliterator) = self.create_emoji_transliterator(locale) {
            transliterator.push(AsciiRule::closure(move |s| {
                emoji_transliterator.transliterate_str(s)
            }));
        }

        let mut string = Cow::Borrowed(string);
        if let SymbolsMap::Closure(symbols_map) = &self.symbols_map {
            // If the symbols map is passed as a closure, there is no need to fallback to the parent locale
            // as the closure can just provide substitutions for all locales of interest.
            string = Cow::Owned(symbols_map(&string, locale));
        }

        let map = if let SymbolsMap::Map(maps) = &self.symbols_map {
            let find = |key: &str| maps.iter().find(|(l, _)| l == key).map(|(_, map)| map);
            find(locale.unwrap_or_default())
                .or_else(|| parent_locale(locale).and_then(|parent| find(&parent)))
        } else {
            None
        };

        let mut unicode_string = UnicodeString::new(&string);

        // Non-ASCII symbols must be replaced before ascii() transliterates them; letters are left to ascii()
        let symbol = Regex::new(b"/[^\\x00-\\x7F\\p{L}\\p{Mn}\\p{Mc}]/u", "preg_match")?;
        for (char, replace) in map.into_iter().flatten() {
            if symbol.first(char.as_bytes(), 0)?.is_some() {
                unicode_string =
                    unicode_string.replace(char.as_bytes(), format!(" {replace} ").as_bytes())?;
            }
        }

        unicode_string = unicode_string.ascii(&transliterator)?;

        for (char, replace) in map.into_iter().flatten() {
            unicode_string =
                unicode_string.replace(char.as_bytes(), format!(" {replace} ").as_bytes())?;
        }

        unicode_string
            .replace_matches(b"/[^A-Za-z0-9]++/", Replacement::Text(separator.as_bytes()))?
            .trim(Some(separator.as_bytes()))
    }
}

impl LocaleAwareInterface for AsciiSlugger {
    fn set_locale(&mut self, locale: &str) {
        self.default_locale = Some(locale.to_owned());
    }

    fn get_locale(&self) -> String {
        self.default_locale.clone().unwrap_or_default()
    }
}
