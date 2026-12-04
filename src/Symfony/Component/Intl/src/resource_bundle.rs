//! `ResourceBundle`: how the classes read their bundles, and sort names.
//!
//! Upstream: symfony/intl ResourceBundle.php

use std::cell::RefCell;

use php_intl::{Collator, CollatorError};
use php_value::{Key, PhpArray, Value};

use crate::Error;
use crate::data::bundle::reader::{BufferedBundleReader, BundleEntryReader, PhpBundleReader};
use crate::intl::Intl;

type EntryReader = BundleEntryReader<BufferedBundleReader<PhpBundleReader>>;

thread_local! {
    /// `self::$entryReader` (per thread, as `Locale::setDefault()` is).
    static ENTRY_READER: RefCell<Option<EntryReader>> = const { RefCell::new(None) };
}

/// An index of `readEntry()`'s path: a name or a number.
pub(crate) fn key(index: &str) -> Key {
    Key::from_bytes(index.as_bytes())
}

/// `readEntry($indices, $locale, $fallback)` in the bundles of `path`:
/// `null` as the locale is `Locale::getDefault()`.
pub(crate) fn read_entry(
    path: &str,
    indices: &[Key],
    locale: Option<&str>,
    fallback: bool,
) -> Result<Value, Error> {
    ENTRY_READER.with_borrow_mut(|reader| {
        if reader.is_none() {
            let mut entry_reader = BundleEntryReader::new(BufferedBundleReader::new(
                PhpBundleReader,
                Intl::BUFFER_SIZE,
            ));
            let meta = entry_reader.read(
                &format!("{}/{}", Intl::get_data_directory(), Intl::LOCALE_DIR),
                "meta",
            )?;
            entry_reader.set_locale_aliases(array_at(&meta, "Aliases"));
            entry_reader.set_locale_parents(&array_at(&meta, "Parents"));
            *reader = Some(entry_reader);
        }
        let Some(reader) = reader.as_mut() else {
            return Err(Error::Runtime("no entry reader".to_owned()));
        };
        let locale = locale.map_or_else(php_intl::Locale::get_default, str::to_owned);
        reader.read_entry(path, &locale, indices, fallback)
    })
}

fn array_at(value: &Value, index: &str) -> PhpArray {
    match value {
        Value::Array(a) => match a.get(&key(index)) {
            Some(Value::Array(a)) => a.clone(),
            _ => PhpArray::new(),
        },
        _ => PhpArray::new(),
    }
}

/// `asort($list, $locale)`: the values in the order of the locale's
/// collation (`null`: `Locale::getDefault()`), each key with its value.
pub(crate) fn asort(list: &PhpArray, locale: Option<&str>) -> Result<PhpArray, Error> {
    let collator = Collator::new(locale.unwrap_or("")).map_err(|e| match e {
        CollatorError::ConstructorFailed => Error::Intl(e.message().to_owned()),
        CollatorError::PosixUnsupported => Error::Unsupported(e.message().to_owned()),
    })?;
    let mut entries: Vec<(Key, String)> = list.iter().map(|(k, v)| (k.clone(), text(v))).collect();
    collator
        .asort(&mut entries)
        .map_err(|e| Error::Unsupported(e.to_string()))?;
    let mut sorted = PhpArray::new();
    for (k, _) in entries {
        if let Some(value) = list.get(&k) {
            sorted.insert(k, value.clone());
        }
    }
    Ok(sorted)
}

/// A value as a string (the names are strings).
pub(crate) fn text(value: &Value) -> String {
    match value {
        Value::String(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
        Value::Int(i) => i.to_string(),
        _ => String::new(),
    }
}

/// `readEntry()` with the indices as PHP strings (`"1"` is the integer
/// key 1, as in PHP).
pub(crate) fn entry(path: &str, indices: &[&str], locale: Option<&str>) -> Result<Value, Error> {
    let indices: Vec<Key> = indices.iter().map(|i| key(i)).collect();
    read_entry(path, &indices, locale, true)
}

/// An entry that is a string (`: string` methods).
pub(crate) fn string_entry(
    path: &str,
    indices: &[&str],
    locale: Option<&str>,
) -> Result<String, Error> {
    entry(path, indices, locale).and_then(|v| match v {
        Value::String(s) => Ok(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        other => Err(type_error("string", &other)),
    })
}

/// An entry that is an array (`: array` methods).
pub(crate) fn array_entry(
    path: &str,
    indices: &[&str],
    locale: Option<&str>,
) -> Result<PhpArray, Error> {
    entry(path, indices, locale).and_then(|v| match v {
        Value::Array(a) => Ok(a),
        other => Err(type_error("array", &other)),
    })
}

/// An entry that is an integer (`: int` methods).
pub(crate) fn int_entry(path: &str, indices: &[&str], locale: Option<&str>) -> Result<i64, Error> {
    entry(path, indices, locale).and_then(|v| match v {
        Value::Int(i) => Ok(i),
        other => Err(type_error("int", &other)),
    })
}

/// The values of a list entry, as strings.
pub(crate) fn strings(list: &PhpArray) -> Vec<String> {
    list.values().map(text).collect()
}

/// A return type PHP would refuse: the data does not have such entries.
fn type_error(ty: &str, value: &Value) -> Error {
    Error::Runtime(format!(
        "Return value must be of type {ty}, {} returned",
        value.debug_type()
    ))
}
