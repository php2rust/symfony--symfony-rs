//! Port of Symfony\Component\Console\Helper\OutputWrapper.php: wraps
//! text to a width without cutting style tags (or, by default, URLs).
//!
//! Upstream's pattern is written here for fancy-regex (PLAN.md decision 5:
//! it needs atomic groups and lookbehinds), with the same flags: `i`, `m`
//! and `u` (text is UTF-8 here, so the branch for malformed text never
//! applies). The `DEFINE`d patterns are written in place of the
//! calls, as fancy-regex does with a call, and `\X` is the list of the
//! text's own grapheme clusters. `preg_replace()`'s scan is reproduced:
//! after an empty match the scan moves on by one character, and the pattern
//! can only match empty at the end of the text. Checked against recorded
//! `wrap()` calls (`tests/data/builtins.json`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Helper/OutputWrapper.php

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use fancy_regex::Regex;
use unicode_segmentation::UnicodeSegmentation;

use super::helper::Helper;
use crate::exception::{ConsoleError, Result};

/// `TAG_OPEN_REGEX_SEGMENT` and `TAG_CLOSE_REGEX_SEGMENT`. An escaped "<"
/// never starts a tag, as in `OutputFormatter`.
const TAG_PATTERN: &str = r"(?i)(?<!\\)<(?:(?:[a-z](?:[^\\<>]++|\\.)*+)|/(?:[a-z][^<>]*+)?)>";
const URL_PATTERN: &str = r"https?://\S+";
const WIDE_CHAR_FILLER: char = '\u{FDD0}';

/// `OutputWrapper`.
#[derive(Debug, Default, Clone, Copy)]
pub struct OutputWrapper {
    allow_cut_urls: bool,
}

thread_local! {
    static PATTERNS: RefCell<HashMap<String, Regex>> = RefCell::new(HashMap::new());
}

/// The compiled pattern, kept for the next call.
fn regex(pattern: &str) -> Result<Regex> {
    if let Some(regex) = PATTERNS.with_borrow(|patterns| patterns.get(pattern).cloned()) {
        return Ok(regex);
    }
    let regex = Regex::new(pattern)
        .map_err(|e| ConsoleError::Logic(format!("OutputWrapper pattern: {e}")))?;
    PATTERNS.with_borrow_mut(|patterns| patterns.insert(pattern.to_owned(), regex.clone()));
    Ok(regex)
}

fn is_match(pattern: &str, text: &str) -> Result<bool> {
    regex(pattern)?
        .is_match(text)
        .map_err(|e| ConsoleError::Runtime(format!("OutputWrapper: {e}")))
}

/// Each tag of a text folded to one private-use character that the text
/// does not have, so that the row pattern repeats a small group.
struct Tags<'t> {
    marker: char,
    tags: Vec<&'t str>,
}

impl<'t> Tags<'t> {
    fn fold(text: &'t str) -> Result<(Self, Cow<'t, str>)> {
        let marker = ('\u{F0000}'..='\u{FFFFD}')
            .find(|marker| !text.contains(*marker))
            .unwrap_or('\u{F0000}');
        let mut this = Self {
            marker,
            tags: Vec::new(),
        };
        if !text.contains('<') {
            return Ok((this, Cow::Borrowed(text)));
        }
        let mut folded = String::with_capacity(text.len());
        let mut copied = 0;
        for tag in regex(TAG_PATTERN)?.find_iter(text) {
            let tag = tag.map_err(|e| ConsoleError::Runtime(format!("OutputWrapper: {e}")))?;
            folded.push_str(&text[copied..tag.start()]);
            folded.push(marker);
            this.tags.push(tag.as_str());
            copied = tag.end();
        }
        folded.push_str(&text[copied..]);
        Ok((this, Cow::Owned(folded)))
    }

    /// The tags put back.
    fn unfold(&self, output: String) -> String {
        if self.tags.is_empty() {
            return output;
        }
        let mut parts = output.split(self.marker);
        let mut unfolded = parts.next().unwrap_or_default().to_owned();
        for (part, tag) in parts.zip(&self.tags) {
            unfolded.push_str(tag);
            unfolded.push_str(part);
        }
        unfolded
    }
}

