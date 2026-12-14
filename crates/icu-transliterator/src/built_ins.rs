//! Upstream: none
//!
//! The ICU built-in transliterators that ICU4X lacks: `Any-Title` (ICU's
//! `TitlecaseTransliterator`) and `Any-BreakInternal` (ICU's
//! `BreakTransliterator`). CLDR's el-Title, nl-Title and Thai-Latin call
//! them; their compiled rules name them `und-x-totitle` and
//! `und-x-brkintrn` (scripts/icu-data).

use std::ops::Range;

use icu_casemap::CaseMapper;
use icu_casemap::options::{LeadingAdjustment, TitlecaseOptions, TrailingCase};
use icu_experimental::transliterate::CustomTransliterator;
use icu_locale_core::{LanguageIdentifier, Locale};
use icu_properties::props::{CaseIgnorable, Cased, GeneralCategory, GeneralCategoryGroup};
use icu_properties::{CodePointMapData, CodePointSetData};
use icu_provider::DataError;
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakOptions;

/// The override lookup of ICU4X's transliterator: the built-ins the
/// compiled rules refer to.
pub(crate) fn lookup(locale: &Locale) -> Option<Result<Box<dyn CustomTransliterator>, DataError>> {
    match locale.to_string().as_str() {
        "und-x-totitle" => Some(Ok(Box::new(AnyTitle))),
        "und-x-brkintrn" => Some(Ok(Box::new(BreakInternal))),
        _ => None,
    }
}

/// Whether ICU's titlecasing goes on in lowercase after `c`: ICU's
/// `ucase_getTypeOrIgnorable()` is non-zero for a cased or a
/// case-ignorable character.
fn continues_word(c: char) -> bool {
    CodePointSetData::new::<Cased>().contains(c)
        || CodePointSetData::new::<CaseIgnorable>().contains(c)
}

/// `Any-Title`: titlecases the first character of each word and lowercases
/// the others, where a word starts after a character that is neither cased
/// nor case-ignorable (or at the start of the text). The text before
/// `range` is context only.
pub(crate) fn title(input: &str, range: Range<usize>) -> String {
    let Some(text) = input.get(range.clone()) else {
        return String::new();
    };
    let root = LanguageIdentifier::UNKNOWN;
    let casemapper = CaseMapper::new();
    let mut options = TitlecaseOptions::default();
    options.leading_adjustment = Some(LeadingAdjustment::None);
    options.trailing_case = Some(TrailingCase::Lower);

    let mut out = String::with_capacity(text.len());
    let mut do_title = input
        .get(..range.start)
        .and_then(|before| before.chars().next_back())
        .is_none_or(|c| !continues_word(c));
    // Segments: each starts where ICU titlecases and runs up to the next
    // such character
    let mut start = 0;
    let mut segment_titled = do_title;
    for (i, c) in text.char_indices() {
        if do_title && i > start {
            out.push_str(&map_segment(
                casemapper,
                &text[start..i],
                segment_titled,
                &root,
                options,
            ));
            start = i;
            segment_titled = true;
        }
        do_title = !continues_word(c);
    }
    out.push_str(&map_segment(
        casemapper,
        &text[start..],
        segment_titled,
        &root,
        options,
    ));
    out
}

fn map_segment(
    casemapper: icu_casemap::CaseMapperBorrowed<'_>,
    segment: &str,
    titled: bool,
    root: &LanguageIdentifier,
    options: TitlecaseOptions,
) -> String {
    if titled {
        casemapper
            .titlecase_segment_with_only_case_data_to_string(segment, root, options)
            .into_owned()
    } else {
        casemapper.lowercase_to_string(segment, root).into_owned()
    }
}

/// `Any-Title` for the compiled rules.
#[derive(Debug)]
struct AnyTitle;

impl CustomTransliterator for AnyTitle {
    fn transliterate(&self, input: &str, range: Range<usize>) -> String {
        title(input, range)
    }
}

/// `Any-BreakInternal`: inserts a space at each word boundary (ICU's
/// dictionary word breaks) that has a letter or a mark on both sides.
#[derive(Debug)]
struct BreakInternal;

impl CustomTransliterator for BreakInternal {
    fn transliterate(&self, input: &str, range: Range<usize>) -> String {
        let Some(text) = input.get(range.clone()) else {
            return String::new();
        };
        let Ok(segmenter) = WordSegmenter::try_new_dictionary(WordBreakOptions::default()) else {
            return text.to_owned();
        };
        let categories = CodePointMapData::<GeneralCategory>::new();
        let letter_or_mark = |c: Option<char>| {
            c.is_some_and(|c| {
                let category = categories.get(c);
                GeneralCategoryGroup::Letter.contains(category)
                    || GeneralCategoryGroup::Mark.contains(category)
            })
        };
        let mut out = String::with_capacity(text.len() + 8);
        let mut last = range.start;
        for boundary in segmenter.as_borrowed().segment_str(input) {
            if boundary <= range.start || boundary >= range.end {
                continue;
            }
            let before = input.get(..boundary).and_then(|s| s.chars().next_back());
            let after = input.get(boundary..).and_then(|s| s.chars().next());
            if letter_or_mark(before) && letter_or_mark(after) {
                out.push_str(input.get(last..boundary).unwrap_or_default());
                out.push(' ');
                last = boundary;
            }
        }
        out.push_str(input.get(last..range.end).unwrap_or_default());
        out
    }
}
