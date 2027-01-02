//! `Locales`: the locales and their names.
//!
//! Upstream: symfony/intl Locales.php

#![expect(
    clippy::disallowed_types,
    reason = "the cached subtags and patterns are shared with their readers"
)]

use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::intl::Intl;
use crate::resource_bundle::{
    array, array_entry, asort, key, read_entry, read_name, read_names, string, string_entry,
    strings, text,
};
use crate::{Error, Locale, countries, languages, scripts};

/// `Locales`.
#[derive(Debug)]
pub struct Locales;

/// A locale that can have a name, split into its subtags.
#[derive(Debug)]
struct Subtags {
    locale: String,
    language: String,
    script: Option<String>,
    region: Option<String>,
}

/// The `Pattern` and the `Separator` of the names in a locale.
type Patterns = Rc<(String, String)>;

thread_local! {
    /// `self::$subtags`.
    static SUBTAGS: OnceCell<Rc<[Subtags]>> = const { OnceCell::new() };
    /// `self::$patterns`, by display locale.
    static PATTERNS: RefCell<HashMap<String, Patterns>> = RefCell::new(HashMap::new());
}

/// `catch (MissingResourceException)`: `None` for a missing entry.
fn found<T>(result: Result<T, Error>) -> Result<Option<T>, Error> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(e) if e.is_missing_resource() => Ok(None),
        Err(e) => Err(e),
    }
}

fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::LOCALE_DIR)
}

impl Locales {
    /// `getLocales()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_locales() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Locales"], Some("meta")).map(|a| strings(&a))
    }

    /// `getAliases()`: alias to locale.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_aliases() -> Result<PhpArray, Error> {
        array_entry(&path(), &["Aliases"], Some("meta"))
    }

    /// `exists($locale)`.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(locale: &str) -> Result<bool, Error> {
        let display_locale = php2rs_compatibility_tools::intl::Locale::get_default();
        if found(read_locale_name(locale, &display_locale))?.is_some() {
            return Ok(true);
        }
        Ok(alias_of(locale)?.is_some())
    }

    /// `getName($locale, $displayLocale)`: an alias by its locale's name.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown locale.
    pub fn get_name(locale: &str, display_locale: Option<&str>) -> Result<String, Error> {
        let display_locale = display_locale.map_or_else(
            php2rs_compatibility_tools::intl::Locale::get_default,
            str::to_owned,
        );
        match read_locale_name(locale, &display_locale) {
            Err(e) if e.is_missing_resource() => match alias_of(locale)? {
                Some(aliased) => read_locale_name(&aliased, &display_locale),
                None => Err(e),
            },
            result => result,
        }
    }

    /// `getNames($displayLocale)`: locale to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        let names = match display_locale {
            Some(locale) => read_locale_names(locale)?,
            None => read_locale_names(&php2rs_compatibility_tools::intl::Locale::get_default())?,
        };
        asort(&names, display_locale)
    }
}

/// `array_search($locale, self::getAliases(), true)`.
fn alias_of(locale: &str) -> Result<Option<String>, Error> {
    Ok(Locales::get_aliases()?
        .iter()
        .find(|(_, v)| matches!(v, Value::String(s) if s.as_bytes() == locale.as_bytes()))
        .map(|(alias, _)| String::from_utf8_lossy(&alias.bytes()).into_owned()))
}

/// `readLocaleName($locale, $displayLocale)`: the name of a locale from
/// the names of its language, script and region.
///
/// The display locale or its parents must translate all these names,
/// otherwise the name is built in the default fallback locale (see
/// `Locale::get_default_fallback()`).
fn read_locale_name(locale: &str, display_locale: &str) -> Result<String, Error> {
    if let Some(subtags) = subtags()?.iter().find(|s| s.locale == locale) {
        for in_locale in display_locales(display_locale) {
            if let Some(name) = found(name_in(subtags, &in_locale))? {
                return Ok(name);
            }
        }
    }
    Err(Error::missing(format!(
        "The locale \"{locale}\" has no name in the locale \"{display_locale}\"."
    )))
}

