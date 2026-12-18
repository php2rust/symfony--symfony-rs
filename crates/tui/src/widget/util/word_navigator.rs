//! `Symfony\Component\Tui\Widget\Util\WordNavigator`: grapheme-aware word
//! navigation for text editing.
//!
//! Provides cursor movement logic: skip whitespace, then skip a punctuation
//! run or a word run. Both `InputWidget` and `EditorWidget` delegate to this
//! for within-line word navigation.
//!
//! Upstream: symfony/tui Widget/Util/WordNavigator.php

use crate::ansi::ansi_utils::{is_punctuation, is_whitespace};
use crate::php;

/// Returns the new cursor position after moving one word backward within
/// the given text. The cursor is a byte offset.
///
/// Algorithm: skip trailing whitespace, then skip a punctuation run or a
/// word-character run.
#[must_use]
pub fn skip_word_backward(text: &[u8], cursor: usize) -> usize {
    if cursor == 0 {
        return 0;
    }

    let mut graphemes = php::grapheme_str_split(&text[..cursor.min(text.len())]);
    let mut new_cursor = cursor;

    // Skip trailing whitespace
    while let Some(last) = graphemes.last()
        && is_whitespace(last)
    {
        new_cursor -= last.len();
        graphemes.pop();
    }

    if let Some(&last_grapheme) = graphemes.last() {
        if is_punctuation(last_grapheme) {
            // Skip punctuation run
            while let Some(last) = graphemes.last()
                && is_punctuation(last)
            {
                new_cursor -= last.len();
                graphemes.pop();
            }
        } else {
            // Skip word run
            let cjk = is_cjk(last_grapheme);
            while let Some(last) = graphemes.last()
                && !is_whitespace(last)
                && !is_punctuation(last)
                && cjk == is_cjk(last)
            {
                new_cursor -= last.len();
                graphemes.pop();
            }
        }
    }

    new_cursor
}

/// Returns the new cursor position after moving one word forward within the
/// given text. The cursor is a byte offset.
///
/// Algorithm: skip leading whitespace, then skip a punctuation run or a
/// word-character run.
#[must_use]
pub fn skip_word_forward(text: &[u8], cursor: usize) -> usize {
    if cursor >= text.len() {
        return cursor;
    }

    let graphemes = php::grapheme_str_split(&text[cursor..]);
    let mut new_cursor = cursor;
    let mut rest = graphemes.as_slice();

    // Skip leading whitespace
    while let [first, others @ ..] = rest
        && is_whitespace(first)
    {
        new_cursor += first.len();
        rest = others;
    }

    if let Some(&first_grapheme) = rest.first() {
        let run = if is_punctuation(first_grapheme) {
            // Skip punctuation run
            rest.iter()
                .take_while(|segment| is_punctuation(segment))
                .count()
        } else {
            // Skip word run
            let cjk = is_cjk(first_grapheme);
            rest.iter()
                .take_while(|segment| {
                    !is_whitespace(segment) && !is_punctuation(segment) && cjk == is_cjk(segment)
                })
                .count()
        };
        new_cursor += rest[..run]
            .iter()
            .map(|segment| segment.len())
            .sum::<usize>();
    }

    new_cursor
}

/// A CJK word ends where the text switches to another script.
///
/// For instance, "hello世界" and "API를" both hold two words, as with Unicode
/// word boundaries.
fn is_cjk(grapheme: &[u8]) -> bool {
    php::starts_with_cjk(grapheme)
}
