//! How `Cookie` reads `expires` dates, against the answers PHP gave
//! (`tests/data/cookie_dates.json`, `scripts/record.sh
//! browser-kit-cookie-dates`).
//!
//! Upstream: none

use std::collections::BTreeMap;

use php2rs_rustfony_browser_kit::Cookie;
use php2rs_rustfony_browser_kit::cookie::{DATE_FORMATS, parse_date};
use php2rs_rustfony_browser_kit::cookie_date::{create_from_format, date_create};
use serde_json::Value as Json;

/// Texts `date_create_immutable()` reads in PHP (or rejects) that this
/// port refuses: zone abbreviations with an offset (`CET`, `EST`),
/// identifiers and day-month-year forms php-value's `strtotime()` does not
/// read yet. Each is exactly what the port refuses.
const UNSUPPORTED: &[&str] = &[
    "Fri, 31 Jul 2020 08:49:37 CET",
    "Fri, 31 Jul 2020 08:49:37 EST",
    ", 31 Jul 2020 08:49:37 GMT",
    "Fri, 31 Jul 2020 08:9:37 GMT",
    "Fri, 31 Jul 2020 08:49:7 GMT",
    "Fri, 31 Jul 2020 08:49:37 GMT x",
    "Thu, 01-Jan-020 00:00:00 GMT",
    "Fri, 31-13-2020 08:49:37 GMT",
    "Fri, 31-7-2020 08:49:37 GMT",
    "Fri, 31-07-2020 08:49:37 GMT",
    "Fri, 31-07-20 08:49:37 GMT",
    "Fri, 31-Jux-2020 08:49:37 GMT",
    "Thu, 01 Jan 20000 00:00:00 GMT",
    "Fri Jul 31 08:49:37 2020 GMT",
    "Fri Jul 31 08:49:37 20",
    "Fri, 31 Jul 2020 08:49:37 Europe/Paris",
    "Fri, 31 Jul 2020 08:49:37 XYZ",
    "1596185377",
    "'Fri Jul 31 08:49:37 2020'",
];

fn vectors() -> Vec<Json> {
    let json: Json = serde_json::from_str(include_str!("data/cookie_dates.json")).unwrap();
    json.as_array().unwrap().clone()
}

#[test]
fn create_from_format_matches_php() {
    for vector in vectors() {
        let text = vector["text"].as_str().unwrap();
        for format in DATE_FORMATS {
            let expected = vector["formats"][format].as_str();
            match create_from_format(format, text) {
                Ok(actual) => assert_eq!(actual.as_deref(), expected, "{format} {text:?}"),
                Err(e) => assert!(
                    UNSUPPORTED.contains(&text),
                    "{format} {text:?}: refused ({e:?}), PHP: {expected:?}"
                ),
            }
        }
    }
}

#[test]
fn date_create_matches_php() {
    let mut refused = BTreeMap::new();
    for vector in vectors() {
        let text = vector["text"].as_str().unwrap();
        let expected = vector["date_create"].as_str();
        match date_create(text) {
            Ok(actual) => assert_eq!(actual.as_deref(), expected, "{text:?}"),
            Err(e) => {
                refused.insert(text.to_owned(), e);
            }
        }
    }
    for text in refused.keys() {
        assert!(UNSUPPORTED.contains(&text.as_str()), "{text:?} refused");
    }
}

#[test]
fn parse_date_matches_php() {
    for vector in vectors() {
        let text = vector["text"].as_str().unwrap();
        let expected = vector["expires"].as_str();
        match parse_date(text) {
            Ok(_) => {
                let cookie = Cookie::from_string(&format!("foo=bar; expires={text}"), None);
                let actual = cookie.unwrap().get_expires_time().map(ToOwned::to_owned);
                assert_eq!(actual.as_deref(), expected, "{text:?}");
            }
            Err(e) => assert!(
                UNSUPPORTED.contains(&text),
                "{text:?}: refused ({e:?}), PHP: {expected:?}"
            ),
        }
    }
}
