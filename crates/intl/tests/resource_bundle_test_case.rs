//! `ResourceBundleTestCase`: the locales and locale aliases the data
//! providers iterate, and `setUp()`. The test classes' long constant lists
//! are read from tests/data/intl.json, where the oracle recorded them
//! (`constants`), instead of being copied here.
//!
//! Upstream: symfony/intl Tests/ResourceBundleTestCase.php
#![allow(clippy::expect_used)]

use std::collections::BTreeMap;
use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_intl::{Countries, Error, Locale};
use serde_json::Value as Json;

/// The recorded constants of the upstream test classes.
fn constants() -> &'static Json {
    static CONSTANTS: OnceLock<Json> = OnceLock::new();
    CONSTANTS.get_or_init(|| {
        let mut data = crate::recorded::data();
        data["constants"].take()
    })
}

/// `$test::$name`, as recorded.
pub fn constant(test: &str, name: &str) -> &'static Json {
    let value = &constants()[test][name];
    assert!(!value.is_null(), "no recorded constant {test}::{name}");
    value
}

/// A recorded list of strings.
pub fn list(test: &str, name: &str) -> Vec<String> {
    constant(test, name)
        .as_array()
        .expect("a list")
        .iter()
        .map(|v| v.as_str().expect("a string").to_owned())
        .collect()
}

/// A recorded map of strings to strings or ints, in its order.
pub fn map(test: &str, name: &str) -> Vec<(String, Json)> {
    constant(test, name)
        .as_object()
        .expect("a map")
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// `setUp()`: `Locale::setDefault('en')`, `Locale::setDefaultFallback('en')`.
/// The user-assigned countries are off unless a test class turns them on.
pub fn set_up() {
    php2rs_compatibility_tools::intl::Locale::set_default("en");
    Locale::set_default_fallback(Some("en"));
    Countries::with_user_assigned(Some(false));
}

/// `provideLocales()`.
pub fn locales() -> Vec<String> {
    list("ResourceBundleTestCase", "LOCALES")
}

/// `provideLocaleAliases()`: `[$alias, $ofLocale]`.
pub fn locale_aliases() -> Vec<(String, String)> {
    map("ResourceBundleTestCase", "LOCALE_ALIASES")
        .into_iter()
        .map(|(alias, of)| (alias, of.as_str().expect("a locale").to_owned()))
        .collect()
}

fn text(value: &Value) -> Json {
    match value {
        Value::String(s) => Json::from(s.to_string_lossy().into_owned()),
        Value::Int(i) => Json::from(*i),
        Value::Array(a) => json(a),
        other => panic!("unexpected value {other:?}"),
    }
}

fn key(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// A PHP array as JSON: a list as an array, else an object in its order.
pub fn json(array: &PhpArray) -> Json {
    if array.is_list() {
        return array.values().map(text).collect();
    }
    Json::Object(array.iter().map(|(k, v)| (key(k), text(v))).collect())
}

/// `array_keys($array)`.
pub fn keys(array: &PhpArray) -> Vec<String> {
    array.keys().map(key).collect()
}

/// `array_values($array)` of strings.
pub fn values(array: &PhpArray) -> Vec<String> {
    array
        .values()
        .map(|v| text(v).as_str().expect("a string").to_owned())
        .collect()
}

/// The entries of a string array, for `assertEquals()`, which ignores
/// the order of keys.
pub fn entries(array: &PhpArray) -> BTreeMap<String, String> {
    keys(array).into_iter().zip(values(array)).collect()
}

/// `expectException(MissingResourceException::class)`.
#[track_caller]
pub fn assert_missing<T: std::fmt::Debug>(result: Result<T, Error>) {
    match result {
        Err(e) if e.is_missing_resource() => {}
        other => panic!("expected a MissingResourceException, got {other:?}"),
    }
}

/// `sort($list)` of strings: byte order, as PHP compares non-numeric
/// strings.
pub fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}

/// `array_diff($a, $b)`.
pub fn diff(a: &[String], b: &[String]) -> Vec<String> {
    a.iter().filter(|x| !b.contains(x)).cloned().collect()
}

/// The locales of `provideLocales()` whose collation php-intl's `Collator`
/// refuses, so whose `getNames()` this port refuses.
pub const REFUSED_COLLATIONS: [&str; 1] = ["en_US_POSIX"];

/// Runs a test for every locale of `provideLocales()`. A locale of
/// [`REFUSED_COLLATIONS`] must be refused; any other error fails.
#[track_caller]
pub fn for_each_locale(mut test: impl FnMut(&str) -> Result<(), Error>) {
    let mut refused = Vec::new();
    for locale in locales() {
        match test(&locale) {
            Ok(()) => {}
            Err(Error::Unsupported(_)) => refused.push(locale),
            Err(e) => panic!("{locale}: {e:?}"),
        }
    }
    assert_eq!(REFUSED_COLLATIONS.as_slice(), refused);
}