/// The graphemes of a text that need care.
#[derive(Default)]
struct Graphemes<'t> {
    /// `$wideChars`: how many fillers each wide grapheme gets.
    fillers: BTreeMap<&'t str, usize>,
    /// The graphemes of more than one character (`$hasClusters`).
    clusters: BTreeSet<&'t str>,
}

impl<'t> Graphemes<'t> {
    fn new(text: &'t str, width: i64) -> Result<Self> {
        let mut this = Self::default();
        if text.is_ascii() {
            return Ok(this);
        }
        let can_pad = !text.contains(WIDE_CHAR_FILLER);
        let distinct: BTreeSet<&str> = text.graphemes(true).filter(|g| g.len() > 1).collect();
        for grapheme in distinct {
            if grapheme.starts_with(|c: char| c.is_ascii()) && !is_match(r"\A.\p{M}", grapheme)? {
                continue;
            }
            if grapheme.chars().nth(1).is_some() {
                this.clusters.insert(grapheme);
            }
            let columns = Helper::width(grapheme).min(usize::try_from(width).unwrap_or(0));
            if can_pad && columns > 1 {
                this.fillers.insert(grapheme, columns - 1);
            }
        }
        Ok(this)
    }

    /// `strtr($text, $wideChars)`.
    fn pad(&self, text: &'t str) -> Cow<'t, str> {
        if self.fillers.is_empty() {
            return Cow::Borrowed(text);
        }
        let mut padded = String::with_capacity(text.len() * 2);
        for grapheme in text.graphemes(true) {
            padded.push_str(grapheme);
            if let Some(&count) = self.fillers.get(grapheme) {
                padded.extend(std::iter::repeat_n(WIDE_CHAR_FILLER, count));
            }
        }
        Cow::Owned(padded)
    }

    /// `(?:\r|(?!\n)\X)` for this text, or `.` without clusters.
    fn char_pattern(&self) -> String {
        if self.clusters.is_empty() {
            return ".".to_owned();
        }
        // the longest first, as `\X` takes all of a cluster
        let mut clusters: Vec<&str> = self.clusters.iter().copied().collect();
        clusters.sort_by_key(|cluster| std::cmp::Reverse(cluster.len()));
        let clusters: Vec<_> = clusters.into_iter().map(fancy_regex::escape).collect();
        format!("(?:{}|.)", clusters.join("|"))
    }
}

impl OutputWrapper {
    /// `new OutputWrapper($allowCutUrls)`.
    pub fn new(allow_cut_urls: bool) -> Self {
        Self { allow_cut_urls }
    }

