//! Port of Symfony\Component\Validator\Constraints\NoSuspiciousCharacters.php
//! and NoSuspiciousCharactersValidator.php: a string that passes the
//! checks of `\Spoofchecker` ([`crate::php::spoofchecker`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/validator Constraints/NoSuspiciousCharacters.php Constraints/NoSuspiciousCharactersValidator.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::constraint::{Constraint, ConstraintBase};
use crate::constraint_validator::{ConstraintValidatorInterface, Format, format_value};
use crate::constraints::{ClassName, Common, expect_constraint};
use crate::context::execution_context::ExecutionContext;
use crate::exception::Error;
use crate::php::spoofchecker::{self, Spoofchecker};

/// The named arguments of `new NoSuspiciousCharacters(...)`.
#[derive(Debug, Clone, Default)]
pub struct NoSuspiciousCharactersOptions {
    pub restriction_level_message: Option<String>,
    pub invisible_message: Option<String>,
    pub mixed_numbers_message: Option<String>,
    pub hidden_overlay_message: Option<String>,
    pub checks: Option<i64>,
    pub restriction_level: Option<i64>,
    /// `?array $locales`.
    pub locales: Option<PhpArray>,
    pub common: Common,
}

/// `NoSuspiciousCharacters`.
#[derive(Debug, Clone, PartialEq)]
pub struct NoSuspiciousCharacters {
    pub base: ConstraintBase,
    pub restriction_level_message: String,
    pub invisible_message: String,
    pub mixed_numbers_message: String,
    pub hidden_overlay_message: String,
    pub checks: i64,
    pub restriction_level: Option<i64>,
    pub locales: Option<PhpArray>,
}

impl NoSuspiciousCharacters {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Validator\\Constraints\\NoSuspiciousCharacters";

    pub const RESTRICTION_LEVEL_ERROR: &'static str = "1ece07dc-dca2-45f1-ba47-8d7dc3a12774";
    pub const INVISIBLE_ERROR: &'static str = "6ed60e6c-179b-4e93-8a6c-667d85c6de5e";
    pub const MIXED_NUMBERS_ERROR: &'static str = "9f01fc26-3bc4-44b1-a6b1-c08e2412053a";
    pub const HIDDEN_OVERLAY_ERROR: &'static str = "56380dc5-0476-4f04-bbaa-b68cd1c2d974";
    const ERROR_NAMES: &'static [(&'static str, &'static str)] = &[
        (Self::RESTRICTION_LEVEL_ERROR, "RESTRICTION_LEVEL_ERROR"),
        (Self::INVISIBLE_ERROR, "INVISIBLE_ERROR"),
        (Self::MIXED_NUMBERS_ERROR, "MIXED_NUMBERS_ERROR"),
        (Self::HIDDEN_OVERLAY_ERROR, "HIDDEN_OVERLAY_ERROR"),
    ];

    /// Invisible characters, or the same nonspacing mark twice in a row.
    pub const CHECK_INVISIBLE: i64 = 32;
    /// Numbers from different numbering systems.
    pub const CHECK_MIXED_NUMBERS: i64 = 128;
    /// A combining dot above hidden in the character before it.
    pub const CHECK_HIDDEN_OVERLAY: i64 = 256;

    pub const RESTRICTION_LEVEL_ASCII: i64 = 268_435_456;
    pub const RESTRICTION_LEVEL_SINGLE_SCRIPT: i64 = 536_870_912;
    pub const RESTRICTION_LEVEL_HIGH: i64 = 805_306_368;
    pub const RESTRICTION_LEVEL_MODERATE: i64 = 1_073_741_824;
    pub const RESTRICTION_LEVEL_MINIMAL: i64 = 1_342_177_280;
    pub const RESTRICTION_LEVEL_NONE: i64 = 1_610_612_736;

    /// `new NoSuspiciousCharacters(...)` (its `$options` array is refused
    /// by the factory).
    #[must_use]
    pub fn new(options: NoSuspiciousCharactersOptions) -> Self {
        Self {
            base: ConstraintBase::new(options.common.groups, options.common.payload),
            restriction_level_message: options.restriction_level_message.unwrap_or_else(|| {
                "This value contains characters that are not allowed by the current restriction-level.".to_owned()
            }),
            invisible_message: options
                .invisible_message
                .unwrap_or_else(|| "Using invisible characters is not allowed.".to_owned()),
            mixed_numbers_message: options.mixed_numbers_message.unwrap_or_else(|| {
                "Mixing numbers from different scripts is not allowed.".to_owned()
            }),
            hidden_overlay_message: options
                .hidden_overlay_message
                .unwrap_or_else(|| "Using hidden overlay characters is not allowed.".to_owned()),
            checks: options.checks.unwrap_or(
                Self::CHECK_INVISIBLE | Self::CHECK_MIXED_NUMBERS | Self::CHECK_HIDDEN_OVERLAY,
            ),
            restriction_level: options.restriction_level,
            locales: options.locales,
        }
    }

    /// `(array) $constraint`.
    pub fn php_properties(&self) -> PhpArray {
        let mut properties = PhpArray::new();
        self.base.properties(&mut properties);
        properties.insert(
            "restrictionLevelMessage",
            Value::from(self.restriction_level_message.as_str()),
        );
        properties.insert(
            "invisibleMessage",
            Value::from(self.invisible_message.as_str()),
        );
        properties.insert(
            "mixedNumbersMessage",
            Value::from(self.mixed_numbers_message.as_str()),
        );
        properties.insert(
            "hiddenOverlayMessage",
            Value::from(self.hidden_overlay_message.as_str()),
        );
        properties.insert("checks", Value::Int(self.checks));
        properties.insert(
            "restrictionLevel",
            self.restriction_level.map_or(Value::Null, Value::Int),
        );
        properties.insert(
            "locales",
            self.locales.clone().map_or(Value::Null, Value::Array),
        );
        properties
    }
}

