//! PHP's `Spoofchecker` (intl) as `NoSuspiciousCharactersValidator` uses
//! it: `setAllowedLocales()`, `setChecks()`, `setRestrictionLevel()` and
//! `isSuspicious()` with the single-string checks of UTS #39 "Unicode
//! Security Mechanisms" (restriction levels, invisible characters, mixed
//! numbers, hidden overlays). Written from UTS #39 and from PHP's answers
//! on recorded inputs (`scripts/record.sh validator-spoofchecker`, ICU 78.3,
//! Unicode 17.0), not from php-src or ICU.
//!
//! Character properties come from ICU4X (`icu_properties`), NFD from
//! `icu_normalizer` and likely subtags from `icu_locale`, the ICU4X line
//! PLAN.md's stack row "Spoofchecker" names. What the recordings show:
//!
//! - `setAllowedLocales()` allows the characters whose Script is one of the
//!   locales' scripts, Common or Inherited, and adds the `CHAR_LIMIT`
//!   check. A list with no locale in it allows every character. A locale
//!   without `-` or `_` is first read as a script name (`Latin`, `yi` =
//!   Yi). Otherwise `ja` stands for Han, Hiragana and Katakana, `ko` for
//!   Hangul and Han, Chinese in Traditional Han for Han and Bopomofo, an
//!   explicit script for itself (`Hans` and `Hant` for Han), and else the
//!   locale's likely script decides;
//! - the restriction level of a text is UTS #39 section 5.2's, with
//!   `Script_Extensions` resolved as section 5.1 says (Han also counts as
//!   Han with Bopomofo, Japanese and Korean; Hiragana and Katakana as
//!   Japanese; Hangul as Korean; Bopomofo as Han with Bopomofo). A text
//!   with a character outside the allowed ones is unrestricted. Moderately
//!   restrictive texts are those whose characters, Latin ones left out,
//!   resolve to one script other than Cyrillic, Greek and Cherokee (no
//!   "Recommended" check);
//! - invisible: the same nonspacing mark twice in one run of nonspacing
//!   marks of the text's NFD;
//! - mixed numbers: decimal digits of more than one zero;
//! - hidden overlay: U+0307 right after a character that already shows a
//!   dot or that looks like one that does (`i`, `j`, `l`, `1`, `į`, ...),
//!   where characters of combining class other than 0 and 230 in between
//!   do not count (the text as written, not its NFD: `İ` passes). The
//!   characters were recorded (`LEAD`);
//! - the error code is the failed checks' bits; ill-formed UTF-8 is not
//!   suspicious (code 0).
//!
//! Upstream: none

use std::collections::BTreeSet;

use icu_locale::LocaleExpander;
use icu_locale_core::LanguageIdentifier;
use icu_locale_core::subtags::{Language, Region};
use icu_normalizer::DecomposingNormalizerBorrowed;
use icu_properties::props::{CanonicalCombiningClass, GeneralCategory, Script};
use icu_properties::script::ScriptWithExtensions;
use icu_properties::{CodePointMapData, PropertyParser};
use php2rs_compatibility_tools::value::Thrown;

use crate::exception::Error;

/// `Spoofchecker::SINGLE_SCRIPT_CONFUSABLE` (no effect on `isSuspicious()`).
pub const SINGLE_SCRIPT_CONFUSABLE: i64 = 1;
/// `Spoofchecker::MIXED_SCRIPT_CONFUSABLE` (no effect on `isSuspicious()`).
pub const MIXED_SCRIPT_CONFUSABLE: i64 = 2;
/// `Spoofchecker::WHOLE_SCRIPT_CONFUSABLE` (no effect on `isSuspicious()`).
pub const WHOLE_SCRIPT_CONFUSABLE: i64 = 4;
/// `Spoofchecker::ANY_CASE` (no effect on `isSuspicious()`).
pub const ANY_CASE: i64 = 8;
/// `Spoofchecker::SINGLE_SCRIPT`, the restriction level check.
pub const SINGLE_SCRIPT: i64 = 16;
/// `Spoofchecker::INVISIBLE`.
pub const INVISIBLE: i64 = 32;
/// `Spoofchecker::CHAR_LIMIT`.
pub const CHAR_LIMIT: i64 = 64;
/// `Spoofchecker::MIXED_NUMBERS`.
pub const MIXED_NUMBERS: i64 = 128;
/// `Spoofchecker::HIDDEN_OVERLAY`.
pub const HIDDEN_OVERLAY: i64 = 256;

