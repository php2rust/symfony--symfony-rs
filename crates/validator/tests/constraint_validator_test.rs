//! Port of ConstraintValidatorTest.php: `formatValue()` through a
//! validator subclass's proxy, here the public `format_value()`.
//!
//! Upstream: symfony/validator Tests/ConstraintValidatorTest.php

use std::path::Path;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::object::{EnumCase, StringableObject};
use php2rs_compatibility_tools::value::{PhpString, Value, path, stream};
use php2rs_rustfony_validator::constraint_validator::{Format, format_value};
use symfony_http_foundation::uploaded_file::UploadedFile;

use crate::common::TestResult;

/// `new \DateTimeImmutable($text)`, in `$zone` when the text names none
/// (the provider sets the default zone to Europe/Moscow).
fn date(text: &str) -> Result<DateTimeImmutable, Box<dyn std::error::Error>> {
    let moscow = DateTimeZone::new("Europe/Moscow").map_err(|e| format!("{e:?}"))?;
    DateTimeImmutable::new(text, Some(&moscow)).map_err(|e| format!("{e:?}").into())
}

#[test]
fn testFormatValue() -> TestResult {
    php2rs_compatibility_tools::intl::Locale::set_default("en");

    let resource = stream::fopen(b"php://memory", b"r")
        .map_err(|e| format!("{e:?}"))?
        .ok_or("php://memory")?;
    let to_string = Value::new_object(StringableObject::new(
        "Symfony\\Component\\Validator\\Tests\\TestToStringObject",
        "ccc",
    ));
    let uploaded_file = Value::new_object(
        UploadedFile::new(
            path::from_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")),
            PhpString::from("originalName.txt"),
            None,
            None,
            true,
        )
        .map_err(|e| format!("{e:?}"))?,
    );
    let date_time = date("1971-02-02T08:00:00UTC")?;
    let new_york = DateTimeZone::new("America/New_York").map_err(|e| format!("{e:?}"))?;
    let none = Format::default();

    let cases: Vec<(&str, Value, Format)> = vec![
        ("true", Value::Bool(true), none),
        ("false", Value::Bool(false), none),
        ("null", Value::Null, none),
        ("resource", Value::Resource(resource), none),
        ("\"foo\"", Value::from("foo"), none),
        (
            "array",
            Value::Array(php2rs_compatibility_tools::value::PhpArray::new()),
            none,
        ),
        ("object", to_string.clone(), none),
        ("ccc", to_string, Format::OBJECT_TO_STRING),
        ("object", uploaded_file.clone(), none),
        ("originalName.txt", uploaded_file, Format::OBJECT_TO_STRING),
        ("object", Value::new_object(date_time.clone()), none),
        (
            "Oct 4, 2019, 11:02\u{202F}AM",
            Value::new_object(date("2019-10-04T11:02:03+09:00")?),
            Format::PRETTY_DATE,
        ),
        (
            "Feb 2, 1971, 8:00\u{202F}AM",
            Value::new_object(date_time),
            Format::PRETTY_DATE,
        ),
        (
            "Jan 1, 1970, 6:00\u{202F}AM",
            Value::new_object(date("1970-01-01T06:00:00Z")?),
            Format::PRETTY_DATE,
        ),
        (
            "Jan 1, 1970, 3:00\u{202F}PM",
            Value::new_object(date("1970-01-01T23:00:00")?.set_timezone(&new_york)),
            Format::PRETTY_DATE,
        ),
        (
            "FirstCase",
            Value::new_object(EnumCase::new(
                "Symfony\\Component\\Validator\\Tests\\Fixtures\\TestEnum",
                "FirstCase",
                None,
            )),
            none,
        ),
    ];

    for (expected, value, format) in cases {
        assert_eq!(
            format_value(&value, format).to_string_lossy(),
            expected,
            "{value:?}"
        );
    }
    Ok(())
}

/// The default locale is the thread's: no test sees the change.
#[test]
fn testPrettyDateFollowsTheDefaultLocale() -> TestResult {
    let date = Value::new_object(date("2020-03-15T10:30:00Z")?);
    let default_locale = php2rs_compatibility_tools::intl::Locale::get_default();

    php2rs_compatibility_tools::intl::Locale::set_default("fr");
    let french = format_value(&date, Format::PRETTY_DATE);
    php2rs_compatibility_tools::intl::Locale::set_default("en");
    let english = format_value(&date, Format::PRETTY_DATE);
    php2rs_compatibility_tools::intl::Locale::set_default(&default_locale);

    assert!(french.starts_with(b"15 mars 2020"), "{french}");
    assert!(english.starts_with(b"Mar 15, 2020"), "{english}");
    Ok(())
}
