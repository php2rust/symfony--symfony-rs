//! Replays tests/data/intl.json, what PHP 8.4.27 with ICU 78.3 answered
//! in the oracle (`scripts/record.sh intl`, oracle/recorders/intl.php):
//! the key order of every `getNames()` for 40 display locales, and 1375
//! calls with their result or the exception thrown (class, message and
//! previous exception).
//!
//! Every answer must be PHP's. The data directory in the messages is the
//! oracle's, `/work/upstream/symfony/intl/Resources/data`.
//!
//! Upstream: none
#![allow(clippy::expect_used)]

use php_date::{DateTimeImmutable, DateTimeZone, date_default_timezone_set};
use php_value::PhpArray;
use serde_json::{Value, json};
use symfony_intl::{
    Countries, Currencies, Error, Intl, Languages, Locale, Locales, Scripts, Timezones, Validity,
};

const ORACLE_DATA: &str = "/work/upstream/symfony/intl/Resources/data";

pub fn data() -> Value {
    let text = include_str!("data/intl.json");
    serde_json::from_str(text).expect("tests/data/intl.json")
}

/// What the recorder set before recording: `\Locale::setDefault('en')`,
/// `Locale::setDefaultFallback('en')` and the UTC time zone.
pub fn setup() {
    php_intl::Locale::set_default("en");
    Locale::set_default_fallback(Some("en"));
    date_default_timezone_set("UTC");
}

fn thrown(e: &Error) -> Value {
    let message = e.message().replace(Intl::get_data_directory(), ORACLE_DATA);
    let mut out = json!({"class": e.class(), "message": message});
    if let Some(previous) = e.previous() {
        out["previous"] = thrown(previous);
    }
    out
}

fn keys(array: &PhpArray) -> Value {
    array
        .keys()
        .map(|k| Value::from(String::from_utf8_lossy(&k.bytes()).into_owned()))
        .collect()
}

fn str_arg(args: &[Value], i: usize) -> &str {
    args[i].as_str().expect("a string argument")
}

fn opt_str(args: &[Value], i: usize) -> Option<&str> {
    args[i].as_str()
}

fn int_arg(args: &[Value], i: usize) -> i64 {
    args[i].as_i64().expect("an int argument")
}

fn day(text: &str) -> DateTimeImmutable {
    let utc = DateTimeZone::new("Etc/UTC").expect("Etc/UTC");
    DateTimeImmutable::new(text, Some(&utc)).expect("a recorded day")
}

/// `[$legalTender, $active, 'Y-m-d', $includeUndated]` from `args[from]`.
fn validity<'a>(args: &[Value], from: usize, date: &'a DateTimeImmutable) -> Validity<'a> {
    Validity {
        legal_tender: args[from].as_bool(),
        active: args[from + 1].as_bool(),
        date: Some(date),
        include_undated: args[from + 3].as_bool().expect("includeUndated"),
    }
}

fn answer<T: Into<Value>>(result: Result<T, Error>) -> Value {
    match result {
        Ok(v) => json!({"result": v.into()}),
        Err(e) => json!({"thrown": thrown(&e)}),
    }
}

