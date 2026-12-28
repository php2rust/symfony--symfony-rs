//! Port of Symfony\Contracts\Translation\TranslatorTrait.php: parameter
//! replacement and the choice of a plural form (`{0} none|{1} one|]1,Inf]
//! many`, or one form per plural rule of the locale).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//! The plural rules are derived from code of the Zend Framework
//! (2010-09-25), copyright (c) 2005-2010 Zend Technologies USA Inc., under
//! the new BSD license (as upstream says).
//!
//! Upstream: symfony/translation-contracts TranslatorTrait.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::compare::loose_equals;
use php2rs_compatibility_tools::value::numeric::{
    float_cast, float_to_int, is_numeric, string_to_float,
};
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, ops};

use crate::{LocaleAwareInterface, TranslatorInterface};

/// The class of the exception for a message without a matching plural form:
/// symfony/translation's, as in an application that installs it.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException";

/// A translator that uses `TranslatorTrait` (the anonymous class of
/// upstream's tests and of the validator's default translator).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TranslatorTrait {
    locale: Option<String>,
}

impl TranslatorTrait {
    pub const fn new() -> Self {
        Self { locale: None }
    }

    /// `getPluralizationRule()`: the plural position for `number` in
    /// `locale`.
    #[expect(clippy::float_cmp, reason = "PHP compares the float with `==`")]
    #[expect(
        clippy::too_many_lines,
        reason = "one rule per language group, as upstream's one match"
    )]
    pub fn get_pluralization_rule(number: f64, locale: &str) -> usize {
        let number = number.abs();
        let language = if locale != "pt_BR" && locale != "en_US_POSIX" && locale.len() > 3 {
            // substr($locale, 0, strrpos($locale, '_')): no '_' gives ''.
            locale.rfind('_').map_or("", |at| &locale[..at])
        } else {
            locale
        };
        // `$number % 10` converts the float to an integer first.
        let int = float_to_int(number);
        let n10 = int % 10;
        let n100 = int % 100;
        let is = |n: f64| number == n;
        match language {
            "af" | "bn" | "bg" | "ca" | "da" | "de" | "el" | "en" | "en_US_POSIX" | "eo" | "es"
            | "et" | "eu" | "fa" | "fi" | "fo" | "fur" | "fy" | "gl" | "gu" | "ha" | "he"
            | "hu" | "is" | "it" | "ku" | "lb" | "ml" | "mn" | "mr" | "nah" | "nb" | "ne"
            | "nl" | "nn" | "no" | "oc" | "om" | "or" | "pa" | "pap" | "ps" | "pt" | "so"
            | "sq" | "sv" | "sw" | "ta" | "te" | "tk" | "ur" | "zu" => usize::from(!is(1.0)),
            "am" | "bh" | "fil" | "fr" | "gun" | "hi" | "hy" | "ln" | "mg" | "nso" | "pt_BR"
            | "ti" | "wa" => usize::from(number >= 2.0),
            "be" | "bs" | "hr" | "ru" | "sh" | "sr" | "uk" => {
                if n10 == 1 && n100 != 11 {
                    0
                } else if (2..=4).contains(&n10) && !(10..20).contains(&n100) {
                    1
                } else {
                    2
                }
            }
            "cs" | "sk" => {
                if is(1.0) {
                    0
                } else if (2.0..=4.0).contains(&number) {
                    1
                } else {
                    2
                }
            }
            "ga" => {
                if is(1.0) {
                    0
                } else if is(2.0) {
                    1
                } else {
                    2
                }
            }
            "lt" => {
                if n10 == 1 && n100 != 11 {
                    0
                } else if n10 >= 2 && !(10..20).contains(&n100) {
                    1
                } else {
                    2
                }
            }
            "sl" => match n100 {
                1 => 0,
                2 => 1,
                3 | 4 => 2,
                _ => 3,
            },
            "mk" => usize::from(n10 != 1),
            "mt" => {
                if is(1.0) {
                    0
                } else if is(0.0) || (n100 > 1 && n100 < 11) {
                    1
                } else if n100 > 10 && n100 < 20 {
                    2
                } else {
                    3
                }
            }
            "lv" => {
                if is(0.0) {
                    0
                } else if n10 == 1 && n100 != 11 {
                    1
                } else {
                    2
                }
            }
            "pl" => {
                if is(1.0) {
                    0
                } else if (2..=4).contains(&n10) && !(12..=14).contains(&n100) {
                    1
                } else {
                    2
                }
            }
            "cy" => {
                if is(1.0) {
                    0
                } else if is(2.0) {
                    1
                } else if is(8.0) || is(11.0) {
                    2
                } else {
                    3
                }
            }
            "ro" => {
                if is(1.0) {
                    0
                } else if is(0.0) || (n100 > 0 && n100 < 20) {
                    1
                } else {
                    2
                }
            }
            "ar" => {
                if is(0.0) {
                    0
                } else if is(1.0) {
                    1
                } else if is(2.0) {
                    2
                } else if (3..=10).contains(&n100) {
                    3
                } else if (11..=99).contains(&n100) {
                    4
                } else {
                    5
                }
            }
            _ => 0,
        }
    }
}

