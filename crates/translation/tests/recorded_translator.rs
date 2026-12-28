//! The translator's cache against PHP 8.4.27 (tests/data/translator.json,
//! `scripts/record.sh translation-translator`): the catalogue files a
//! translator with a cache directory writes, byte for byte, and read back;
//! the cache file names of a few `cache_vary` arrays.
//!
//! Upstream: none

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use php2rs_rustfony_translation::translator::{get_all_messages, read_cached_catalogue};
use php2rs_rustfony_translation::{ArrayLoader, Translator};
use serde_json::Value as Json;

use crate::common::{DefaultLocale, TmpDir};

/// A recorder scenario: locale, fallback locales, and the resources
/// (locale, domain, messages).
type Scenario = (
    &'static str,
    Vec<&'static str>,
    Vec<(&'static str, &'static str, Value)>,
);

fn data() -> Json {
    serde_json::from_str(include_str!("data/translator.json")).expect("translator.json")
}

/// A JSON value as PHP data (objects as arrays, keys as PHP keys).
fn php(json: &Json) -> Value {
    match json {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => n.as_i64().map_or(Value::Null, Value::Int),
        Json::String(s) => Value::from(s.as_str()),
        Json::Array(items) => Value::Array(PhpArray::list(items.iter().map(php))),
        Json::Object(map) => {
            let mut a = PhpArray::new();
            for (k, v) in map {
                a.insert(Key::from(k.as_str()), php(v));
            }
            Value::Array(a)
        }
    }
}

/// The recorder's scenarios: locale, fallbacks, resources.
fn scenario(name: &str) -> Scenario {
    let pairs = |p: &[(&str, &str)]| {
        let mut a = PhpArray::new();
        for (k, v) in p {
            a.insert(Key::from(*k), Value::from(*v));
        }
        a
    };
    match name {
        "fallbacks" => {
            let mut fr = pairs(&[("foo", "foo (fr)")]);
            fr.insert(Key::from("nested"), {
                let mut n = PhpArray::new();
                n.insert(Key::from("a"), Value::from("b"));
                n.insert(Key::from("n"), Value::Null);
                Value::Array(n)
            });
            fr.insert(Key::Int(1), Value::from("one"));
            (
                "fr_FR",
                vec!["fr", "en"],
                vec![
                    (
                        "fr_FR",
                        "messages",
                        Value::Array(pairs(&[
                            ("foo", "foo (fr_FR)"),
                            ("it's", "c'est \\ \0 fin"),
                        ])),
                    ),
                    (
                        "fr_FR",
                        "messages+intl-icu",
                        Value::Array(pairs(&[("bar", "{n} bar")])),
                    ),
                    ("fr", "messages", Value::Array(fr)),
                    (
                        "en",
                        "messages",
                        Value::Array(pairs(&[("foo", "foo (en)"), ("baz", "baz")])),
                    ),
                    (
                        "en",
                        "other",
                        Value::Array(pairs(&[("x", "y"), ("bar", "en bar")])),
                    ),
                    (
                        "en",
                        "other+intl-icu",
                        Value::Array(pairs(&[("bar", "icu bar")])),
                    ),
                ],
            )
        }
        _ => ("de", vec![], vec![]),
    }
}

#[test]
fn the_cache_files_are_php_s() {
    let _l = DefaultLocale::en();
    let data = data();
    for (name, files) in data["caches"].as_object().expect("caches") {
        let dir = TmpDir::new("sf_translator_recorded");
        let (locale, fallbacks, resources) = scenario(name);
        let t = Translator::new(locale, None, Some(&dir.bytes()), false, PhpArray::new())
            .expect("translator");
        t.set_fallback_locales(&fallbacks).expect("fallbacks");
        t.add_loader("array", Arc::new(ArrayLoader));
        for (l, domain, messages) in resources {
            t.add_resource("array", messages, l, Some(domain))
                .expect("resource");
        }
        t.trans_message(Some(b"foo"), &PhpArray::new(), None, None)
            .expect("trans");
        for (file, content) in files.as_object().expect("files") {
            if !std::path::Path::new(file)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("php"))
            {
                continue;
            }
            let written = std::fs::read(dir.0.join(file)).expect(file);
            assert_eq!(
                String::from_utf8_lossy(&written),
                content.as_str().expect("content"),
                "{name}: {file}"
            );
        }
    }
}

#[test]
fn php_s_cache_files_are_read_back() {
    let data = data();
    for (name, files) in data["caches"].as_object().expect("caches") {
        for (file, content) in files.as_object().expect("files") {
            if !std::path::Path::new(file)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("php"))
            {
                continue;
            }
            let content = content.as_str().expect("content");
            let catalogue = read_cached_catalogue(content.as_bytes()).expect(file);
            // the catalogue and its fallbacks hold what the file holds
            let mut chain = Vec::new();
            let mut current = Some(catalogue);
            while let Some(c) = current {
                current = c.get_fallback_catalogue();
                chain.push(c);
            }
            let (locale, fallbacks, _) = scenario(name);
            let mut locales = vec![locale];
            locales.extend(fallbacks);
            let got: Vec<String> = chain
                .iter()
                .map(|c| c.get_locale().to_string_lossy().into_owned())
                .collect();
            assert_eq!(got, locales, "{name}");
            for c in &chain {
                assert!(!get_all_messages(c).is_empty() || name == "empty", "{name}");
            }
        }
    }
}

#[test]
fn the_cache_file_names_vary_as_php_s() {
    let _l = DefaultLocale::en();
    let data = data();
    for row in data["cache_vary"].as_array().expect("cache_vary") {
        let Value::Array(vary) = php(&row["cache_vary"]) else {
            panic!("cache_vary");
        };
        let part = row["part"].as_str().expect("part");
        let dir = TmpDir::new("sf_translator_vary");
        let t = Translator::new("de", None, Some(&dir.bytes()), false, vary).expect("translator");
        t.get_catalogue(None).expect("catalogue");
        let name = format!("catalogue.de.{part}.php");
        assert!(dir.0.join(&name).is_file(), "{name}");
    }
}