/// `Spoofchecker::ASCII`.
pub const ASCII: i64 = 0x1000_0000;
/// `Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE`.
pub const SINGLE_SCRIPT_RESTRICTIVE: i64 = 0x2000_0000;
/// `Spoofchecker::HIGHLY_RESTRICTIVE`.
pub const HIGHLY_RESTRICTIVE: i64 = 0x3000_0000;
/// `Spoofchecker::MODERATELY_RESTRICTIVE`.
pub const MODERATELY_RESTRICTIVE: i64 = 0x4000_0000;
/// `Spoofchecker::MINIMALLY_RESTRICTIVE`.
pub const MINIMALLY_RESTRICTIVE: i64 = 0x5000_0000;
/// `Spoofchecker::UNRESTRICTIVE`.
pub const UNRESTRICTIVE: i64 = 0x6000_0000;

/// The restriction levels, from the most restrictive.
pub const LEVELS: [i64; 6] = [
    ASCII,
    SINGLE_SCRIPT_RESTRICTIVE,
    HIGHLY_RESTRICTIVE,
    MODERATELY_RESTRICTIVE,
    MINIMALLY_RESTRICTIVE,
    UNRESTRICTIVE,
];

/// The checks a new `Spoofchecker` makes.
const ALL_CHECKS: i64 = 0xffff;
/// The check bits `setChecks()` takes: the checks and ICU's "aux info"
/// bit.
const VALID_CHECKS: i64 = ALL_CHECKS | 0x4000_0000;

const COMBINING_DOT_ABOVE: char = '\u{0307}';

