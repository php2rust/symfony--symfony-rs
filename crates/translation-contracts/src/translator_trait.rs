//! Port of Symfony\Contracts\Translation\TranslatorTrait.php: the
//! translator that only replaces parameters and picks a plural form.
//!
//! [`TranslatorTrait`] holds the trait's state (the locale) and is itself
//! the class `new class implements TranslatorInterface { use
//! TranslatorTrait; }`. A class using the trait calls
//! [`TranslatorTrait::trans_with`] with itself as `$this`.
//!
//! The exception a plural message with no matching form throws is
//! `Symfony\Component\Translation\Exception\InvalidArgumentException`, as
//! upstream throws it when symfony/translation is installed (the
//! `class_exists()` branch); `Locale::getDefault()` is php-intl's, as with
//! the intl extension loaded.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/translation-contracts TranslatorTrait.php

use std::sync::{LazyLock, Mutex, PoisonError};

use php_intl::Locale;
use php_pcre::Pcre;
use php_value::numeric::{float_cast, is_numeric, string_to_float};
use php_value::ops::{float_to_int, to_string};
use php_value::string::{trim, truthy};
use php_value::{Key, PhpArray, PhpString, Thrown, Value, compare};

use crate::{LocaleAwareInterface, TranslatorInterface, translate_parameters};

/// The class of the exception `trans()` throws for a plural message
/// without a form for the number.
pub const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Translation\\Exception\\InvalidArgumentException";

/// The trait's interval rule, as upstream writes it.
const INTERVAL_REGEXP: &[u8] = br"/^(?P<interval>
    ({\s*
        (\-?\d+(\.\d+)?[\s*,\s*\-?\d+(\.\d+)?]*)
    \s*})

        |

    (?P<left_delimiter>[\[\]])
        \s*
        (?P<left>-Inf|\-?\d+(\.\d+)?)
        \s*,\s*
        (?P<right>\+?Inf|\-?\d+(\.\d+)?)
        \s*
    (?P<right_delimiter>[\[\]])
)\s*(?P<message>.*?)$/xs";

/// A standard rule with a name (`one: ...`).
const NAMED_RULE: &[u8] = br"/^\w+\:\s*(.*?)$/";

static PATTERNS: LazyLock<Result<(Pcre, Pcre), Thrown>> = LazyLock::new(|| {
    let compile =
        |pattern: &[u8]| Pcre::new(pattern).map_err(|e| Thrown::new("Error", e.to_string(), 0));
    Ok((compile(INTERVAL_REGEXP)?, compile(NAMED_RULE)?))
});

/// The trait's state, and the anonymous class that only uses the trait.
#[derive(Debug, Default)]
pub struct TranslatorTrait {
    locale: Mutex<Option<PhpString>>,
}

impl TranslatorTrait {
    pub fn new() -> Self {
        Self::default()
    }

    /// `setLocale(string $locale)`: kept as given.
    pub fn set_locale(&self, locale: &[u8]) {
        *self.locale.lock().unwrap_or_else(PoisonError::into_inner) = Some(locale.into());
    }

    /// `getLocale()`: the locale set, else `Locale::getDefault()`.
    pub fn get_locale(&self) -> PhpString {
        match &*self.locale.lock().unwrap_or_else(PoisonError::into_inner) {
            Some(locale) if !locale.as_bytes().is_empty() => locale.clone(),
            _ => PhpString::from(Locale::get_default()),
        }
    }

