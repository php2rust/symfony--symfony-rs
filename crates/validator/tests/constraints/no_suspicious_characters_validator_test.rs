//! Port of NoSuspiciousCharactersValidatorTest.php.
//!
//! Upstream: symfony/validator Tests/Constraints/NoSuspiciousCharactersValidatorTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use php2rs_rustfony_validator::constraints::no_suspicious_characters::{
    NoSuspiciousCharacters as Nsc, NoSuspiciousCharactersOptions, NoSuspiciousCharactersValidator,
};
use php2rs_rustfony_validator::exception::Error;
use php2rs_rustfony_validator::php::spoofchecker;
use php2rs_rustfony_validator::test::{ConstraintValidatorTestCase, ConstraintViolationAssertion};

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
        // Zero-width non-joiner in a Persian word
        ("می\u{200C}خواهم", NoSuspiciousCharactersOptions::default()),
        // Zero-width joiner in a Sinhala word
        ("ශ්\u{200D}රී", NoSuspiciousCharactersOptions::default()),
        // Emoji with joiners, variation selectors and the tags of a flag
        (
            "\u{1F469}\u{200D}\u{1F4BB} \u{2764}\u{FE0F} \u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}",
            NoSuspiciousCharactersOptions::default(),
        ),
        // Hangul choseong and jungseong fillers in incomplete syllables
        (
            "\u{1100}\u{1160} \u{115F}\u{119E} \u{115F}\u{1160}\u{11AB}",
            NoSuspiciousCharactersOptions::default(),
        ),
        // Arabic letter mark in an Arabic date
        (
            "\u{0661}\u{0662}\u{061C}/\u{0660}\u{0663}",
            NoSuspiciousCharactersOptions::default(),
        ),
        // Mongolian free variation selector and vowel separator
        (
            "\u{182D}\u{180B}\u{1820} \u{182C}\u{1820}\u{1837}\u{180E}\u{1820}",
            NoSuspiciousCharactersOptions::default(),
        ),
        // Invisible characters are allowed when CHECK_INVISIBLE is disabled
        (
            "ad\u{200B}min",
            NoSuspiciousCharactersOptions {
                checks: Some(Nsc::CHECK_MIXED_NUMBERS | Nsc::CHECK_HIDDEN_OVERLAY),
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

/// The strings of `provideSuspiciousStrings()` that only have an invisible
/// character, but for the one that is not UTF-8.
const INVISIBLE_STRINGS: [&str; 14] = [
    // zero-width space
    "ad\u{200B}min",
    // zero-width no-break space
    "admin\u{FEFF}",
    // word joiner
    "ad\u{2060}min",
    // right-to-left override
    "\u{202E}nimda",
    // right-to-left isolate
    "\u{2067}nimda\u{2069}",
    // tag character
    "admin\u{E0072}",
    // tag characters after a black flag
    "\u{1F3F4}\u{E0061}\u{E0064}\u{E006D}\u{E0069}\u{E006E}\u{E007F}",
    // Hangul filler
    "admin\u{3164}",
    // halfwidth Hangul filler
    "admin\u{FFA0}",
    // Hangul choseong filler
    "admin\u{115F}",
    // Hangul jungseong filler
    "admin\u{1160}",
    // Hangul choseong and jungseong fillers without a final consonant
    "admin\u{115F}\u{1160}",
    // Khmer inherent vowel aq
    "admin\u{17B4}",
    // Khmer inherent vowel aa
    "\u{1780}\u{17B5}",
];

const INVISIBLE_MESSAGE: &str = "Using invisible characters is not allowed.";

/// The row "zero-width space next to invalid UTF-8".
#[test]
fn invisible_character_next_to_invalid_utf8() -> Result<(), Error> {
    let bytes = |text: &[u8]| Value::String(PhpString::from(text.to_vec()));
    let mut test = test_case();
    test.validate(
        &bytes(b"ad\xE2\x80\x8Bmin\xFF"),
        &Nsc::new(NoSuspiciousCharactersOptions::default()),
    )?;
    test.build_violation(INVISIBLE_MESSAGE)
        .set_code(Nsc::INVISIBLE_ERROR)
        .set_parameter("{{ value }}", bytes(b"\"ad\xE2\x80\x8Bmin\xFF\""))
        .assert_raised();
    Ok(())
}

/// `provideSuspiciousStrings()`.
#[expect(clippy::too_many_lines, reason = "one data provider, as upstream's")]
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
    let invisible = (Nsc::INVISIBLE_ERROR, INVISIBLE_MESSAGE);
    let level_error = vec![(Nsc::RESTRICTION_LEVEL_ERROR, RESTRICTION_LEVEL_MESSAGE)];
    let mut rows = vec![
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
        // Fails INVISIBLE check whatever the restriction level
        (
            "ad\u{200B}min",
            restriction(Nsc::RESTRICTION_LEVEL_NONE, None),
            vec![invisible],
        ),
        // Fails both RESTRICTION_LEVEL and INVISIBLE checks
        (
            "ad\u{200B}min",
            restriction(Nsc::RESTRICTION_LEVEL_ASCII, None),
            vec![
                (Nsc::RESTRICTION_LEVEL_ERROR, RESTRICTION_LEVEL_MESSAGE),
                invisible,
            ],
        ),
    ];
    rows.extend(INVISIBLE_STRINGS.map(|string| {
        (
            string,
            NoSuspiciousCharactersOptions::default(),
            vec![invisible],
        )
    }));
    rows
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