impl LocaleAwareInterface for TranslatorTrait {
    fn set_locale(&mut self, locale: &str) {
        self.locale = Some(locale.to_owned());
    }

    fn get_locale(&self) -> String {
        match &self.locale {
            Some(locale) if !locale.is_empty() => locale.clone(),
            _ => php2rs_compatibility_tools::intl::Locale::get_default(),
        }
    }
}

impl TranslatorInterface for TranslatorTrait {
    #[expect(
        clippy::too_many_lines,
        reason = "upstream's trans() in one piece, so that it reads side by side"
    )]
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&str>,
        locale: Option<&str>,
    ) -> Result<PhpString, Thrown> {
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Ok(PhpString::from(""));
        };
        let count = parameters
            .get(&Key::from("%count%"))
            .filter(|count| match count {
                Value::Int(_) | Value::Float(_) => true,
                Value::String(s) => is_numeric(s.as_bytes()),
                _ => false,
            });
        let Some(count) = count else {
            return strtr(id, parameters);
        };
        let number = float_cast(count);
        let locale = match locale {
            Some(locale) if !locale.is_empty() => locale.to_owned(),
            _ => LocaleAwareInterface::get_locale(self),
        };

        let parts: Vec<Vec<u8>> = if pcre(&ONLY_PIPES).is_match(id).map_err(match_error)? {
            id.split(|b| *b == b'|').map(<[u8]>::to_vec).collect()
        } else {
            match_all(pcre(&PART), id)?
        };

        let interval = pcre(&INTERVAL);
        let names = interval.group_names();
        let group = |name: &[u8]| names.iter().position(|n| *n == Some(name));
        let (Some(message_at), Some(left_delimiter_at), Some(left_at), Some(right_at)) = (
            group(b"message"),
            group(b"left_delimiter"),
            group(b"left"),
            group(b"right"),
        ) else {
            return Err(match_error(php2rs_compatibility_tools::regex::MatchError(
                "interval groups".into(),
            )));
        };
        let right_delimiter_at = group(b"right_delimiter").unwrap_or(right_at + 2);

        let mut standard_rules: Vec<Vec<u8>> = Vec::new();
        for part in &parts {
            let replaced = replace_all(part, b"||", b"|");
            let part = php2rs_compatibility_tools::value::string::trim(&replaced);
            if let Some(groups) = interval.captures_from(part, 0).map_err(match_error)? {
                let text = |i: usize| -> &[u8] {
                    groups
                        .get(i)
                        .copied()
                        .flatten()
                        .map_or(&[][..], |(start, end)| &part[start..end])
                };
                let message = text(message_at);
                if text(2).is_empty() {
                    let left = text(left_at);
                    let right = text(right_at);
                    let left_number = if left == b"-Inf" {
                        f64::NEG_INFINITY
                    } else {
                        string_to_float(left)
                    };
                    let right_number = if is_numeric(right) {
                        string_to_float(right)
                    } else {
                        f64::INFINITY
                    };
                    let above = if text(left_delimiter_at) == b"[" {
                        number >= left_number
                    } else {
                        number > left_number
                    };
                    let below = if text(right_delimiter_at) == b"]" {
                        number <= right_number
                    } else {
                        number < right_number
                    };
                    if above && below {
                        return strtr(message, parameters);
                    }
                } else {
                    for n in text(3).split(|b| *b == b',') {
                        if loose_equals(&Value::Float(number), &Value::string(n.to_vec())) {
                            return strtr(message, parameters);
                        }
                    }
                }
            } else if let Some(groups) = pcre(&NAMED_RULE)
                .captures_from(part, 0)
                .map_err(match_error)?
            {
                let rule = groups
                    .get(1)
                    .copied()
                    .flatten()
                    .map_or(&[][..], |(start, end)| &part[start..end]);
                standard_rules.push(rule.to_vec());
            } else {
                standard_rules.push(part.to_vec());
            }
        }

        let position = Self::get_pluralization_rule(number, &locale);
        if let Some(rule) = standard_rules.get(position) {
            return strtr(rule, parameters);
        }
        // When there's exactly one rule given, and that rule is a standard
        // rule, use this rule.
        if parts.len() == 1
            && let Some(rule) = standard_rules.first()
        {
            return strtr(rule, parameters);
        }
        let message = format!(
            "Unable to choose a translation for \"{}\" with locale \"{locale}\" for value \"{}\". Double check that this translation has the correct plural options (e.g. \"There is one apple|There are %count% apples\").",
            String::from_utf8_lossy(id),
            float_to_int(number),
        );
        Err(Thrown::new(INVALID_ARGUMENT_EXCEPTION, message, 0))
    }

    fn get_locale(&self) -> String {
        LocaleAwareInterface::get_locale(self)
    }
}