    /// `trans()` with `this` as `$this`: what a translatable parameter is
    /// translated with.
    #[expect(clippy::too_many_lines, reason = "upstream's method, kept whole")]
    pub fn trans_with(
        &self,
        this: &dyn TranslatorInterface,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        let Some(id) = id.filter(|id| !id.is_empty()) else {
            return Ok(PhpString::default());
        };

        let parameters = translate_parameters(parameters, this, locale)?;

        let count = match parameters.get(&Key::from("%count%")) {
            Some(count @ (Value::Int(_) | Value::Float(_))) => count,
            Some(count @ Value::String(s)) if is_numeric(s.as_bytes()) => count,
            _ => return strtr(id, &parameters),
        };

        let number = float_cast(count);
        let locale = match locale {
            Some(locale) if truthy(locale) => PhpString::from(locale),
            _ => self.get_locale(),
        };

        let parts: Vec<&[u8]> = if id.iter().all(|&b| b == b'|') {
            id.split(|&b| b == b'|').collect()
        } else {
            runs(id)
        };

        let (interval, named) = PATTERNS.as_ref().map_err(Clone::clone)?;
        let group = |name: &[u8]| {
            interval
                .group_names()
                .iter()
                .position(|n| *n == Some(name))
                .unwrap_or_default()
        };
        let (left_delimiter, left, right, right_delimiter, message) = (
            group(b"left_delimiter"),
            group(b"left"),
            group(b"right"),
            group(b"right_delimiter"),
            group(b"message"),
        );
        let match_error = |e: php_pcre::MatchError| Thrown::new("Error", e.0, 0);

        let mut standard_rules: Vec<Vec<u8>> = Vec::new();
        for part in &parts {
            let part = replace_double_pipes(part);
            let part = trim(&part);
            let text = |groups: &php_pcre::Groups, i: usize| -> &[u8] {
                groups
                    .get(i)
                    .copied()
                    .flatten()
                    .map_or(&[][..], |(start, end)| &part[start..end])
            };

            // try to match an explicit rule, then fallback to the standard ones
            if let Some(matches) = interval.captures_from(part, 0).map_err(match_error)? {
                if text(&matches, 2).is_empty() {
                    let left_number = if text(&matches, left) == b"-Inf" {
                        f64::NEG_INFINITY
                    } else {
                        string_to_float(text(&matches, left))
                    };
                    let right_text = text(&matches, right);
                    let right_number = if is_numeric(right_text) {
                        string_to_float(right_text)
                    } else {
                        f64::INFINITY
                    };

                    let above = if text(&matches, left_delimiter) == b"[" {
                        number >= left_number
                    } else {
                        number > left_number
                    };
                    let below = if text(&matches, right_delimiter) == b"]" {
                        number <= right_number
                    } else {
                        number < right_number
                    };
                    if above && below {
                        return strtr(text(&matches, message), &parameters);
                    }
                } else {
                    for n in text(&matches, 3).split(|&b| b == b',') {
                        if compare::loose_equals(&Value::Float(number), &bytes(n)) {
                            return strtr(text(&matches, message), &parameters);
                        }
                    }
                }
            } else if let Some(matches) = named.captures_from(part, 0).map_err(match_error)? {
                standard_rules.push(text(&matches, 1).to_vec());
            } else {
                standard_rules.push(part.to_vec());
            }
        }

        let position = get_pluralization_rule(number, locale.as_bytes());

        let Some(rule) = standard_rules.get(position) else {
            // when there's exactly one rule given, and that rule is a standard
            // rule, use this rule
            if parts.len() == 1
                && let Some(rule) = standard_rules.first()
            {
                return strtr(rule, &parameters);
            }

            let mut message = b"Unable to choose a translation for \"".to_vec();
            message.extend_from_slice(id);
            message.extend_from_slice(b"\" with locale \"");
            message.extend_from_slice(locale.as_bytes());
            message.extend_from_slice(b"\" for value \"");
            message.extend_from_slice(float_to_int(number).to_string().as_bytes());
            message.extend_from_slice(b"\". Double check that this translation has the correct plural options (e.g. \"There is one apple|There are %count% apples\").");

            return Err(Thrown::new(INVALID_ARGUMENT_EXCEPTION, message, 0));
        };

        strtr(rule, &parameters)
    }
}

impl TranslatorInterface for TranslatorTrait {
    fn trans(
        &self,
        id: Option<&[u8]>,
        parameters: &PhpArray,
        _domain: Option<&[u8]>,
        locale: Option<&[u8]>,
    ) -> Result<PhpString, Thrown> {
        self.trans_with(self, id, parameters, locale)
    }

    fn get_locale(&self) -> PhpString {
        Self::get_locale(self)
    }
}

impl LocaleAwareInterface for TranslatorTrait {
    fn set_locale(&self, locale: &[u8]) -> Result<(), Thrown> {
        Self::set_locale(self, locale);
        Ok(())
    }

    fn get_locale(&self) -> PhpString {
        Self::get_locale(self)
    }
}

/// `preg_match_all('/(?:\|\||[^\|])++/', $id)`: the runs of `||` pairs
/// and other bytes between single pipes.
fn runs(id: &[u8]) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < id.len() {
        let start = i;
        loop {
            if id[i..].starts_with(b"||") {
                i += 2;
            } else if i < id.len() && id[i] != b'|' {
                i += 1;
            } else {
                break;
            }
        }
        if i > start {
            parts.push(&id[start..i]);
        } else {
            i += 1;
        }
    }
    parts
}

/// `str_replace('||', '|', $part)`.
fn replace_double_pipes(part: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(part.len());
    let mut i = 0;
    while i < part.len() {
        out.push(part[i]);
        i += if part[i..].starts_with(b"||") { 2 } else { 1 };
    }
    out
}

