//! Port of NoSuspiciousCharactersValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NoSuspiciousCharactersValidatorTest.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_validator::constraints::no_suspicious_characters::{
    NoSuspiciousCharacters as Nsc, NoSuspiciousCharactersOptions, NoSuspiciousCharactersValidator,
};
use symfony_validator::exception::Error;
use symfony_validator::php::spoofchecker;
use symfony_validator::test::{ConstraintValidatorTestCase, ConstraintViolationAssertion};

fn test_case() -> ConstraintValidatorTestCase {
    ConstraintValidatorTestCase::new(|| Arc::new(NoSuspiciousCharactersValidator::default()))
}

fn locales(locales: &[&str]) -> PhpArray {
    PhpArray::list(locales.iter().map(|&locale| Value::from(locale)))
}

const RESTRICTION_LEVEL_MESSAGE: &str =
    "This value contains characters that are not allowed by the current restriction-level.";

/// `provideNonSuspiciousStrings()`.
fn provide_non_suspicious_strings() -> Vec<(&'static str, NoSuspiciousCharactersOptions)> {
    vec![
        // Characters from Common script can only fail RESTRICTION_LEVEL_ASCII
        (
            "I ❤️ Unicode",
            NoSuspiciousCharactersOptions {
                restriction_level: Some(Nsc::RESTRICTION_LEVEL_SINGLE_SCRIPT),
                ..Default::default()
            },
        ),
        // RESTRICTION_LEVEL_MINIMAL cannot fail without configured locales
        (
            "àㄚԱπ৪",
            NoSuspiciousCharactersOptions {
                restriction_level: Some(Nsc::RESTRICTION_LEVEL_MINIMAL),
                locales: Some(locales(&[])),
                ..Default::default()
            },
        ),
    ]
}

/// A suspicious string, the constraint's options and the expected codes
/// and messages.
type Suspicious = (
    &'static str,
    NoSuspiciousCharactersOptions,
    Vec<(&'static str, &'static str)>,
);

/// `provideSuspiciousStrings()`.
fn provide_suspicious_strings() -> Vec<Suspicious> {
    let restriction = |level: i64, list: Option<PhpArray>| NoSuspiciousCharactersOptions {
        restriction_level: Some(level),
        locales: list,
        ..Default::default()
    };
    let checks = |checks: i64| NoSuspiciousCharactersOptions {
        checks: Some(checks),
        ..Default::default()
    };
    let level_error = vec![(Nsc::RESTRICTION_LEVEL_ERROR, RESTRICTION_LEVEL_MESSAGE)];
    vec![
        // Fails RESTRICTION_LEVEL check because of character outside ASCII
        // range
        (
            "à",
            restriction(Nsc::RESTRICTION_LEVEL_ASCII, None),
            level_error.clone(),
        ),
        // Fails RESTRICTION_LEVEL check because of mixed-script string
        (
            "àㄚ",
            restriction(
                Nsc::RESTRICTION_LEVEL_SINGLE_SCRIPT,
                Some(locales(&["en", "zh_Hant_TW"])),
            ),
            level_error.clone(),
        ),
        // Fails RESTRICTION_LEVEL check because RESTRICTION_LEVEL_HIGH
        // disallows Armenian script
        (
            "àԱ",
            restriction(Nsc::RESTRICTION_LEVEL_HIGH, Some(locales(&["en", "hy_AM"]))),
            level_error.clone(),
        ),
        // Fails RESTRICTION_LEVEL check because RESTRICTION_LEVEL_MODERATE
        // disallows Greek script
        (
            "àπ",
            restriction(
                Nsc::RESTRICTION_LEVEL_MODERATE,
                Some(locales(&["en", "el_GR"])),
            ),
            level_error.clone(),
        ),
        // Fails RESTRICTION_LEVEL check because of characters missing from
        // the configured locales’ scripts
        (
            "àπ",
            restriction(Nsc::RESTRICTION_LEVEL_MINIMAL, Some(locales(&["en"]))),
            level_error,
        ),
        // Fails INVISIBLE check because of duplicated non-spacing mark
        (
            "à̀",
            checks(Nsc::CHECK_INVISIBLE),
            vec![(
                Nsc::INVISIBLE_ERROR,
                "Using invisible characters is not allowed.",
            )],
        ),
        // Fails MIXED_NUMBERS check because of different numbering systems
        (
            "8৪",
            checks(Nsc::CHECK_MIXED_NUMBERS),
            vec![(
                Nsc::MIXED_NUMBERS_ERROR,
                "Mixing numbers from different scripts is not allowed.",
            )],
        ),
        // Fails HIDDEN_OVERLAY check because of hidden combining character
        (
            "i̇",
            checks(Nsc::CHECK_HIDDEN_OVERLAY),
            vec![(
                Nsc::HIDDEN_OVERLAY_ERROR,
                "Using hidden overlay characters is not allowed.",
            )],
        ),
        // Fails both HIDDEN_OVERLAY and RESTRICTION_LEVEL checks
        (
            "i̇",
            NoSuspiciousCharactersOptions {
                checks: Some(Nsc::CHECK_HIDDEN_OVERLAY),
                restriction_level: Some(Nsc::RESTRICTION_LEVEL_ASCII),
                ..Default::default()
            },
            vec![
                (Nsc::RESTRICTION_LEVEL_ERROR, RESTRICTION_LEVEL_MESSAGE),
                (
                    Nsc::HIDDEN_OVERLAY_ERROR,
                    "Using hidden overlay characters is not allowed.",
                ),
            ],
        ),
    ]
}

