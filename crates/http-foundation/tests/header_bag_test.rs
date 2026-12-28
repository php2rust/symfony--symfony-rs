//! HeaderBagTest.php at symfony/http-foundation
//! 30fa3efe6e736b0d06f5331cc6abe813582c0a26. Names and assertions are
//! PHPUnit's. `addCacheControlDirective('max-age', 10)` passes the int as
//! PHP's `bool|string` parameter receives it, `"10"`.
//!
//! Upstream: symfony/http-foundation Tests/HeaderBagTest.php
#![allow(
    clippy::unnecessary_wraps,
    reason = "test code ports PHPUnit tests and helpers as they are"
)]

use php2rs_compatibility_tools::value::clock::time;
use php2rs_compatibility_tools::value::datetime::gmdate;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use php2rs_rustfony_http_foundation::header_bag::{HeaderBag, HeaderValues, Values};
use rstest::rstest;

use crate::common;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn s(text: &str) -> Option<PhpString> {
    Some(PhpString::from(text))
}

fn list(values: &[&str]) -> Values {
    values.iter().map(|v| s(v)).collect()
}

/// `$bag->all()` as `[name => values]` pairs.
fn all(bag: &HeaderBag) -> Vec<(Key, Values)> {
    bag.all()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

fn entry(name: &str, values: &[&str]) -> (Key, Values) {
    (Key::from_bytes(name.as_bytes()), list(values))
}

#[test]
fn testConstructor() {
    let bag = HeaderBag::new([("foo", "bar")]);
    assert!(bag.has("foo"));
}

#[test]
fn testToStringNull() {
    let bag = HeaderBag::new::<&str, &str>([]);
    assert_eq!("", bag.to_string());
}

#[test]
fn testToStringNotNull() {
    let bag = HeaderBag::new([("foo", "bar")]);
    assert_eq!("Foo: bar\r\n", bag.to_string());
}

#[test]
fn testKeys() {
    let bag = HeaderBag::new([("foo", "bar")]);
    let keys = bag.keys();
    assert_eq!(PhpString::from("foo"), keys[0]);
}

#[test]
fn testGetDate() -> TestResult {
    let bag = HeaderBag::new([("foo", "Tue, 4 Sep 2012 20:00:00 +0200")]);
    let header_date = bag.get_date("foo", None)?;
    assert!(header_date.is_some());
    Ok(())
}

#[test]
fn testGetDateNull() -> TestResult {
    let bag = HeaderBag::new([("foo", None::<&str>)]);
    let header_date = bag.get_date("foo", None)?;
    assert!(header_date.is_none());
    Ok(())
}

#[test]
fn testGetDateException() {
    let bag = HeaderBag::new([("foo", "Tue")]);
    let e = bag.get_date("foo", None).unwrap_err();
    assert!(e.is_a("RuntimeException"));
}

/// `provideHttpDates()`.
#[rstest]
#[case::imf_fixdate("Sun, 06 Nov 1994 08:49:37 GMT")]
#[case::rfc_850("Sunday, 06-Nov-94 08:49:37 GMT")]
#[case::asctime("Sun Nov  6 08:49:37 1994")]
#[case::lowercase("sunday, 06-nov-94 08:49:37 gmt")]
#[case::utc("Sun, 06 Nov 1994 08:49:37 UTC")]
#[case::numeric_offset("Sun, 06 Nov 1994 10:49:37 +0200")]
#[case::one_digit_day_and_hour("Sun, 6 Nov 1994 8:49:37 GMT")]
#[case::zone_abbreviation("Sun, 06 Nov 1994 09:49:37 CET")]
fn testGetDateParsesHttpDates(#[case] value: &str) -> TestResult {
    let _timezone = common::DefaultTimezone::set("Europe/Paris");

    let date = HeaderBag::new([("foo", value)]).get_date("foo", None)?;
    assert_eq!(Some(784_111_777), date.map(|date| date.timestamp()));
    Ok(())
}

#[test]
fn testGetDateReadsTwoDigitYearsMoreThan50YearsAheadInThePastCentury() -> TestResult {
    let year: i64 = gmdate("Y", time()).parse()?;
    for year in [year + 50, year + 51 - 100] {
        let first_day = php2rs_compatibility_tools::date::DateTimeImmutable::new(
            &format!("{year}-01-01 00:00:00 UTC"),
            None,
        )?
        .get_timestamp();
        let value = gmdate("l, d-M-y H:i:s \\G\\M\\T", first_day);

        let date = HeaderBag::new([("foo", value.as_str())])
            .get_date("foo", None)?
            .ok_or("no date")?;

        assert_eq!(
            format!("{year}-01-01 00:00:00"),
            date.format("Y-m-d H:i:s"),
            "{value}"
        );
    }
    Ok(())
}

/// `provideHttpDatesAfter2038()`.
#[rstest]
#[case::imf_fixdate("Thu, 31 Dec 2099 23:59:59 GMT", "2099-12-31 23:59:59")]
#[case::rfc_850("Saturday, 01-Jan-50 00:00:00 GMT", "2050-01-01 00:00:00")]
#[case::asctime("Thu Dec 31 23:59:59 2099", "2099-12-31 23:59:59")]
fn testGetDateParsesDatesAfter2038(#[case] value: &str, #[case] expected: &str) -> TestResult {
    let date = HeaderBag::new([("foo", value)])
        .get_date("foo", None)?
        .ok_or("no date")?;
    assert_eq!(expected, date.format("Y-m-d H:i:s"));
    Ok(())
}

/// `provideInvalidHttpDates()`.
#[rstest]
#[case::mismatching_weekday("Mon, 06 Nov 1994 08:49:37 GMT")]
#[case::mismatching_weekday_in_rfc_850("Monday, 06-Nov-94 08:49:37 GMT")]
#[case::mismatching_weekday_in_asctime("Mon Nov  6 08:49:37 1994")]
#[case::out_of_range_day("Thu, 31 Nov 1994 08:49:37 GMT")]
#[case::out_of_range_hour("Sun, 06 Nov 1994 24:49:37 GMT")]
#[case::two_digit_year("Sun, 06 Nov 94 08:49:37 GMT")]
#[case::timestamp("784111777")]
#[case::negative_number("-1")]
fn testGetDateRejectsInvalidDates(#[case] value: &str) {
    let error = HeaderBag::new([("foo", value)])
        .get_date("foo", None)
        .unwrap_err();
    assert!(error.is_a("RuntimeException"));
}

#[test]
fn testReplaceClearsCacheControlDirectives() -> TestResult {
    let mut bag = HeaderBag::new([("Cache-Control", "public, max-age=600")]);

    bag.replace([("X-Test", "value")])?;

    assert!(!bag.has("Cache-Control"));
    assert!(!bag.has_cache_control_directive("public"));
    assert_eq!(Value::Null, bag.get_cache_control_directive("max-age"));

    bag.add_cache_control_directive("no-cache", true)?;

    assert_eq!(s("no-cache"), bag.get("Cache-Control", None));

    bag.replace([("Cache-Control", "private, max-age=30")])?;

    assert_eq!(
        Value::from("30"),
        bag.get_cache_control_directive("max-age")
    );
    assert!(bag.has_cache_control_directive("private"));
    assert!(!bag.has_cache_control_directive("no-cache"));
    Ok(())
}

#[test]
fn testGetCacheControlHeader() -> TestResult {
    let mut bag = HeaderBag::new::<&str, &str>([]);
    bag.add_cache_control_directive("public", "#a")?;
    assert!(bag.has_cache_control_directive("public"));
    assert_eq!(Value::from("#a"), bag.get_cache_control_directive("public"));
    Ok(())
}

#[test]
fn testAll() {
    let bag = HeaderBag::new([("foo", "bar")]);
    assert_eq!(
        vec![entry("foo", &["bar"])],
        all(&bag),
        "->all() gets all the input"
    );

    let bag = HeaderBag::new([("FOO", "BAR")]);
    assert_eq!(
        vec![entry("foo", &["BAR"])],
        all(&bag),
        "->all() gets all the input key are lower case"
    );
}

#[test]
fn testReplace() -> TestResult {
    let mut bag = HeaderBag::new([("foo", "bar")]);

    bag.replace([("NOPE", "BAR")])?;
    assert_eq!(
        vec![entry("nope", &["BAR"])],
        all(&bag),
        "->replace() replaces the input with the argument"
    );
    assert!(
        !bag.has("foo"),
        "->replace() overrides previously set the input"
    );
    Ok(())
}

#[test]
fn testGet() -> TestResult {
    let mut bag = HeaderBag::new([("foo", "bar"), ("fuzz", "bizz")]);
    assert_eq!(s("bar"), bag.get("foo", None), "->get return current value");
    assert_eq!(
        s("bar"),
        bag.get("FoO", None),
        "->get key in case-insensitive"
    );
    assert_eq!(
        list(&["bar"]),
        bag.all_of("foo"),
        "->get return the value as array"
    );

    // defaults
    assert_eq!(
        None,
        bag.get("none", None),
        "->get unknown values returns null"
    );
    assert_eq!(
        s("default"),
        bag.get("none", Some("default")),
        "->get unknown values returns default"
    );
    assert_eq!(
        Values::new(),
        bag.all_of("none"),
        "->get unknown values returns an empty array"
    );

    bag.set(b"foo", "bor", false)?;
    assert_eq!(s("bar"), bag.get("foo", None), "->get return first value");
    assert_eq!(
        list(&["bar", "bor"]),
        bag.all_of("foo"),
        "->get return all values as array"
    );

    bag.set(b"baz", HeaderValues::One(None), true)?;
    assert_eq!(
        None,
        bag.get("baz", Some("nope")),
        "->get return null although different default value is given"
    );
    Ok(())
}

#[test]
fn testSetAssociativeArray() -> TestResult {
    let mut bag = HeaderBag::new::<&str, &str>([]);
    // ['bad-assoc-index' => 'value']: the keys are ignored
    bag.set(b"foo", vec!["value"], true)?;
    assert_eq!(s("value"), bag.get("foo", None));
    assert_eq!(
        list(&["value"]),
        bag.all_of("foo"),
        "assoc indices of multi-valued headers are ignored"
    );
    Ok(())
}

#[test]
fn testContains() -> TestResult {
    let mut bag = HeaderBag::new([("foo", "bar"), ("fuzz", "bizz")]);
    assert!(bag.contains("foo", "bar"), "->contains first value");
    assert!(bag.contains("fuzz", "bizz"), "->contains second value");
    assert!(!bag.contains("nope", "nope"), "->contains unknown value");
    assert!(!bag.contains("foo", "nope"), "->contains unknown value");

    // Multiple values
    bag.set(b"foo", "bor", false)?;
    assert!(bag.contains("foo", "bar"), "->contains first value");
    assert!(bag.contains("foo", "bor"), "->contains second value");
    assert!(!bag.contains("foo", "nope"), "->contains unknown value");
    Ok(())
}

#[test]
fn testCacheControlDirectiveAccessors() -> TestResult {
    let mut bag = HeaderBag::new::<&str, &str>([]);
    bag.add_cache_control_directive("public", true)?;

    assert!(bag.has_cache_control_directive("public"));
    assert_eq!(Value::Bool(true), bag.get_cache_control_directive("public"));
    assert_eq!(s("public"), bag.get("cache-control", None));

    bag.add_cache_control_directive("max-age", "10")?;
    assert!(bag.has_cache_control_directive("max-age"));
    assert_eq!(
        Value::from("10"),
        bag.get_cache_control_directive("max-age")
    );
    assert_eq!(s("max-age=10, public"), bag.get("cache-control", None));

    bag.remove_cache_control_directive("max-age")?;
    assert!(!bag.has_cache_control_directive("max-age"));
    Ok(())
}

#[test]
fn testCacheControlDirectiveParsing() -> TestResult {
    let mut bag = HeaderBag::new([("cache-control", "public, max-age=10")]);
    assert!(bag.has_cache_control_directive("public"));
    assert_eq!(Value::Bool(true), bag.get_cache_control_directive("public"));

    assert!(bag.has_cache_control_directive("max-age"));
    assert_eq!(
        Value::from("10"),
        bag.get_cache_control_directive("max-age")
    );

    bag.add_cache_control_directive("s-maxage", "100")?;
    assert_eq!(
        s("max-age=10, public, s-maxage=100"),
        bag.get("cache-control", None)
    );
    Ok(())
}

#[test]
fn testCacheControlDirectiveParsingQuotedZero() {
    let bag = HeaderBag::new([("cache-control", "max-age=\"0\"")]);
    assert!(bag.has_cache_control_directive("max-age"));
    assert_eq!(Value::from("0"), bag.get_cache_control_directive("max-age"));
}

/// `[$directive => $value]`; `None` is `true`.
fn directives(pairs: &[(&str, Option<&str>)]) -> PhpArray {
    let mut array = PhpArray::new();
    for (name, value) in pairs {
        array.insert(
            Key::from_bytes(name.as_bytes()),
            value.map_or(Value::Bool(true), Value::from),
        );
    }
    array
}

/// `provideCacheControlHeaders()`.
#[rstest]
#[case("", &[])]
#[case("no-cache, private", &[("no-cache", None), ("private", None)])]
#[case("Public, MAX-AGE=Ten", &[("public", None), ("max-age", Some("Ten"))])]
#[case("max-age=10,public,s-maxage=20", &[("max-age", Some("10")), ("public", None), ("s-maxage", Some("20"))])]
#[case("  public ,, , max-age = 10 ,  ", &[("public", None), ("max-age", Some("10"))])]
#[case("no cache,  max age  =  1 0", &[("no cache", None), ("max age", Some("1 0"))])]
#[case("max-age=10, max-age=20, public", &[("max-age", Some("20")), ("public", None)])]
#[case("123, 0=1", &[("123", None), ("0", Some("1"))])]
#[case("max-age= , public", &[("max-age", Some("")), ("public", None)])]
#[case("=10, =", &[("", Some(""))])]
#[case("foo=a=b, bar", &[("foo", Some("a=b")), ("bar", None)])]
#[case("foo=a= , bar", &[("foo", Some("a= ")), ("bar", None)])]
#[case(r#"private="set-cookie, vary", max-age="10""#, &[("private", Some("set-cookie, vary")), ("max-age", Some("10"))])]
#[case(r#"foo="a\"b", bar=c\d"#, &[("foo", Some("a\"b")), ("bar", Some("cd"))])]
#[case("public,\tmax-age=10", &[("public", None), ("max-age", Some("10"))])]
#[case("max-age=10\x0c, public", &[("max-age", Some("10")), ("public", None)])]
#[case("no\tcache", &[("no\tcache", None)])]
fn testCacheControlHeaderParsing(#[case] header: &str, #[case] expected: &[(&str, Option<&str>)]) {
    let bag = HeaderBag::new([("Cache-Control", header)]);

    assert_eq!(&directives(expected), bag.own_cache_control_directives());
}

#[test]
fn testCacheControlDirectiveOverrideWithReplace() -> TestResult {
    let mut bag = HeaderBag::new([("cache-control", "private, max-age=100")]);
    bag.replace([("cache-control", "public, max-age=10")])?;
    assert!(bag.has_cache_control_directive("public"));
    assert_eq!(Value::Bool(true), bag.get_cache_control_directive("public"));

    assert!(bag.has_cache_control_directive("max-age"));
    assert_eq!(
        Value::from("10"),
        bag.get_cache_control_directive("max-age")
    );
    Ok(())
}

#[test]
fn testCacheControlClone() {
    let headers = [("foo", "bar")];
    let bag1 = HeaderBag::new(headers);
    let bag2 = HeaderBag::new(bag1.all().iter().map(|(k, v)| {
        (
            k.to_value()
                .to_php_string()
                .unwrap_or_default()
                .as_bytes()
                .to_vec(),
            HeaderValues::Many(v.clone()),
        )
    }));

    assert_eq!(all(&bag1), all(&bag2));
}

#[test]
fn testGetIterator() {
    let headers = [("foo", "bar"), ("hello", "world"), ("third", "charm")];
    let header_bag = HeaderBag::new(headers);

    let mut i = 0;
    for (key, val) in header_bag.iter() {
        i += 1;
        let expected = headers
            .iter()
            .find(|(name, _)| name.as_bytes() == key.as_bytes())
            .map(|(_, value)| list(&[value]));
        assert_eq!(expected.as_ref(), Some(val));
    }

    assert_eq!(headers.len(), i);
}

#[test]
fn testCount() {
    let headers = [("foo", "bar"), ("HELLO", "WORLD")];
    let header_bag = HeaderBag::new(headers);

    assert_eq!(headers.len(), header_bag.count());
}

#[test]
fn testNumericKeysAreExposedAsStrings() {
    let bag = HeaderBag::new([("123", "foo"), ("bar", "baz")]);
    let expected = [PhpString::from("123"), PhpString::from("bar")];

    assert_eq!(expected.as_slice(), bag.keys());
    let keys: Vec<PhpString> = bag.iter().map(|(key, _)| key).collect();
    assert_eq!(expected.as_slice(), keys);
}