/// The name of a locale, all its parts in one display locale.
fn name_in(subtags: &Subtags, in_locale: &str) -> Result<String, Error> {
    let language = read_name(
        &languages::path(),
        &subtags.language,
        Some(in_locale),
        false,
    )?;
    let script = match &subtags.script {
        Some(script) => Some(read_name(&scripts::path(), script, Some(in_locale), false)?),
        None => None,
    };
    let region = match &subtags.region {
        Some(region) => Some(read_region_name(region, in_locale)?),
        None => None,
    };
    let patterns = read_patterns(in_locale)?;
    Ok(format_name(
        &escape_name(&language),
        script.as_deref().map(escape_name).as_deref(),
        region.as_deref().map(escape_name).as_deref(),
        &patterns,
    ))
}

/// `readLocaleNames($displayLocale)`: the names of all locales.
fn read_locale_names(display_locale: &str) -> Result<PhpArray, Error> {
    let mut sources = Vec::new();
    for in_locale in display_locales(display_locale) {
        let languages = read_names_of(&languages::path(), &in_locale)?;
        if languages.is_empty() {
            continue;
        }
        let mut regions = read_names_of(&countries::path(), &in_locale)?;
        let numeric_names = read_entry(
            &countries::path(),
            &[key("NumericNames")],
            Some(&in_locale),
            false,
        );
        if let Some(numeric_names) = found(numeric_names.and_then(array))? {
            for (region, name) in numeric_names.iter() {
                regions.insert(region.clone(), escape_name(&text(name)));
            }
        }
        let scripts = read_names_of(&scripts::path(), &in_locale)?;
        sources.push((languages, scripts, regions, read_patterns(&in_locale)?));
    }
    if sources.is_empty() {
        return Err(Error::missing(format!(
            "The locale \"{display_locale}\" has no locale names."
        )));
    }

    let mut locale_names = PhpArray::new();
    for subtags in subtags()?.iter() {
        for (languages, scripts, regions, patterns) in &sources {
            let Some(language) = languages.get(&key(&subtags.language)) else {
                continue;
            };
            let script = subtags.script.as_ref().map(|s| scripts.get(&key(s)));
            let region = subtags.region.as_ref().map(|r| regions.get(&key(r)));
            if matches!(script, Some(None)) || matches!(region, Some(None)) {
                continue;
            }
            let name = format_name(
                language,
                script.flatten().map(String::as_str),
                region.flatten().map(String::as_str),
                patterns,
            );
            locale_names.insert(key(&subtags.locale), Value::String(name.as_str().into()));
            break;
        }
    }
    Ok(locale_names)
}

/// `getDisplayLocales($displayLocale)`: the display locale, followed by
/// the default locale when the bundle reader falls back to it.
fn display_locales(display_locale: &str) -> Vec<String> {
    let mut locales = vec![display_locale.to_owned()];
    let language = display_locale
        .split_once(['_', '-'])
        .map_or(display_locale, |(language, _)| language);
    if let Some(default_fallback) = Locale::get_default_fallback()
        && Locale::get_fallback(language).as_ref() == Some(&default_fallback)
    {
        locales.push(default_fallback);
    }
    locales
}

/// `readNamesOf($bundle, $displayLocale)`: the names of the bundle at
/// `path`, none for a locale without them.
fn read_names_of(path: &str, display_locale: &str) -> Result<HashMap<Key, String>, Error> {
    let names = found(read_names(path, Some(display_locale), false))?.unwrap_or_default();
    Ok(names
        .iter()
        .map(|(code, name)| (code.clone(), escape_name(&text(name))))
        .collect())
}