impl ClassName for NoSuspiciousCharacters {
    const NAME: &'static str = Self::CLASS;
}

crate::constraint!(NoSuspiciousCharacters {
    fn error_names(&self) -> &'static [(&'static str, &'static str)] {
        Self::ERROR_NAMES
    }
});

/// The flags of England, Scotland and Wales: a black flag with tag
/// characters.
const TAG_FLAGS: [&[char]; 3] = [
    &[
        '\u{1F3F4}',
        '\u{E0067}',
        '\u{E0062}',
        '\u{E0065}',
        '\u{E006E}',
        '\u{E0067}',
        '\u{E007F}',
    ],
    &[
        '\u{1F3F4}',
        '\u{E0067}',
        '\u{E0062}',
        '\u{E0073}',
        '\u{E0063}',
        '\u{E0074}',
        '\u{E007F}',
    ],
    &[
        '\u{1F3F4}',
        '\u{E0067}',
        '\u{E0062}',
        '\u{E0077}',
        '\u{E006C}',
        '\u{E0073}',
        '\u{E007F}',
    ],
];

/// `INVISIBLE_CHARACTERS`: the default ignorable code points that
/// restriction levels let through as part of the Common script (zero-width
/// spaces, word joiner, invisible operators, bidirectional embeddings,
/// overrides and isolates, deprecated, shorthand and musical format
/// characters, tag characters, and the code points reserved for such
/// characters), the Hangul fillers and the deprecated Khmer inherent vowels,
/// which restriction levels allow next to Latin letters.
///
/// Tag characters are skipped in the flags of England, Scotland and Wales,
/// Hangul choseong and jungseong fillers when they are part of a syllable.
/// Soft hyphens, direction marks, joiners, variation selectors and the
/// Mongolian vowel separator are not matched: some scripts and emoji need
/// them.
fn has_invisible_characters(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while let Some(&char) = chars.get(at) {
        if let Some(flag) = TAG_FLAGS.iter().find(|flag| chars[at..].starts_with(flag)) {
            at += flag.len();
            continue;
        }
        let invisible = match char {
            '\u{17B4}'
            | '\u{17B5}'
            | '\u{200B}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E00FF}'
            | '\u{E01F0}'..='\u{E0FFF}' => true,
            // A choseong filler before a jungseong, or before a jungseong
            // filler and a jongseong, is part of a syllable.
            '\u{115F}' => !matches!(
                chars[at + 1..],
                ['\u{1161}'..='\u{11A7}' | '\u{D7B0}'..='\u{D7C6}', ..]
                    | [
                        '\u{1160}',
                        '\u{11A8}'..='\u{11FF}' | '\u{D7CB}'..='\u{D7FB}',
                        ..
                    ]
            ),
            '\u{1160}' => !matches!(
                chars[..at],
                [.., '\u{1100}'..='\u{115F}' | '\u{A960}'..='\u{A97C}']
            ),
            _ => false,
        };
        if invisible {
            return true;
        }
        at += 1;
    }
    false
}