/// The characters after which U+0307 is a hidden overlay, as recorded
/// (among those of combining class 0 or 230).
const LEAD: &[(u32, u32)] = &[
    (0x0031, 0x0031),
    (0x0049, 0x0049),
    (0x0069, 0x006a),
    (0x006c, 0x006c),
    (0x007c, 0x007c),
    (0x012f, 0x012f),
    (0x0131, 0x0131),
    (0x0133, 0x0133),
    (0x0196, 0x0196),
    (0x01c0, 0x01c1),
    (0x01c8, 0x01c9),
    (0x01cb, 0x01cc),
    (0x0237, 0x0237),
    (0x0249, 0x0249),
    (0x0268, 0x026a),
    (0x029d, 0x029d),
    (0x02b2, 0x02b2),
    (0x02db, 0x02db),
    (0x037a, 0x037a),
    (0x0399, 0x0399),
    (0x03b9, 0x03b9),
    (0x03f3, 0x03f3),
    (0x0406, 0x0406),
    (0x042b, 0x042b),
    (0x044b, 0x044b),
    (0x0456, 0x0456),
    (0x0458, 0x0458),
    (0x04c0, 0x04c0),
    (0x04cf, 0x04cf),
    (0x0575, 0x0575),
    (0x0582, 0x0582),
    (0x0587, 0x0587),
    (0x05c0, 0x05c0),
    (0x05d5, 0x05d5),
    (0x05df, 0x05df),
    (0x05f0, 0x05f0),
    (0x0627, 0x0627),
    (0x0661, 0x0661),
    (0x06f1, 0x06f1),
    (0x07ca, 0x07ca),
    (0x13a5, 0x13a5),
    (0x16c1, 0x16c1),
    (0x1d62, 0x1d62),
    (0x1d96, 0x1d96),
    (0x1da4, 0x1da4),
    (0x1da8, 0x1da8),
    (0x1e2d, 0x1e2d),
    (0x1ecb, 0x1ecb),
    (0x1fbe, 0x1fbe),
    (0x2016, 0x2016),
    (0x2071, 0x2071),
    (0x2110, 0x2111),
    (0x2113, 0x2113),
    (0x2139, 0x2139),
    (0x2148, 0x2149),
    (0x2160, 0x2162),
    (0x2165, 0x2167),
    (0x216a, 0x216b),
    (0x2170, 0x2172),
    (0x2175, 0x2177),
    (0x217a, 0x217c),
    (0x2223, 0x2223),
    (0x2225, 0x2225),
    (0x2373, 0x2373),
    (0x23fd, 0x23fd),
    (0x2c7c, 0x2c7c),
    (0x2c92, 0x2c93),
    (0x2d4f, 0x2d4f),
    (0xa4f2, 0xa4f2),
    (0xa647, 0xa647),
    (0xa650, 0xa651),
    (0xab75, 0xab75),
    (0xfb01, 0xfb04),
    (0xfbea, 0xfbeb),
    (0xfc37, 0xfc37),
    (0xfc80, 0xfc80),
    (0xfc88, 0xfc88),
    (0xfe8d, 0xfe8e),
    (0xfefb, 0xfefc),
    (0xff29, 0xff29),
    (0xff49, 0xff4a),
    (0xff4c, 0xff4c),
    (0xffe8, 0xffe8),
    (0x1028a, 0x1028a),
    (0x10309, 0x10309),
    (0x10320, 0x10320),
    (0x118c3, 0x118c3),
    (0x11dda, 0x11dda),
    (0x11de1, 0x11de1),
    (0x16eaa, 0x16eaa),
    (0x16f28, 0x16f28),
    (0x1ccde, 0x1ccde),
    (0x1ccf1, 0x1ccf1),
    (0x1d408, 0x1d408),
    (0x1d422, 0x1d423),
    (0x1d425, 0x1d425),
    (0x1d43c, 0x1d43c),
    (0x1d456, 0x1d457),
    (0x1d459, 0x1d459),
    (0x1d470, 0x1d470),
    (0x1d48a, 0x1d48b),
    (0x1d48d, 0x1d48d),
    (0x1d4be, 0x1d4bf),
    (0x1d4c1, 0x1d4c1),
    (0x1d4d8, 0x1d4d8),
    (0x1d4f2, 0x1d4f3),
    (0x1d4f5, 0x1d4f5),
    (0x1d526, 0x1d527),
    (0x1d529, 0x1d529),
    (0x1d540, 0x1d540),
    (0x1d55a, 0x1d55b),
    (0x1d55d, 0x1d55d),
    (0x1d574, 0x1d574),
    (0x1d58e, 0x1d58f),
    (0x1d591, 0x1d591),
    (0x1d5a8, 0x1d5a8),
    (0x1d5c2, 0x1d5c3),
    (0x1d5c5, 0x1d5c5),
    (0x1d5dc, 0x1d5dc),
    (0x1d5f6, 0x1d5f7),
    (0x1d5f9, 0x1d5f9),
    (0x1d610, 0x1d610),
    (0x1d62a, 0x1d62b),
    (0x1d62d, 0x1d62d),
    (0x1d644, 0x1d644),
    (0x1d65e, 0x1d65f),
    (0x1d661, 0x1d661),
    (0x1d678, 0x1d678),
    (0x1d692, 0x1d693),
    (0x1d695, 0x1d695),
    (0x1d6a4, 0x1d6a5),
    (0x1d6b0, 0x1d6b0),
    (0x1d6ca, 0x1d6ca),
    (0x1d6ea, 0x1d6ea),
    (0x1d704, 0x1d704),
    (0x1d724, 0x1d724),
    (0x1d73e, 0x1d73e),
    (0x1d75e, 0x1d75e),
    (0x1d778, 0x1d778),
    (0x1d798, 0x1d798),
    (0x1d7b2, 0x1d7b2),
    (0x1d7cf, 0x1d7cf),
    (0x1d7d9, 0x1d7d9),
    (0x1d7e3, 0x1d7e3),
    (0x1d7ed, 0x1d7ed),
    (0x1d7f7, 0x1d7f7),
    (0x1df1a, 0x1df1a),
    (0x1e04c, 0x1e04d),
    (0x1e068, 0x1e068),
    (0x1e8c7, 0x1e8c7),
    (0x1ee00, 0x1ee00),
    (0x1ee80, 0x1ee80),
    (0x1fbf1, 0x1fbf1),
];