#[test]
fn testNonSuspiciousStrings() -> Result<(), Error> {
    for (string, options) in provide_non_suspicious_strings() {
        let mut test = test_case();
        test.validate(&Value::from(string), &Nsc::new(options))?;

        test.assert_no_violation();
    }
    Ok(())
}

#[test]
fn testSuspiciousStrings() -> Result<(), Error> {
    for (string, options, errors) in provide_suspicious_strings() {
        let mut test = test_case();
        test.validate(&Value::from(string), &Nsc::new(options))?;

        let mut violations: Option<ConstraintViolationAssertion<'_>> = None;
        for (code, message) in errors {
            let builder = match violations.take() {
                None => test.build_violation(message),
                Some(builder) => builder.build_next_violation(message),
            };
            violations = Some(
                builder
                    .set_code(code)
                    .set_parameter("{{ value }}", format!("\"{string}\"")),
            );
        }
        if let Some(violations) = violations {
            violations.assert_raised();
        }
    }
    Ok(())
}

#[test]
fn testConstants() {
    assert_eq!(spoofchecker::INVISIBLE, Nsc::CHECK_INVISIBLE);
    assert_eq!(spoofchecker::ASCII, Nsc::RESTRICTION_LEVEL_ASCII);
    assert_eq!(
        spoofchecker::SINGLE_SCRIPT_RESTRICTIVE,
        Nsc::RESTRICTION_LEVEL_SINGLE_SCRIPT
    );
    assert_eq!(
        spoofchecker::HIGHLY_RESTRICTIVE,
        Nsc::RESTRICTION_LEVEL_HIGH
    );
    assert_eq!(
        spoofchecker::MODERATELY_RESTRICTIVE,
        Nsc::RESTRICTION_LEVEL_MODERATE
    );
    assert_eq!(
        spoofchecker::MINIMALLY_RESTRICTIVE,
        Nsc::RESTRICTION_LEVEL_MINIMAL
    );
    assert_eq!(spoofchecker::UNRESTRICTIVE, Nsc::RESTRICTION_LEVEL_NONE);
}

#[test]
fn testValidatorFiltersEmptyDefaultLocales() -> Result<(), Error> {
    let mut test = ConstraintValidatorTestCase::new(|| {
        Arc::new(NoSuspiciousCharactersValidator::new([
            Value::from("en"),
            Value::from(""),
            Value::from("fr"),
            Value::Null,
            Value::from("de"),
        ]))
    });

    test.validate(
        &Value::from("abc"),
        &Nsc::new(NoSuspiciousCharactersOptions::default()),
    )?;

    test.assert_no_violation();
    Ok(())
}
