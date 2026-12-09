//! Port of Symfony\Component\AssetMapper\Compiler\Parser\JavascriptSequenceParser.php:
//! tells, for a position in JavaScript source, whether it is in code, a
//! comment or a string. It reads forward only, from one position to the
//! next.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/asset-mapper Compiler/Parser/JavascriptSequenceParser.php

use crate::exception::{Class, Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Default,
    Comment,
    String,
}

/// `final class JavascriptSequenceParser`.
#[derive(Debug, Clone)]
pub struct JavascriptSequenceParser<'a> {
    content: &'a [u8],
    cursor: usize,
    content_end: usize,
    current_sequence_type: State,
    current_sequence_end: Option<usize>,
}

fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| at + from)
}

/// The next of `/*`, `//`, `"`, `'` and `` ` `` at or after `from`:
/// upstream's `COMMENT_SEPARATORS` pattern, alternatives in that order.
fn next_separator(content: &[u8], from: usize) -> Option<(usize, &'static [u8])> {
    let mut at = from;
    while at < content.len() {
        let rest = &content[at..];
        for separator in [b"/*".as_slice(), b"//", b"\"", b"'", b"`"] {
            if rest.starts_with(separator) {
                return Some((at, separator));
            }
        }
        at += 1;
    }
    None
}

impl<'a> JavascriptSequenceParser<'a> {
    /// `new JavascriptSequenceParser($content)`.
    pub fn new(content: &'a [u8]) -> Self {
        Self {
            content,
            cursor: 0,
            content_end: content.len(),
            current_sequence_type: State::Default,
            current_sequence_end: None,
        }
    }

    /// `isString()`.
    pub fn is_string(&self) -> bool {
        self.current_sequence_type == State::String
    }

    /// `isExecutable()`: in code.
    pub fn is_executable(&self) -> bool {
        self.current_sequence_type == State::Default
    }

    /// `isComment()`.
    pub fn is_comment(&self) -> bool {
        self.current_sequence_type == State::Comment
    }

    /// `parseUntil($position)`.
    pub fn parse_until(&mut self, position: usize) -> Result<()> {
        if position > self.content_end {
            return Err(Error::new(
                Class::PhpRuntime,
                "Cannot parse beyond the end of the content.",
            ));
        }
        if position < self.cursor {
            return Err(Error::new(Class::PhpRuntime, "Cannot parse backwards."));
        }

        while self.cursor <= position {
            // the current sequence
            if let Some(end) = self.current_sequence_end {
                if end > position {
                    self.cursor = position;
                    return Ok(());
                }
                self.cursor = end;
                self.set_sequence(State::Default, None);
            }

            let Some((match_pos, match_char)) = next_separator(self.content, self.cursor) else {
                self.ends_with_sequence(State::Default, position);
                return Ok(());
            };

            if match_pos > position {
                self.set_sequence(State::Default, Some(match_pos - 1));
                self.cursor = position;
                return Ok(());
            }

            // multi-line comment
            if match_char == b"/*" {
                let Some(end_pos) = find(self.content, b"*/", match_pos + 2) else {
                    self.ends_with_sequence(State::Comment, position);
                    return Ok(());
                };
                self.cursor = (end_pos + 2).min(position);
                self.set_sequence(State::Comment, Some(end_pos + 2));
                continue;
            }

            // single-line comment
            if match_char == b"//" {
                let Some(end_pos) = find(self.content, b"\n", match_pos + 2) else {
                    self.ends_with_sequence(State::Comment, position);
                    return Ok(());
                };
                self.cursor = (end_pos + 1).min(position);
                self.set_sequence(State::Comment, Some(end_pos + 1));
                continue;
            }

            // a string: up to the next quote not escaped by an odd number
            // of backslashes
            let mut search = match_pos + 1;
            let found = loop {
                let Some(at) = find(self.content, match_char, search) else {
                    break None;
                };
                let backslashes = self.content[..at]
                    .iter()
                    .rev()
                    .take_while(|&&c| c == b'\\')
                    .count();
                if backslashes % 2 == 0 {
                    break Some(at);
                }
                search = at + 1;
            };
            let Some(end_pos) = found else {
                self.ends_with_sequence(State::String, position);
                return Ok(());
            };
            self.cursor = (end_pos + 1).min(position);
            self.set_sequence(State::String, Some(end_pos + 1));
        }
        Ok(())
    }

    fn ends_with_sequence(&mut self, sequence: State, cursor: usize) {
        self.cursor = cursor;
        self.current_sequence_type = sequence;
        self.current_sequence_end = Some(self.content_end);
    }

    fn set_sequence(&mut self, sequence: State, end: Option<usize>) {
        self.current_sequence_type = sequence;
        self.current_sequence_end = end;
    }
}
