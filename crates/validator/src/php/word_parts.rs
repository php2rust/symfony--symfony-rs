//! PHP's `IntlBreakIterator::createWordInstance($locale)` with
//! `getPartsIterator()`: a text cut at its word boundaries, for
//! `WordCountValidator`. Written from PHP's answers on recorded inputs
//! (`scripts/record.sh validator-word-parts`, ICU 78.3), not from php-src.
//!
//! The boundaries come from ICU4X's `icu_segmenter` with dictionaries
//! (PLAN.md stack row "Word boundaries for `WordCount`"), which gives PHP's
//! parts for the recorded texts and locales but two cases:
//!
//! - ICU's `en_US_POSIX` word rules (also chosen by `C` and `POSIX`) break
//!   at a full stop between letters (`U.S.A`); ICU4X has no such rules, so
//!   that locale is refused with an `Unsupported` error;
//! - a run of hiragana outside ICU's dictionary is one part per letter in
//!   ICU 78.3 and longer parts in ICU4X's data (PLAN.md decision 24).
//!
//! As PHP's, the parts are the text's own bytes: each ill-formed UTF-8
//! sequence (its maximal subpart) is read as one U+FFFD, and is kept as
//! written in its part.
//!
//! Upstream: none

use icu_locale_core::LanguageIdentifier;
use icu_properties::props::{Ideographic, LineBreak, Script, WordBreak};
use icu_properties::{CodePointMapData, CodePointSetData};
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakOptions;
use php2rs_compatibility_tools::value::Thrown;

use crate::exception::Error;

/// Whether ICU picks its `en_US_POSIX` word rules for the locale.
fn is_posix(locale: &str) -> bool {
    let normalized = locale.replace('-', "_").to_ascii_lowercase();
    let base = normalized.split(['@', '.']).next().unwrap_or_default();
    base == "c" || base == "posix" || base.starts_with("en_us_posix")
}

/// The text as UTF-8, each ill-formed sequence as U+FFFD, with the offset
/// in the text of each byte offset of the result (one more entry for the
/// end).
fn decode(text: &[u8]) -> (String, Vec<usize>) {
    let mut decoded = String::with_capacity(text.len());
    let mut offsets = Vec::with_capacity(text.len() + 1);
    let mut position = 0;
    for chunk in text.utf8_chunks() {
        let valid = chunk.valid();
        decoded.push_str(valid);
        offsets.extend(position..position + valid.len());
        position += valid.len();
        let invalid = chunk.invalid();
        if !invalid.is_empty() {
            decoded.push(char::REPLACEMENT_CHARACTER);
            offsets.extend([position; 3]);
            position += invalid.len();
        }
    }
    offsets.push(position);
    (decoded, offsets)
}

/// A part of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub text: Vec<u8>,
    /// `$parts->getRuleStatus() >= IntlBreakIterator::WORD_NONE_LIMIT`:
    /// whether ICU's rules take the part as a word (a number, letters, kana
    /// or ideographs), not as a space, punctuation or a symbol.
    pub is_word: bool,
}

/// Whether ICU's word rules give a part a status of letters, numbers, kana
/// or ideographs. (ICU4X's own `WordType` reads the last character alone: a
/// letter with a vowel sign is no word there.)
fn is_word(part: &str) -> bool {
    let word_break = CodePointMapData::<WordBreak>::new();
    let script = CodePointMapData::<Script>::new();
    let line_break = CodePointMapData::<LineBreak>::new();
    let ideographic = CodePointSetData::new::<Ideographic>();
    part.chars().any(|c| {
        let has_word_rule = match word_break.get(c) {
            // ICU keeps the iteration mark (々) out of its letters
            WordBreak::ALetter => script.get(c) != Script::Han,
            WordBreak::HebrewLetter | WordBreak::Katakana | WordBreak::Numeric => true,
            _ => false,
        };
        has_word_rule
            || script.get(c) == Script::Hiragana
            || ideographic.contains(c)
            || line_break.get(c) == LineBreak::ComplexContext
    }) || part
        .chars()
        // a run of underscores, not a single one
        .filter(|&c| word_break.get(c) == WordBreak::ExtendNumLet)
        .nth(1)
        .is_some()
}

/// The parts of `IntlBreakIterator::createWordInstance($locale)
/// ->setText($text)->getPartsIterator()`; `locale` `None` is
/// `Locale::getDefault()`.
pub fn word_parts(text: &[u8], locale: Option<&str>) -> Result<Vec<Part>, Error> {
    let locale = locale.map_or_else(
        php2rs_compatibility_tools::intl::Locale::get_default,
        str::to_owned,
    );
    if is_posix(&locale) {
        return Err(Error::php(Thrown::new(
            "Unsupported",
            format!(
                "IntlBreakIterator::createWordInstance(): ICU's word rules of \"{locale}\" are not ported"
            ),
            0,
        )));
    }

    // ICU's resource lookup reads the language part; a locale it does not
    // know falls back to the root rules, as `None` does here
    let language = locale.replace('_', "-");
    let language = language.split(['@', '.']).next().unwrap_or_default();
    let language = language.parse::<LanguageIdentifier>().ok();
    let mut options = WordBreakOptions::default();
    options.content_locale = language.as_ref();
    let segmenter = WordSegmenter::try_new_dictionary(options).map_err(|e| {
        Error::php(Thrown::new(
            "Unsupported",
            format!("IntlBreakIterator::createWordInstance(): {e}"),
            0,
        ))
    })?;

    let (decoded, offsets) = decode(text);
    let mut parts = Vec::new();
    let mut start = 0;
    let mut decoded_start = 0;
    for boundary in segmenter.as_borrowed().segment_str(&decoded) {
        let end = offsets.get(boundary).copied().unwrap_or(text.len());
        if let Some(part) = text.get(start..end).filter(|part| !part.is_empty()) {
            parts.push(Part {
                text: part.to_vec(),
                is_word: is_word(&decoded[decoded_start..boundary]),
            });
        }
        start = end;
        decoded_start = boundary;
    }
    Ok(parts)
}