/// A set of scripts; `None` stands for every script.
type Scripts = Option<BTreeSet<Script>>;

/// The scripts a character's `Script_Extensions` resolves to, augmented as
/// UTS #39 section 5.1 says; `None` (every script) for Common and
/// Inherited.
fn augmented_scripts(ch: char) -> Scripts {
    let extensions = ScriptWithExtensions::new().get_script_extensions_val(ch);
    if extensions.contains(&Script::Common) || extensions.contains(&Script::Inherited) {
        return None;
    }
    let mut scripts = BTreeSet::new();
    for script in extensions.iter() {
        scripts.insert(script);
        if script == Script::Han {
            scripts.extend([Script::HanWithBopomofo, Script::Japanese, Script::Korean]);
        } else if script == Script::Hiragana || script == Script::Katakana {
            scripts.insert(Script::Japanese);
        } else if script == Script::Hangul {
            scripts.insert(Script::Korean);
        } else if script == Script::Bopomofo {
            scripts.insert(Script::HanWithBopomofo);
        }
    }
    Some(scripts)
}

/// The resolved script set of some characters: the scripts all of them
/// are written in.
fn resolved(chars: impl Iterator<Item = char>) -> Scripts {
    let mut resolved: Scripts = None;
    for ch in chars {
        let Some(scripts) = augmented_scripts(ch) else {
            continue;
        };
        resolved = Some(match resolved {
            None => scripts,
            Some(current) => current.intersection(&scripts).copied().collect(),
        });
    }
    resolved
}

fn is_empty(scripts: &Scripts) -> bool {
    scripts.as_ref().is_some_and(BTreeSet::is_empty)
}

fn has(scripts: &Scripts, script: Script) -> bool {
    scripts
        .as_ref()
        .is_none_or(|scripts| scripts.contains(&script))
}

/// The scripts one entry of `setAllowedLocales()`'s list stands for.
fn locale_scripts(locale: &str) -> Vec<Script> {
    if !locale.contains(['-', '_'])
        && let Some(script) = PropertyParser::<Script>::new().get_loose(locale)
    {
        return vec![script];
    }
    let base = locale.split(['@', '.']).next().unwrap_or_default();
    let mut subtags = base.split(['-', '_']);
    let Some(language) = subtags
        .next()
        .filter(|language| {
            (2..=3).contains(&language.len()) && language.bytes().all(|b| b.is_ascii_alphabetic())
        })
        .and_then(|language| Language::try_from_str(&language.to_ascii_lowercase()).ok())
    else {
        return Vec::new();
    };
    let mut rest: Vec<&str> = subtags.collect();
    let script = rest
        .first()
        .filter(|script| script.len() == 4 && script.bytes().all(|b| b.is_ascii_alphabetic()))
        .copied();
    if script.is_some() {
        rest.remove(0);
    }
    let region = rest.first().and_then(|region| {
        let region = region.to_ascii_uppercase();
        let valid = (region.len() == 2 && region.bytes().all(|b| b.is_ascii_alphabetic()))
            || (region.len() == 3 && region.bytes().all(|b| b.is_ascii_digit()));
        valid.then(|| Region::try_from_str(&region).ok()).flatten()
    });
    if let Some(scripts) = scripts_of(language.as_str(), script) {
        return scripts;
    }
    let mut likely = LanguageIdentifier {
        language,
        region,
        ..LanguageIdentifier::UNKNOWN
    };
    if likely == LanguageIdentifier::UNKNOWN {
        // CLDR's likely subtags of `und`, which ICU applies and ICU4X does
        // not
        likely.language = icu_locale_core::subtags::language!("en");
    }
    // a language without likely subtags (`xx`) stays without a script
    LocaleExpander::new_extended().maximize(&mut likely);
    let script = likely.script.map(|script| script.to_string());
    scripts_of(likely.language.as_str(), script.as_deref()).unwrap_or_default()
}

