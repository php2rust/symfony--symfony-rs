//! `BundleEntryReader`: reads an entry of a bundle, falling back to the
//! parent locales, and merging multi-valued entries with theirs.
//!
//! Upstream: symfony/intl Data/Bundle/Reader/BundleEntryReader.php Data/Bundle/Reader/BundleEntryReaderInterface.php

use std::collections::HashMap;
use std::fmt::Write;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use super::BundleReader;
use crate::data::util::recursive_array_access;
use crate::{Error, Locale};

/// `BundleEntryReader`.
#[derive(Debug, Clone)]
pub struct BundleEntryReader<R> {
    reader: R,
    locale_aliases: PhpArray,
    locale_parents: PhpArray,
    /// `$fallbackLocales`: by locale with a subtag, its fallback.
    fallback_locales: HashMap<String, Option<String>>,
}

impl<R: BundleReader> BundleEntryReader<R> {
    /// `new BundleEntryReader($reader)`.
    pub fn new(reader: R) -> Self {
        Self {
            reader,
            locale_aliases: PhpArray::new(),
            locale_parents: PhpArray::new(),
            fallback_locales: HashMap::new(),
        }
    }

    /// `setLocaleAliases($localeAliases)`.
    pub fn set_locale_aliases(&mut self, locale_aliases: PhpArray) {
        self.locale_aliases = locale_aliases;
    }

    /// `setLocaleParents($localeParents)`: without the `root` parents.
    pub fn set_locale_parents(&mut self, locale_parents: &PhpArray) {
        let mut parents = PhpArray::new();
        for (locale, parent) in locale_parents.iter() {
            if !matches!(parent, Value::String(s) if s.as_bytes() == b"root") {
                parents.insert(locale.clone(), parent.clone());
            }
        }
        self.locale_parents = parents;
    }

    /// `read($path, $locale)`.
    ///
    /// # Errors
    ///
    /// What the reader throws.
    pub fn read(&mut self, path: &str, locale: &str) -> Result<Value, Error> {
        self.reader.read(path, locale)
    }

    /// `readEntry($path, $locale, $indices, $fallback, $defaultFallback)`:
    /// without `default_fallback` it does not fall back to the default
    /// locale (such as `en` for `fr`) after the parents of the locale.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` when no locale has the entry, with the
    /// last read error as its previous exception; what the reader throws
    /// besides a missing bundle.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "the parameters of `readEntry()`"
    )]
    pub fn read_entry(
        &mut self,
        path: &str,
        locale: &str,
        indices: &[Key],
        fallback: bool,
        default_fallback: bool,
    ) -> Result<Value, Error> {
        let mut entry = Value::Null;
        let mut is_multi_valued = false;
        let mut read_succeeded = false;
        let mut exception = None;
        let mut current_locale = Some(locale.to_owned());
        let mut tested_locales = Vec::new();

        while let Some(mut current) = current_locale.take() {
            // Resolve any aliases to their target locales
            if let Some(alias) = string_at(&self.locale_aliases, &current) {
                current = alias;
            }
            let read = self
                .reader
                .read(path, &current)
                .and_then(|data| recursive_array_access::get(&data, indices));
            match read {
                Ok(mut current_entry) => {
                    read_succeeded = true;
                    let is_current_multi_valued = matches!(current_entry, Value::Array(_));
                    // Return immediately if fallback is disabled or we are
                    // dealing with a scalar non-null entry
                    if !fallback || (!is_current_multi_valued && current_entry != Value::Null) {
                        return Ok(current_entry);
                    }
                    // If previously read entry was multi-valued too, merge them
                    if is_current_multi_valued
                        && is_multi_valued
                        && let (Value::Array(current_array), Value::Array(previous)) =
                            (&current_entry, &entry)
                    {
                        current_entry = Value::Array(array_replace(current_array, previous));
                    }
                    // Keep the previous entry if the current entry is NULL
                    if current_entry != Value::Null {
                        entry = current_entry;
                    }
                    is_multi_valued = is_multi_valued || is_current_multi_valued;
                }
                Err(e @ (Error::ResourceBundleNotFound(_) | Error::OutOfBounds(_))) => {
                    exception = Some(e);
                }
                Err(e) => return Err(e),
            }
            tested_locales.push(current.clone());
            if !fallback {
                break;
            }
            // Then determine fallback locale
            current_locale = if let Some(parent) = string_at(&self.locale_parents, &current) {
                Some(parent)
            } else if current.contains(['_', '-']) {
                self.fallback_locales
                    .entry(current)
                    .or_insert_with_key(|locale| Locale::get_fallback(locale))
                    .clone()
            } else if default_fallback {
                Locale::get_fallback(&current)
            } else {
                None
            };
        }

        if is_multi_valued || read_succeeded {
            return Ok(entry);
        }

        let indices: Vec<String> = indices
            .iter()
            .map(|k| String::from_utf8_lossy(&k.bytes()).into_owned())
            .collect();
        let mut message = format!(
            "Couldn't read the indices [{}] for the locale \"{locale}\" in \"{path}\".",
            indices.join("][")
        );
        if tested_locales.len() > 1 {
            let _ = write!(
                message,
                " The indices also couldn't be found for the fallback locale(s) \"{}\".",
                tested_locales[1..].join("\", \"")
            );
        }
        Err(Error::MissingResource {
            message,
            previous: exception.map(Box::new),
        })
    }
}

/// `$array[$key]` when it is a string.
fn string_at(array: &PhpArray, key: &str) -> Option<String> {
    match array.get(&Key::from_bytes(key.as_bytes())) {
        Some(Value::String(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

/// `array_replace($a, $b)`: the values of `$b` at their keys in `$a`.
fn array_replace(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut replaced = a.clone();
    for (key, value) in b.iter() {
        replaced.insert(key.clone(), value.clone());
    }
    replaced
}

/// `array_merge($a, $b)`: integer keys renumbered, string keys of `$b`
/// overwriting `$a`'s.
pub(crate) fn array_merge(a: &PhpArray, b: &PhpArray) -> PhpArray {
    let mut merged = PhpArray::new();
    for (key, value) in a.iter().chain(b.iter()) {
        match key {
            Key::Int(_) => {
                // A fresh array's next index is always free.
                let _ = merged.push(value.clone());
            }
            Key::Str(_) => merged.insert(key.clone(), value.clone()),
        }
    }
    merged
}