static ONLY_PIPES: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(b"/^\\|++$/").ok());
static PART: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(b"/(?:\\|\\||[^\\|])++/").ok());
static NAMED_RULE: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(b"/^\\w+\\:\\s*(.*?)$/").ok());
static INTERVAL: LazyLock<Option<Pcre>> =
    LazyLock::new(|| Pcre::new(include_bytes!("interval_regexp.txt").trim_ascii_end()).ok());

/// The compiled pattern. The patterns are constants that compile; a
/// pattern that did not would match nothing.
fn pcre(pattern: &LazyLock<Option<Pcre>>) -> &Pcre {
    static NEVER: LazyLock<Option<Pcre>> = LazyLock::new(|| Pcre::new(b"/(?!)/").ok());
    match (&**pattern, &*NEVER) {
        (Some(pcre), _) | (None, Some(pcre)) => pcre,
        (None, None) => unreachable_pattern(),
    }
}

#[expect(
    clippy::panic,
    reason = "`(?!)` is a valid pattern; compiling it cannot fail"
)]
fn unreachable_pattern() -> ! {
    panic!("the pattern (?!) compiles")
}

fn match_error(error: php2rs_compatibility_tools::regex::MatchError) -> Thrown {
    Thrown::new("Error", error.0, 0)
}

/// `preg_match_all()`'s full matches.
fn match_all(pattern: &Pcre, subject: &[u8]) -> Result<Vec<Vec<u8>>, Thrown> {
    let mut matches = Vec::new();
    let mut offset = 0;
    while offset <= subject.len() {
        let Some(groups) = pattern
            .captures_from(subject, offset)
            .map_err(match_error)?
        else {
            break;
        };
        let Some(Some((start, end))) = groups.first().copied() else {
            break;
        };
        matches.push(subject[start..end].to_vec());
        offset = if end > start { end } else { end + 1 };
    }
    Ok(matches)
}

fn replace_all(subject: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// `strtr($subject, $parameters)`: at each position the longest key that
/// matches is replaced by its value (converted to a string); replaced text
/// is not searched again, and empty keys are ignored.
pub fn strtr(subject: &[u8], parameters: &PhpArray) -> Result<PhpString, Thrown> {
    let mut pairs: Vec<(Vec<u8>, PhpString)> = Vec::with_capacity(parameters.len());
    for (key, value) in parameters.iter() {
        let key = key.bytes().into_owned();
        if key.is_empty() {
            continue;
        }
        pairs.push((key, ops::to_string(value)?));
    }
    if pairs.is_empty() {
        return Ok(PhpString::from(subject.to_vec()));
    }
    // Longest keys first; a later duplicate key cannot occur in an array.
    pairs.sort_by_key(|pair| std::cmp::Reverse(pair.0.len()));
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    'outer: while i < subject.len() {
        for (key, value) in &pairs {
            if subject[i..].starts_with(key) {
                out.extend_from_slice(value.as_bytes());
                i += key.len();
                continue 'outer;
            }
        }
        out.push(subject[i]);
        i += 1;
    }
    Ok(PhpString::from(out))
}