/// The checks the validator reports, in its order: the bit, the code and
/// the message.
fn check_errors(constraint: &NoSuspiciousCharacters) -> [(i64, &'static str, &str); 5] {
    [
        (
            spoofchecker::SINGLE_SCRIPT,
            NoSuspiciousCharacters::RESTRICTION_LEVEL_ERROR,
            &constraint.restriction_level_message,
        ),
        (
            NoSuspiciousCharacters::CHECK_INVISIBLE,
            NoSuspiciousCharacters::INVISIBLE_ERROR,
            &constraint.invisible_message,
        ),
        (
            spoofchecker::CHAR_LIMIT,
            NoSuspiciousCharacters::RESTRICTION_LEVEL_ERROR,
            &constraint.restriction_level_message,
        ),
        (
            NoSuspiciousCharacters::CHECK_MIXED_NUMBERS,
            NoSuspiciousCharacters::MIXED_NUMBERS_ERROR,
            &constraint.mixed_numbers_message,
        ),
        (
            NoSuspiciousCharacters::CHECK_HIDDEN_OVERLAY,
            NoSuspiciousCharacters::HIDDEN_OVERLAY_ERROR,
            &constraint.hidden_overlay_message,
        ),
    ]
}

/// `implode(',', $locales)`.
fn implode<'a>(locales: impl IntoIterator<Item = &'a Value>) -> String {
    locales
        .into_iter()
        .map(|locale| {
            locale
                .to_php_string()
                .map_or_default(|string| String::from_utf8_lossy(string.as_bytes()).into_owned())
        })
        .collect::<Vec<_>>()
        .join(",")
}

/// `NoSuspiciousCharactersValidator`.
#[derive(Debug, Clone, Default)]
pub struct NoSuspiciousCharactersValidator {
    default_locales: Vec<Value>,
}

impl NoSuspiciousCharactersValidator {
    /// `new NoSuspiciousCharactersValidator($defaultLocales)`: the empty
    /// ones are left out (`array_filter()`).
    #[must_use]
    pub fn new(default_locales: impl IntoIterator<Item = Value>) -> Self {
        Self {
            default_locales: default_locales
                .into_iter()
                .filter(Value::is_truthy)
                .collect(),
        }
    }
}

impl ConstraintValidatorInterface for NoSuspiciousCharactersValidator {
    fn validate(
        &self,
        value: &Value,
        constraint: &dyn Constraint,
        context: &mut ExecutionContext,
    ) -> Result<(), Error> {
        let constraint = expect_constraint::<NoSuspiciousCharacters>(constraint)?;

        if value.is_null() || matches!(value, Value::String(s) if s.is_empty()) {
            return Ok(());
        }

        if !value.is_scalar_or_stringable() {
            return Err(Error::unexpected_value(value, "string"));
        }

        let string = value
            .to_php_string_or_stringable()
            .unwrap_or_else(|| PhpString::from(""));
        if string.is_empty() {
            return Ok(());
        }

        let mut checker = Spoofchecker::new();
        checker.set_restriction_level(
            constraint
                .restriction_level
                .unwrap_or(NoSuspiciousCharacters::RESTRICTION_LEVEL_MODERATE),
        )?;
        let locales = match &constraint.locales {
            Some(locales) => implode(locales.values()),
            None => implode(&self.default_locales),
        };
        checker.set_allowed_locales(&locales);
        // PHP warns and keeps the checks for bits it does not know
        checker.set_checks(constraint.checks | spoofchecker::SINGLE_SCRIPT);

        let (suspicious, error_code) = checker.is_suspicious(string.as_bytes());
        // ICU only looks for repeated non-spacing marks
        let has_invisible_characters = constraint.checks & NoSuspiciousCharacters::CHECK_INVISIBLE
            != 0
            && has_invisible_characters(&string.to_string_lossy());

        if !suspicious && !has_invisible_characters {
            return Ok(());
        }

        for (check, code, message) in check_errors(constraint) {
            if error_code & check == 0
                && !(check == NoSuspiciousCharacters::CHECK_INVISIBLE && has_invisible_characters)
            {
                continue;
            }
            context
                .build_violation(message)?
                .set_parameter(
                    "{{ value }}",
                    Value::String(format_value(&Value::String(string.clone()), Format::NONE)),
                )
                .set_code(code)
                .add_violation()?;
        }
        Ok(())
    }
}