fn call(name: &str, a: &[Value]) -> Value {
    match name {
        "Countries::getName" => answer(Countries::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Countries::exists" => answer(Countries::exists(str_arg(a, 0))),
        "Countries::getAlpha3Code" => answer(Countries::get_alpha3_code(str_arg(a, 0))),
        "Countries::getNumericCode" => answer(Countries::get_numeric_code(str_arg(a, 0))),
        "Countries::getAlpha2Code" => answer(Countries::get_alpha2_code(str_arg(a, 0))),
        "Countries::alpha3CodeExists" => answer(Countries::alpha3_code_exists(str_arg(a, 0))),
        "Countries::getAlpha3Name" => {
            answer(Countries::get_alpha3_name(str_arg(a, 0), opt_str(a, 1)))
        }
        "Countries::getAlpha2FromNumeric" => {
            answer(Countries::get_alpha2_from_numeric(str_arg(a, 0)))
        }
        "Countries::numericCodeExists" => answer(Countries::numeric_code_exists(str_arg(a, 0))),
        "Currencies::getName" => answer(Currencies::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Currencies::getSymbol" => answer(Currencies::get_symbol(str_arg(a, 0), opt_str(a, 1))),
        "Currencies::exists" => answer(Currencies::exists(str_arg(a, 0))),
        "Currencies::getFractionDigits" => answer(Currencies::get_fraction_digits(str_arg(a, 0))),
        "Currencies::getRoundingIncrement" => {
            answer(Currencies::get_rounding_increment(str_arg(a, 0)))
        }
        "Currencies::getCashFractionDigits" => {
            answer(Currencies::get_cash_fraction_digits(str_arg(a, 0)))
        }
        "Currencies::getCashRoundingIncrement" => {
            answer(Currencies::get_cash_rounding_increment(str_arg(a, 0)))
        }
        "Currencies::getNumericCode" => answer(Currencies::get_numeric_code(str_arg(a, 0))),
        "Currencies::forNumericCode" => answer(Currencies::for_numeric_code(int_arg(a, 0))),
        "Currencies::forCountry" => {
            let date = day(str_arg(a, 3));
            answer(Currencies::for_country(
                str_arg(a, 0),
                &validity(a, 1, &date),
            ))
        }
        "Currencies::isValidInCountry" => {
            let date = day(str_arg(a, 4));
            answer(Currencies::is_valid_in_country(
                str_arg(a, 0),
                str_arg(a, 1),
                &validity(a, 2, &date),
            ))
        }
        "Currencies::isValidInAnyCountry" => {
            let date = day(str_arg(a, 3));
            answer(Currencies::is_valid_in_any_country(
                str_arg(a, 0),
                &validity(a, 1, &date),
            ))
        }
        "Languages::getName" => answer(Languages::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Languages::exists" => answer(Languages::exists(str_arg(a, 0))),
        "Languages::getAlpha3Code" => answer(Languages::get_alpha3_code(str_arg(a, 0))),
        "Languages::getAlpha2Code" => answer(Languages::get_alpha2_code(str_arg(a, 0))),
        "Languages::alpha3CodeExists" => answer(Languages::alpha3_code_exists(str_arg(a, 0))),
        "Languages::getAlpha3Name" => {
            answer(Languages::get_alpha3_name(str_arg(a, 0), opt_str(a, 1)))
        }
        "Locales::getName" => answer(Locales::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Locales::exists" => answer(Locales::exists(str_arg(a, 0))),
        "Scripts::getName" => answer(Scripts::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Scripts::exists" => answer(Scripts::exists(str_arg(a, 0))),
        "Timezones::getName" => answer(Timezones::get_name(str_arg(a, 0), opt_str(a, 1))),
        "Timezones::exists" => answer(Timezones::exists(str_arg(a, 0))),
        "Timezones::getCountryCode" => answer(Timezones::get_country_code(str_arg(a, 0))),
        "Timezones::getRawOffset" => answer(Timezones::get_raw_offset(
            str_arg(a, 0),
            Some(int_arg(a, 1)),
        )),
        "Timezones::getGmtOffset" => answer(Timezones::get_gmt_offset(
            str_arg(a, 0),
            Some(int_arg(a, 1)),
            opt_str(a, 2),
        )),
        "Timezones::forCountryCode" => answer(Timezones::for_country_code(str_arg(a, 0))),
        "Locale::getFallback" => {
            Locale::set_default_fallback(opt_str(a, 1));
            let fallback = Locale::get_fallback(str_arg(a, 0));
            Locale::set_default_fallback(Some("en"));
            json!({"result": fallback})
        }
        other => panic!("no Rust call for {other}"),
    }
}

#[test]
fn testRecordedCalls() {
    setup();
    let data = data();
    let calls = data["calls"].as_array().expect("calls");
    assert_eq!(1375, calls.len());
    let mut mismatches = Vec::new();
    for c in calls {
        let name = c["call"].as_str().expect("call");
        let args = c["args"].as_array().expect("args");
        let mut expected = c.clone();
        let expected = expected.as_object_mut().expect("a call");
        expected.remove("call");
        expected.remove("args");
        let expected = Value::Object(expected.clone());
        let actual = call(name, args);
        if expected != actual {
            mismatches.push(format!("{name}{args:?}: expected {expected}, got {actual}"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

/// The keys of `names` in runs of equal names, each run sorted: two
/// orders with the same runs differ only in where equal names end.
fn runs(order: &Value, names: &PhpArray) -> Vec<Vec<String>> {
    let mut runs: Vec<(Option<&php_value::Value>, Vec<String>)> = Vec::new();
    for key in order.as_array().into_iter().flatten() {
        let key = key.as_str().expect("a key");
        let name = names.get(&php_value::Key::from(key));
        match runs.last_mut() {
            Some((last, run)) if *last == name => run.push(key.to_owned()),
            _ => runs.push((name, vec![key.to_owned()])),
        }
    }
    runs.into_iter()
        .map(|(_, mut run)| {
            run.sort();
            run
        })
        .collect()
}

/// The key order of every `getNames()`. Names the collator calls equal
/// (`America/Buenos_Aires` and `America/Argentina/Buenos_Aires` are both
/// "Argentina Time (Buenos Aires)") end where PHP's `zend_sort()` leaves
/// them; the php-intl pinned here sorts them in another order, so those
/// lists are counted, and must otherwise be PHP's.
#[test]
fn testRecordedNameOrder() {
    setup();
    let data = data();
    let names = data["names"].as_object().expect("names");
    let mut mismatches = Vec::new();
    let mut ties = 0;
    let mut compared = 0;
    for (method, by_locale) in names {
        for (locale, expected) in by_locale.as_object().expect("locales") {
            let l = Some(locale.as_str());
            let actual = match method.as_str() {
                "Countries::getNames" => Countries::get_names(l),
                "Countries::getAlpha3Names" => Countries::get_alpha3_names(l),
                "Currencies::getNames" => Currencies::get_names(l),
                "Languages::getNames" => Languages::get_names(l),
                "Languages::getAlpha3Names" => Languages::get_alpha3_names(l),
                "Locales::getNames" => Locales::get_names(l),
                "Scripts::getNames" => Scripts::get_names(l),
                "Timezones::getNames" => Timezones::get_names(l),
                other => panic!("no Rust call for {other}"),
            };
            compared += 1;
            let array = match actual {
                Ok(array) => array,
                Err(e) => {
                    mismatches.push(format!("{method}({locale}): threw {}", thrown(&e)));
                    continue;
                }
            };
            let actual = keys(&array);
            if *expected == actual {
                continue;
            }
            if runs(expected, &array) == runs(&actual, &array) {
                ties += 1;
                continue;
            }
            let len = expected.as_array().map_or(0, Vec::len);
            let at = (0..len)
                .find(|&i| expected.get(i) != actual.get(i))
                .unwrap_or(len);
            let around = |v: &Value| {
                (at.saturating_sub(1)..at + 3)
                    .filter_map(|i| v.get(i).cloned())
                    .collect::<Vec<_>>()
            };
            mismatches.push(format!(
                "{method}({locale}) from {at}: expected {:?}, got {:?}",
                around(expected),
                around(&actual)
            ));
        }
    }
    assert_eq!(320, compared);
    assert!(
        mismatches.is_empty(),
        "{} differ:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
    assert_eq!(
        44, ties,
        "lists whose equal names end elsewhere than in PHP"
    );
}