/// The scripts of a language with a script subtag; `None` when that does
/// not decide them.
fn scripts_of(language: &str, script: Option<&str>) -> Option<Vec<Script>> {
    match language {
        "ja" => return Some(vec![Script::Han, Script::Hiragana, Script::Katakana]),
        "ko" => return Some(vec![Script::Hangul, Script::Han]),
        _ => {}
    }
    let script = script?;
    if language == "zh" && script.eq_ignore_ascii_case("Hant") {
        return Some(vec![Script::Han, Script::Bopomofo]);
    }
    let script = PropertyParser::<Script>::new().get_loose(script)?;
    Some(vec![
        if script == Script::SimplifiedHan || script == Script::TraditionalHan {
            Script::Han
        } else {
            script
        },
    ])
}

/// The digit value of a decimal digit: decimal digits come in runs of
/// zero to nine.
fn zero_of(ch: char) -> Option<u32> {
    let categories = CodePointMapData::<GeneralCategory>::new();
    if categories.get(ch) != GeneralCategory::DecimalNumber {
        return None;
    }
    let code = u32::from(ch);
    let mut start = code;
    while start > 0 && categories.get32(start - 1) == GeneralCategory::DecimalNumber {
        start -= 1;
    }
    Some(code - (code - start) % 10)
}

fn is_lead(ch: char) -> bool {
    let code = u32::from(ch);
    LEAD.binary_search_by(|&(first, last)| {
        if last < code {
            std::cmp::Ordering::Less
        } else if first > code {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    })
    .is_ok()
}

/// `new \Spoofchecker()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spoofchecker {
    checks: i64,
    restriction_level: i64,
    /// The scripts `setAllowedLocales()` allows; `None` allows every
    /// character.
    allowed: Option<BTreeSet<Script>>,
}

impl Default for Spoofchecker {
    fn default() -> Self {
        Self {
            checks: ALL_CHECKS,
            restriction_level: HIGHLY_RESTRICTIVE,
            allowed: None,
        }
    }
}

impl Spoofchecker {
    /// `new \Spoofchecker()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `setAllowedLocales($locales)`: a comma-separated list of locales.
    pub fn set_allowed_locales(&mut self, locales: &str) {
        let locales: Vec<&str> = locales
            .split(',')
            .map(str::trim)
            .filter(|locale| !locale.is_empty())
            .collect();
        self.allowed = if locales.is_empty() {
            None
        } else {
            let mut allowed = BTreeSet::from([Script::Common, Script::Inherited]);
            for locale in locales {
                allowed.extend(locale_scripts(locale));
            }
            Some(allowed)
        };
        self.checks |= CHAR_LIMIT;
    }

    /// `setChecks($checks)`. PHP warns (`U_ILLEGAL_ARGUMENT_ERROR`) and
    /// keeps the checks for a bit outside them: `false` then.
    pub fn set_checks(&mut self, checks: i64) -> bool {
        if checks & !VALID_CHECKS != 0 {
            return false;
        }
        self.checks = checks;
        true
    }

    /// `setRestrictionLevel($level)`.
    ///
    /// # Errors
    ///
    /// PHP's `ValueError` for a value that is not a restriction level.
    pub fn set_restriction_level(&mut self, level: i64) -> Result<(), Error> {
        if !LEVELS.contains(&level) {
            return Err(Error::php(Thrown::new(
                "ValueError",
                "Spoofchecker::setRestrictionLevel(): Argument #1 ($level) must be one of \
                 Spoofchecker::ASCII, Spoofchecker::SINGLE_SCRIPT_RESTRICTIVE, \
                 Spoofchecker::HIGHLY_RESTRICTIVE, Spoofchecker::MODERATELY_RESTRICTIVE, \
                 Spoofchecker::MINIMALLY_RESTRICTIVE, or Spoofchecker::UNRESTRICTIVE",
                0,
            )));
        }
        self.restriction_level = level;
        Ok(())
    }