/// `strtr($subject, $pairs)`: at each position the longest key is
/// replaced, and replaced text is not searched again; empty keys are
/// ignored. A value is converted to a string when its key matches, or
/// first thing when it is the only pair, as PHP does.
pub fn strtr(subject: &[u8], pairs: &PhpArray) -> Result<PhpString, Thrown> {
    let pairs: Vec<(Vec<u8>, &Value)> = pairs
        .iter()
        .map(|(key, value)| (key.bytes().into_owned(), value))
        .collect();
    if let [(from, to)] = pairs.as_slice()
        && !from.is_empty()
    {
        to_string(to)?;
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let found = pairs
            .iter()
            .filter(|(from, _)| !from.is_empty() && subject[i..].starts_with(from))
            .max_by_key(|(from, _)| from.len());
        if let Some((from, to)) = found {
            out.extend_from_slice(to_string(to)?.as_bytes());
            i += from.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    Ok(PhpString::from(out))
}

/// `getPluralizationRule($number, $locale)`: the plural position for the
/// locale and number.
///
/// The plural rules are derived from code of the Zend Framework (2010-09-25),
/// which is subject to the new BSD license (<http://framework.zend.com/license/new-bsd>).
/// Copyright (c) 2005-2010 Zend Technologies USA Inc. (<http://www.zend.com>)
#[expect(clippy::too_many_lines, reason = "upstream's table of locales")]
pub fn get_pluralization_rule(number: f64, locale: &[u8]) -> usize {
    let number = number.abs();
    // `$number % $n`: the number as an integer.
    let int = float_to_int(number);
    let m10 = int % 10;
    let m100 = int % 100;
    #[expect(clippy::float_cmp, reason = "PHP's `1 == $number`")]
    let is = |n: f64| number == n;

    let language = if locale != b"pt_BR" && locale != b"en_US_POSIX" && locale.len() > 3 {
        locale
            .iter()
            .rposition(|&b| b == b'_')
            .map_or(&[][..], |i| &locale[..i])
    } else {
        locale
    };

    match language {
        b"af" | b"bn" | b"bg" | b"ca" | b"da" | b"de" | b"el" | b"en" | b"en_US_POSIX" | b"eo"
        | b"es" | b"et" | b"eu" | b"fa" | b"fi" | b"fo" | b"fur" | b"fy" | b"gl" | b"gu"
        | b"ha" | b"he" | b"hu" | b"is" | b"it" | b"ku" | b"lb" | b"ml" | b"mn" | b"mr"
        | b"nah" | b"nb" | b"ne" | b"nl" | b"nn" | b"no" | b"oc" | b"om" | b"or" | b"pa"
        | b"pap" | b"ps" | b"pt" | b"so" | b"sq" | b"sv" | b"sw" | b"ta" | b"te" | b"tk"
        | b"ur" | b"zu" => usize::from(!is(1.0)),
        b"am" | b"bh" | b"fil" | b"fr" | b"gun" | b"hi" | b"hy" | b"ln" | b"mg" | b"nso"
        | b"pt_BR" | b"ti" | b"wa" => usize::from(number >= 2.0),
        b"be" | b"bs" | b"hr" | b"ru" | b"sh" | b"sr" | b"uk" => {
            if m10 == 1 && m100 != 11 {
                0
            } else if (2..=4).contains(&m10) && !(10..20).contains(&m100) {
                1
            } else {
                2
            }
        }
        b"cs" | b"sk" => {
            if is(1.0) {
                0
            } else if (2.0..=4.0).contains(&number) {
                1
            } else {
                2
            }
        }
        b"ga" => {
            if is(1.0) {
                0
            } else if is(2.0) {
                1
            } else {
                2
            }
        }
        b"lt" => {
            if m10 == 1 && m100 != 11 {
                0
            } else if m10 >= 2 && !(10..20).contains(&m100) {
                1
            } else {
                2
            }
        }
        b"sl" => match m100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        b"mk" => usize::from(m10 != 1),
        b"mt" => {
            if is(1.0) {
                0
            } else if is(0.0) || (m100 > 1 && m100 < 11) {
                1
            } else if m100 > 10 && m100 < 20 {
                2
            } else {
                3
            }
        }
        b"lv" => {
            if is(0.0) {
                0
            } else if m10 == 1 && m100 != 11 {
                1
            } else {
                2
            }
        }
        b"pl" => {
            if is(1.0) {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
        b"cy" => {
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
        b"ro" => {
            if is(1.0) {
                0
            } else if is(0.0) || (m100 > 0 && m100 < 20) {
                1
            } else {
                2
            }
        }
        b"ar" => {
            if is(0.0) {
                0
            } else if is(1.0) {
                1
            } else if is(2.0) {
                2
            } else if (3..=10).contains(&m100) {
                3
            } else if (11..=99).contains(&m100) {
                4
            } else {
                5
            }
        }
        _ => 0,
    }
}

/// A string value.
fn bytes(s: &[u8]) -> Value {
    Value::String(PhpString::from(s))
}