    /// The pattern of a row for a text (with its fillers).
    fn pattern(
        self,
        text: &str,
        width: i64,
        graphemes: &Graphemes<'_>,
        tags: &Tags<'_>,
    ) -> Result<String> {
        let has_tags = !tags.tags.is_empty();
        let tag = tags.marker;
        let has_escapes = text.contains("\\<") || text.contains("\\>");
        let has_urls = !self.allow_cut_urls && is_match(&format!("(?i){URL_PATTERN}"), text)?;
        // the limits of PCRE, which change the result
        let mut width = width.min(
            if has_tags || has_escapes || has_urls || !graphemes.clusters.is_empty() {
                900
            } else {
                65535
            },
        );
        if width > 900 {
            // no row has more characters than the text: a smaller pattern does the same
            let length = i64::try_from(text.chars().count()).unwrap_or(i64::MAX);
            width = width.min(length.max(900));
        }
        // with a negative width PCRE reads the quantifier as literal text
        let limit = |min: u8| {
            if width < 0 {
                format!(r"\{{{min},{width}\}}")
            } else {
                format!("{{{min},{width}}}")
            }
        };
        let (rows, word_start) = (limit(1), limit(0));

        // an escaped "<" or ">" prints one character, so the backslash and the escaped character take one column together
        // a line never ends between the two, or the next line would start with a tag delimiter
        let mut char = graphemes.char_pattern();
        if has_escapes || !graphemes.clusters.is_empty() {
            char = format!(r"(?>\\[<>]|{char})");
        }
        let char_pattern = if has_urls {
            format!("(?!{URL_PATTERN}){char}")
        } else {
            char.clone()
        };
        let (mut row, mut cut) = if has_tags {
            // tags print nothing, so they take no column and stay with the characters next to them
            (
                format!("(?:(?:{tag}*+{char}){rows}{tag}*+|{tag}++)"),
                format!("(?:(?:{tag}*+{char_pattern}){rows}|{tag}++)"),
            )
        } else {
            (format!("{char}{rows}"), format!("(?:{char_pattern}){rows}"))
        };
        // a URL longer than the width gets a line of its own, together with the start of its word when that fits
        let url = if has_urls {
            format!(r"|{tag}*+[^\s<{tag}]{word_start}?{tag}*+{URL_PATTERN}[^\S\r\n]?")
        } else {
            String::new()
        };
        if !graphemes.fillers.is_empty() {
            for pattern in [&mut row, &mut cut] {
                pattern.push_str("(?!");
                pattern.push(WIDE_CHAR_FILLER);
                pattern.push(')');
            }
        }
        if text.contains("\r\n") {
            // a line never ends between the "\r" and the "\n" of a line break, or the "\r" would stay at the end of the line
            for pattern in [&mut row, &mut cut] {
                pattern.push_str(r"(?!(?<=\r)\n)");
            }
        }
        Ok(format!(
            r"(?im)(?:((?>(?:{row})(?:(?<=[^\S\r\n])[^\S\r\n]?|(?=\r?\n)|$|[^\S\r\n])){url}|(?:{cut}))(?:\r?\n)?|(?:\r?\n|$))"
        ))
    }

    /// `wrap($text, $width, $break)`.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "mirrors the upstream PHP instance method"
    )]
    pub fn wrap(&self, text: &str, width: i64, break_: &str) -> Result<String> {
        if width == 0 {
            return Ok(text.to_owned());
        }
        // a grapheme wider than one column gets one filler per extra column, up to the line width: the pattern counts each column, a line can't end before a filler, and a grapheme always fits on a line
        let graphemes = Graphemes::new(text, width)?;
        let padded = graphemes.pad(text);
        let (tags, text) = Tags::fold(&padded)?;
        let text = &*text;
        let regex = regex(&self.pattern(text, width, &graphemes, &tags)?)?;

        // preg_replace($pattern, "\\1\n", $text)
        let mut output = String::with_capacity(text.len() + text.len() / 8);
        let mut copied = 0;
        let mut at = 0;
        while at <= text.len() {
            let Some(captures) = regex
                .captures_from_pos(text, at)
                .map_err(|e| ConsoleError::Runtime(format!("OutputWrapper: {e}")))?
            else {
                break;
            };
            let Some(whole) = captures.get(0) else {
                break;
            };
            output.push_str(&text[copied..whole.start()]);
            if let Some(group) = captures.get(1) {
                output.push_str(group.as_str());
            }
            output.push('\n');
            copied = whole.end();
            if whole.end() > whole.start() {
                at = whole.end();
            } else {
                // an empty match: PCRE retries a non-empty match here,
                // which this pattern cannot make, then moves on
                match text[whole.end()..].chars().next() {
                    Some(c) => at = whole.end() + c.len_utf8(),
                    None => break,
                }
            }
        }
        output.push_str(&text[copied..]);

        let mut output = tags.unfold(output.trim_end_matches('\n').to_owned());
        if !graphemes.fillers.is_empty() {
            output = output.replace(WIDE_CHAR_FILLER, "");
        }

        // strtr($output, [" \n" => $break, "\n" => $break])
        Ok(output.replace(" \n", "\n").replace('\n', break_))
    }
}