    fn is_allowed(&self, ch: char) -> bool {
        self.allowed
            .as_ref()
            .is_none_or(|allowed| allowed.contains(&ScriptWithExtensions::new().get_script_val(ch)))
    }

    /// The most restrictive level the text passes, with the allowed
    /// locales.
    #[must_use]
    pub fn restriction_level(&self, text: &str) -> i64 {
        if !text.chars().all(|ch| self.is_allowed(ch)) {
            return UNRESTRICTIVE;
        }
        if text.is_ascii() {
            return ASCII;
        }
        if !is_empty(&resolved(text.chars())) {
            return SINGLE_SCRIPT_RESTRICTIVE;
        }
        let extensions = ScriptWithExtensions::new();
        let without_latin = resolved(
            text.chars()
                .filter(|&ch| !extensions.has_script(ch, Script::Latin)),
        );
        if [Script::HanWithBopomofo, Script::Japanese, Script::Korean]
            .iter()
            .any(|&script| {
                without_latin
                    .as_ref()
                    .is_some_and(|set| set.contains(&script))
            })
        {
            return HIGHLY_RESTRICTIVE;
        }
        if !is_empty(&without_latin)
            && ![Script::Cyrillic, Script::Greek, Script::Cherokee]
                .iter()
                .any(|&script| has(&without_latin, script))
        {
            return MODERATELY_RESTRICTIVE;
        }
        MINIMALLY_RESTRICTIVE
    }

    /// `isSuspicious($text, $errorCode)`: whether a check fails, and the
    /// failed checks' bits.
    #[must_use]
    pub fn is_suspicious(&self, text: &[u8]) -> (bool, i64) {
        let Ok(text) = std::str::from_utf8(text) else {
            return (false, 0);
        };
        let mut result = 0;
        if self.checks & SINGLE_SCRIPT != 0 && self.restriction_level(text) > self.restriction_level
        {
            result |= SINGLE_SCRIPT;
        }
        if self.checks & CHAR_LIMIT != 0 && !text.chars().all(|ch| self.is_allowed(ch)) {
            result |= CHAR_LIMIT;
        }
        if self.checks & MIXED_NUMBERS != 0 {
            let zeros: BTreeSet<u32> = text.chars().filter_map(zero_of).collect();
            if zeros.len() > 1 {
                result |= MIXED_NUMBERS;
            }
        }
        if self.checks & INVISIBLE != 0
            && has_invisible(&DecomposingNormalizerBorrowed::new_nfd().normalize(text))
        {
            result |= INVISIBLE;
        }
        if self.checks & HIDDEN_OVERLAY != 0 && has_hidden_overlay(text) {
            result |= HIDDEN_OVERLAY;
        }
        (result != 0, result)
    }
}

/// Whether a run of nonspacing marks has the same mark twice.
fn has_invisible(nfd: &str) -> bool {
    let categories = CodePointMapData::<GeneralCategory>::new();
    let mut marks: Vec<char> = Vec::new();
    for ch in nfd.chars() {
        if categories.get(ch) != GeneralCategory::NonspacingMark {
            marks.clear();
        } else if marks.contains(&ch) {
            return true;
        } else {
            marks.push(ch);
        }
    }
    false
}

/// Whether U+0307 follows a character that hides it.
fn has_hidden_overlay(text: &str) -> bool {
    let classes = CodePointMapData::<CanonicalCombiningClass>::new();
    let mut after_lead = false;
    for ch in text.chars() {
        if after_lead && ch == COMBINING_DOT_ABOVE {
            return true;
        }
        let class = classes.get(ch);
        if class == CanonicalCombiningClass::NotReordered || class == CanonicalCombiningClass::Above
        {
            after_lead = is_lead(ch);
        }
    }
    false
}
