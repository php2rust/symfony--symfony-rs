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

/// `iterator_to_array(IntlBreakIterator::createWordInstance($locale)
/// ->setText($text)->getPartsIterator())`; `locale` `None` is
/// `Locale::getDefault()`.
pub fn word_parts(text: &[u8], locale: Option<&str>) -> Result<Vec<Vec<u8>>, Error> {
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
    let boundaries: Vec<usize> = segmenter
        .as_borrowed()
        .segment_str(&decoded)
        .map(|boundary| offsets.get(boundary).copied().unwrap_or(text.len()))
        .collect();
    Ok(boundaries
        .windows(2)
        .filter_map(|pair| text.get(pair[0]..pair[1]).map(<[u8]>::to_vec))
        .filter(|part| !part.is_empty())
        .collect())
}