/// `readRegionName($region, $displayLocale)`: a country, or an area with
/// a number (such as 419).
fn read_region_name(region: &str, display_locale: &str) -> Result<String, Error> {
    if region.len() == 3 {
        let indices = [key("NumericNames"), key(region)];
        return read_entry(&countries::path(), &indices, Some(display_locale), false)
            .and_then(string);
    }
    read_name(&countries::path(), region, Some(display_locale), false)
}

/// `readPatterns($displayLocale)`.
fn read_patterns(display_locale: &str) -> Result<Patterns, Error> {
    if let Some(patterns) = PATTERNS.with_borrow(|p| p.get(display_locale).cloned()) {
        return Ok(patterns);
    }
    let patterns = Rc::new((
        read_pattern("Pattern", display_locale)?,
        read_pattern("Separator", display_locale)?,
    ));
    PATTERNS.with_borrow_mut(|p| p.insert(display_locale.to_owned(), Rc::clone(&patterns)));
    Ok(patterns)
}

/// `readPattern($name, $displayLocale)`: else the one of `root`.
fn read_pattern(name: &str, display_locale: &str) -> Result<String, Error> {
    let path = languages::path();
    let pattern = read_entry(&path, &[key(name)], Some(display_locale), false);
    found(pattern.and_then(string))?.map_or_else(|| string_entry(&path, &[name], Some("root")), Ok)
}

/// `escapeName($name)`: square brackets for the parentheses, as
/// parentheses enclose the script and the region in locale names.
fn escape_name(name: &str) -> String {
    name.replace('(', "[").replace(')', "]")
}

/// `formatName($language, $script, $region, $patterns)`.
fn format_name(
    language: &str,
    script: Option<&str>,
    region: Option<&str>,
    patterns: &(String, String),
) -> String {
    let extra = match (script, region) {
        (None, None) => return language.to_owned(),
        (Some(script), Some(region)) => replace_pair(&patterns.1, script, region),
        (Some(extra), None) | (None, Some(extra)) => extra.to_owned(),
    };
    replace_pair(&patterns.0, language, &extra)
}

/// `strtr($pattern, ['{0}' => $first, '{1}' => $second])`: a replacement
/// is not searched again.
fn replace_pair(pattern: &str, first: &str, second: &str) -> String {
    pattern
        .split("{0}")
        .map(|part| part.replace("{1}", second))
        .collect::<Vec<_>>()
        .join(first)
}

/// `getSubtags()`: the locales that can have a name.
fn subtags() -> Result<Rc<[Subtags]>, Error> {
    if let Some(subtags) = SUBTAGS.with(|cell| cell.get().cloned()) {
        return Ok(subtags);
    }
    let subtags: Rc<[Subtags]> = Locales::get_locales()?
        .iter()
        .filter_map(|locale| split_locale(locale))
        .collect();
    Ok(SUBTAGS.with(|cell| Rc::clone(cell.get_or_init(|| subtags))))
}

/// `/^([a-z]{2,3})(?:_([A-Z][a-z]{3}))?(?:_([A-Z]{2}|\d{3}))?$/`.
fn split_locale(locale: &str) -> Option<Subtags> {
    let is_script = |part: &str| {
        part.len() == 4
            && part.bytes().enumerate().all(|(i, b)| match i {
                0 => b.is_ascii_uppercase(),
                _ => b.is_ascii_lowercase(),
            })
    };
    let is_region = |part: &str| {
        (part.len() == 2 && part.bytes().all(|b| b.is_ascii_uppercase()))
            || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit()))
    };
    let mut parts = locale.split('_').peekable();
    let language = parts.next()?;
    if !matches!(language.len(), 2 | 3) || !language.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let script = parts.next_if(|part| is_script(part));
    let region = parts.next_if(|part| is_region(part));
    if parts.next().is_some() {
        return None;
    }
    Some(Subtags {
        locale: locale.to_owned(),
        language: language.to_owned(),
        script: script.map(str::to_owned),
        region: region.map(str::to_owned),
    })
}
