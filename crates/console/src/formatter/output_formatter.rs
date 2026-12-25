//! Port of Symfony\Component\Console\Formatter\OutputFormatter.php (with
//! OutputFormatterInterface.php and WrappableOutputFormatterInterface.php).
//!
//! The tag pattern `(?<!\\)<(([a-z](?:[^\\<>]++ | \\.)*+) | /([a-z][^<>]*+)?)>`
//! (case-insensitive, bytes) and the inline-style pattern
//! `([^=]+)=([^;]+)(;|$)` are matched by hand.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console Formatter/OutputFormatter.php Formatter/OutputFormatterInterface.php Formatter/WrappableOutputFormatterInterface.php

use std::mem;

use symfony_string::{AbstractString, UnicodeString, php};

use super::output_formatter_style::OutputFormatterStyle;
use super::output_formatter_style_stack::OutputFormatterStyleStack;
use crate::exception::{ConsoleError, Result};
use crate::helper::helper::Helper;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputFormatter {
    decorated: bool,
    /// Names are lowercase, in the order first set.
    styles: Vec<(String, OutputFormatterStyle)>,
    style_stack: OutputFormatterStyleStack,
}

impl Default for OutputFormatter {
    fn default() -> Self {
        Self::new(false, Vec::new())
    }
}

impl OutputFormatter {
    /// `escape($text)`: `<` and `>` escaped, and a trailing backslash.
    pub fn escape(text: &str) -> String {
        Self::escape_trailing_backslash(&text.replace('<', "\\<").replace('>', "\\>"))
    }

    /// `escapeTrailingBackslash($text)`: trailing backslashes become NUL
    /// bytes, which `format()` turns back into backslashes.
    pub fn escape_trailing_backslash(text: &str) -> String {
        if !text.ends_with('\\') {
            return text.to_owned();
        }
        let len = text.len();
        let trimmed = text.trim_end_matches('\\').replace('\0', "");
        let pad = len - trimmed.len();
        format!("{trimmed}{}", "\0".repeat(pad))
    }

    /// `new OutputFormatter($decorated, $styles)`.
    pub fn new(decorated: bool, styles: Vec<(String, OutputFormatterStyle)>) -> Self {
        let mut formatter = Self {
            decorated,
            styles: Vec::new(),
            style_stack: OutputFormatterStyleStack::default(),
        };
        let builtin = [
            ("error", Some("white"), Some("red")),
            ("info", Some("green"), None),
            ("comment", Some("yellow"), None),
            ("question", Some("black"), Some("cyan")),
        ];
        for (name, fg, bg) in builtin {
            if let Ok(style) = OutputFormatterStyle::new(fg, bg, &[]) {
                formatter.set_style(name, style);
            }
        }
        for (name, style) in styles {
            formatter.set_style(&name, style);
        }
        formatter
    }

    pub fn set_decorated(&mut self, decorated: bool) {
        self.decorated = decorated;
    }

    pub fn is_decorated(&self) -> bool {
        self.decorated
    }

    pub fn set_style(&mut self, name: &str, style: OutputFormatterStyle) {
        let name = name.to_lowercase();
        match self.styles.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = style,
            None => self.styles.push((name, style)),
        }
    }

    pub fn has_style(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        self.styles.iter().any(|(n, _)| *n == name)
    }

    pub fn get_style(&mut self, name: &str) -> Result<&mut OutputFormatterStyle> {
        let lower = name.to_lowercase();
        self.styles
            .iter_mut()
            .find(|(n, _)| *n == lower)
            .map(|(_, s)| s)
            .ok_or_else(|| ConsoleError::InvalidArgument(format!("Undefined style: \"{name}\".")))
    }

    pub fn get_style_stack(&mut self) -> &mut OutputFormatterStyleStack {
        &mut self.style_stack
    }

    /// `format($message)`.
    pub fn format(&mut self, message: Option<&str>) -> Result<String> {
        self.format_and_wrap(message, 0)
    }

    /// `formatAndWrap($message, $width)`.
    pub fn format_and_wrap(&mut self, message: Option<&str>, width: usize) -> Result<String> {
        let Some(message) = message else {
            return Ok(String::new());
        };
        let bytes = message.as_bytes();
        let mut offset = 0;
        let mut output = String::new();
        let mut line = Line::default();
        for tag in find_tags(bytes) {
            output.push_str(&self.apply_current_style(
                &message[offset..tag.start],
                width,
                &mut line,
            ));
            offset = tag.end;
            let whole = &message[tag.start..tag.end];
            let name = &message[tag.name.0..tag.name.1];
            if !tag.open && name.is_empty() {
                // </>
                self.style_stack.pop(None)?;
            } else {
                match self.create_style_from_string(name)? {
                    None => output.push_str(&self.apply_current_style(whole, width, &mut line)),
                    Some(style) if tag.open => self.style_stack.push(style),
                    Some(style) => {
                        self.style_stack.pop(Some(&style))?;
                    }
                }
            }
        }
        output.push_str(&self.apply_current_style(&message[offset..], width, &mut line));

        if line.line_break {
            output.push('\n');
        }

        if width != 0 && output.contains('\r') {
            // keep "\r\n" line breaks together when ANSI codes end the line
            output = keep_line_breaks_together(&output);
        }

        Ok(output.replace('\0', "\\"))
    }

    /// `createStyleFromString($string)`: a defined style, or
    /// an inline style; `None` when it is neither. An invalid color or
    /// option throws.
    fn create_style_from_string(&self, string: &str) -> Result<Option<OutputFormatterStyle>> {
        let lower = string.to_lowercase();
        if let Some((_, style)) = self.styles.iter().find(|(n, _)| *n == lower) {
            return Ok(Some(style.clone()));
        }
        let matches = inline_style_matches(string);
        if matches.is_empty() {
            return Ok(None);
        }
        let mut style = OutputFormatterStyle::empty();
        for (key, value) in matches {
            match key.to_lowercase().as_str() {
                "fg" => style.set_foreground(Some(&value.to_lowercase()))?,
                "bg" => style.set_background(Some(&value.to_lowercase()))?,
                "href" => style.set_href(&value.replace("\\<", "<").replace("\\>", ">")),
                "options" => {
                    for option in value
                        .to_lowercase()
                        .split([',', ';'])
                        .filter(|o| !o.is_empty())
                    {
                        style.set_option(option)?;
                    }
                }
                _ => return Ok(None),
            }
        }
        Ok(Some(style))
    }

    /// The current style on a text, when the output is decorated.
    fn apply(&self, text: &str) -> String {
        if self.decorated {
            self.style_stack.get_current().apply(text)
        } else {
            text.to_owned()
        }
    }

    /// `applyCurrentStyle($text, $width, &$currentLineLength, &$lineBreak)`.
    fn apply_current_style(&self, text: &str, width: usize, line: &mut Line) -> String {
        if text.is_empty() {
            return String::new();
        }

        let mut text = text.replace("\\<", "<").replace("\\>", ">");
        let mut visible_text = remove_ansi(&text);
        if width == 0 || visible_text.is_empty() {
            return self.apply(&text);
        }

        let mut prefix = String::new();

        if line.length >= width {
            // the current line is full: drop the whitespace that follows and break the line before the next character
            text = trim_start_but_ansi(&text);
            visible_text = visible_text.trim_start_matches(BLANKS).to_owned();

            // whitespace at the end of the message still breaks the line
            line.line_break = visible_text.is_empty();
            if line.line_break {
                return if text.is_empty() {
                    text
                } else {
                    self.apply(&text)
                };
            }

            if !visible_text.starts_with('\n') {
                prefix.push('\n');
            }

            line.length = 0;
        }

        let trailing_newlines = &visible_text[visible_text.trim_end_matches(['\r', '\n']).len()..];

        if line.length != 0 {
            (prefix, text) = fill_line(&text, width - line.length);
        }

        let mut text = trim_end_but_ansi(&format!("{prefix}{}", add_line_breaks(&text, width)));
        text.push_str(trailing_newlines);

        let lines: Vec<&str> = text.split('\n').collect();

        for (i, content) in lines.iter().enumerate() {
            let length = match widths(content).iter().sum() {
                0 => Helper::length(&remove_ansi(content)),
                length => length,
            };
            line.length = if i == 0 { line.length + length } else { length };
        }

        lines
            .iter()
            .map(|line| self.apply(line))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// `" \t\r\0\x0B"`.
const BLANKS: [char; 5] = [' ', '\t', '\r', '\0', '\x0B'];

/// The line that `formatAndWrap()` writes to.
#[derive(Debug, Default)]
struct Line {
    /// `$currentLineLength`.
    length: usize,
    /// `$lineBreak`: whether the message ended with whitespace after a full
    /// line.
    line_break: bool,
}

/// A piece of a text, as `ANSI_PATTERN` splits it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part<'t> {
    Text(&'t str),
    Ansi(&'t str),
}

/// The end of the match of `ANSI_PATTERN`,
/// `\x1B(?:\[[0-9;:]*m|\]8;[^;]*;[^\x1B]*\x1B\\)`, at the start of the text.
fn ansi_length(text: &str) -> Option<usize> {
    if let Some(rest) = text.strip_prefix("\x1b[") {
        let end = rest.find(|c: char| !matches!(c, '0'..='9' | ';' | ':'))?;
        return rest[end..].starts_with('m').then_some(2 + end + 1);
    }
    let (_, url) = text.strip_prefix("\x1b]8;")?.split_once(';')?;
    let after = &url[url.find('\x1b')?..];
    let after = after.strip_prefix("\x1b\\")?;
    Some(text.len() - after.len())
}

/// `preg_split('/('.ANSI_PATTERN.')/', $text, -1, PREG_SPLIT_DELIM_CAPTURE |
/// PREG_SPLIT_NO_EMPTY)`.
fn split_ansi(text: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while let Some(escape) = text[at..].find('\x1b').map(|p| at + p) {
        let Some(length) = ansi_length(&text[escape..]) else {
            at = escape + 1;
            continue;
        };
        if start < escape {
            parts.push(Part::Text(&text[start..escape]));
        }
        at = escape + length;
        start = at;
        parts.push(Part::Ansi(&text[escape..at]));
    }
    if start < text.len() {
        parts.push(Part::Text(&text[start..]));
    }
    parts
}

/// `preg_replace(self::ANSI_REGEX, '', $text)`.
fn remove_ansi(text: &str) -> String {
    split_ansi(text)
        .into_iter()
        .map(|part| match part {
            Part::Text(text) => text,
            Part::Ansi(_) => "",
        })
        .collect()
}

/// `ltrim($text, " \t\r\0\x0B")`, which looks through the ANSI codes and
/// keeps them.
fn trim_start_but_ansi(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut trimmed = false;
    for part in split_ansi(text) {
        match part {
            Part::Text(text) if !trimmed => {
                let text = text.trim_start_matches(BLANKS);
                trimmed = !text.is_empty();
                result.push_str(text);
            }
            Part::Text(text) | Part::Ansi(text) => result.push_str(text),
        }
    }
    result
}

/// `rtrim($text, "\r\n")`, which looks through the ANSI codes and keeps
/// them.
fn trim_end_but_ansi(text: &str) -> String {
    let mut parts = split_ansi(text);
    for part in parts.iter_mut().rev() {
        if let Part::Text(text) = part {
            *text = text.trim_end_matches(['\r', '\n']);
            if !text.is_empty() {
                break;
            }
        }
    }
    parts
        .into_iter()
        .map(|part| match part {
            Part::Text(text) | Part::Ansi(text) => text,
        })
        .collect()
}

/// `preg_replace('/\r((?:'.ANSI_PATTERN.')++)(?=\n|$)/', "\$1\r", $output)`.
fn keep_line_breaks_together(output: &str) -> String {
    let mut result = String::with_capacity(output.len());
    let mut rest = output;
    while let Some(at) = rest.find('\r') {
        result.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let mut end = 0;
        while let Some(length) = ansi_length(&rest[end..]) {
            end += length;
        }
        if end != 0 && (end == rest.len() || rest[end..].starts_with('\n')) {
            result.push_str(&rest[..end]);
            rest = &rest[end..];
        }
        result.push('\r');
    }
    result.push_str(rest);
    result
}

/// The end of the current line, which has `room` columns left, with its
/// line break, and the text after it.
fn fill_line(text: &str, room: usize) -> (String, String) {
    let (mut first, rest) = match text.split_once('\n') {
        Some((first, rest)) => (first, Some(rest)),
        None => (text, None),
    };
    let eol = match first.strip_suffix('\r') {
        Some(line) if rest.is_some() => {
            first = line;
            "\r\n"
        }
        _ => "\n",
    };
    let widths = widths(first);
    let fits = if widths.is_empty() {
        room
    } else {
        let mut columns = 0;
        widths
            .iter()
            .take_while(|&&width| {
                columns += width;
                columns <= room
            })
            .count()
    };
    let (mut prefix, mut text) = if fits == 0 {
        (String::new(), first.to_owned())
    } else {
        (substr(first, 0, Some(fits)), substr(first, fits, None))
    };

    if let Some(rest) = rest {
        // $prefix may contain the full first line in which the \n is already a part of $prefix.
        if text.is_empty() {
            prefix.push_str(eol);
        } else {
            prefix.push('\n');
            text.push_str(eol);
        }
        text.push_str(rest);
    } else {
        prefix.push('\n');
    }

    (prefix, text)
}

/// `addLineBreaks($text, $width)`.
fn add_line_breaks(text: &str, width: usize) -> String {
    let widths = widths(text);

    if widths.is_empty() && !text.contains('\x1b') && !text.contains("\r\n") {
        return UnicodeString::new(text)
            .wordwrap(i64::try_from(width).unwrap_or(i64::MAX), "\n", true)
            .map_or_else(|_| text.to_owned(), UnicodeString::into_string);
    }

    let mut chars = Vec::new();
    let mut mask = Vec::new();
    let mut pending = String::new();
    for token in tokens(text) {
        match token {
            Token::Ansi(code) => pending.push_str(code),
            Token::Char(char) => {
                mask.push(match char.as_str() {
                    "\n" | "\r\n" => b'#',
                    " " => b' ',
                    _ => b'?',
                });
                chars.push((mem::take(&mut pending), char));
            }
        }
    }

    if chars.is_empty() {
        return pending;
    }

    let end = mask.iter().rposition(|&c| c != b'#').map_or(0, |p| p + 1);
    let mut wrapped = if widths.is_empty() {
        php::wordwrap(&mask[..end], width, b'#', true)
    } else {
        wordwrap(&mask[..end], width, &widths)
    };
    wrapped.extend_from_slice(&mask[end..]);

    let mut result = String::with_capacity(text.len() + wrapped.len() - mask.len());
    let mut chars = chars.into_iter().peekable();
    for char in wrapped {
        if char == b'#' {
            match chars.next_if(|(_, char)| matches!(char.as_str(), "\n" | "\r\n" | " ")) {
                Some((codes, char)) => {
                    result.push_str(&codes);
                    result.push_str(if char == " " { "\n" } else { &char });
                }
                None => result.push('\n'),
            }
        } else if let Some((codes, char)) = chars.next() {
            result.push_str(&codes);
            result.push_str(&char);
        }
    }

    result + &pending
}

/// `substr($text, $from, $length)`: by graphemes, without counting the ANSI
/// codes.
fn substr(text: &str, from: usize, length: Option<usize>) -> String {
    let to = length.map(|length| from + length);
    let mut result = String::new();
    let mut position = 0;
    for token in tokens(text) {
        match token {
            Token::Ansi(code) => {
                if (from == 0 || position > from) && to.is_none_or(|to| position <= to) {
                    result.push_str(code);
                }
            }
            Token::Char(char) => {
                if position >= from && to.is_none_or(|to| position < to) {
                    result.push_str(&char);
                }
                position += 1;
            }
        }
    }
    result
}

/// What `getTokens()` yields.
enum Token<'t> {
    Ansi(&'t str),
    Char(String),
}

/// `getTokens($text)`: the ANSI codes and the graphemes.
fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    for part in split_ansi(text) {
        match part {
            Part::Ansi(code) => tokens.push(Token::Ansi(code)),
            Part::Text(text) => tokens.extend(
                UnicodeString::new(text)
                    .chunk(1)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|char| Token::Char(char.into_string())),
            ),
        }
    }
    tokens
}

/// `getWidths($text)`: the number of columns of each visible character, or
/// nothing when none uses more than one column.
fn widths(text: &str) -> Vec<usize> {
    if !text.chars().any(|c| c > '\u{10FF}') {
        return Vec::new();
    }

    let widths: Vec<usize> = tokens(text)
        .iter()
        .filter_map(|token| match token {
            Token::Ansi(_) => None,
            Token::Char(char) if char.len() > 2 => Some(Helper::width(char)),
            Token::Char(_) => Some(1),
        })
        .collect();

    if widths.iter().any(|&width| width > 1) {
        widths
    } else {
        Vec::new()
    }
}

/// `wordwrap($mask, $width, $widths)`: wraps a mask like PHP's `wordwrap()`
/// does when cutting long words, but using the number of columns of each
/// character.
fn wordwrap(mask: &[u8], width: usize, widths: &[usize]) -> Vec<u8> {
    let mut result = Vec::with_capacity(mask.len());
    let (mut start, mut last_space, mut line_width) = (0, 0, 0);

    for (i, &char) in mask.iter().enumerate() {
        if char == b'#' {
            result.extend_from_slice(&mask[start..=i]);
            start = i + 1;
            last_space = start;
            line_width = 0;

            continue;
        }

        if char == b' ' {
            if line_width >= width {
                result.extend_from_slice(&mask[start..i]);
                result.push(b'#');
                start = i + 1;
                line_width = 0;
            } else {
                line_width += 1;
            }
            last_space = i;

            continue;
        }

        if line_width + widths[i] > width && start < last_space {
            result.extend_from_slice(&mask[start..last_space]);
            result.push(b'#');
            last_space += 1;
            start = last_space;
            line_width = widths[start..i].iter().sum();
        }

        // cut long words, and also before a wide character that still doesn't fit after breaking at the last space
        if line_width != 0 && line_width + widths[i] > width {
            result.extend_from_slice(&mask[start..i]);
            result.push(b'#');
            start = i;
            last_space = i;
            line_width = 0;
        }

        line_width += widths[i];
    }

    result.extend_from_slice(&mask[start..]);
    result
}

/// The style tags of a text, with their `<` and `>`.
pub(crate) fn tags(text: &str) -> Vec<&str> {
    find_tags(text.as_bytes())
        .iter()
        .map(|tag| &text[tag.start..tag.end])
        .collect()
}

struct Tag {
    start: usize,
    end: usize,
    open: bool,
    /// The name's byte range: group 2 for an opening tag, group 3 (maybe
    /// empty) for a closing one.
    name: (usize, usize),
}

/// `preg_match_all("#(?<!\\\\)<(($openTagRegex) | /($closeTagRegex)?)>#ix")`.
fn find_tags(b: &[u8]) -> Vec<Tag> {
    let mut tags = Vec::new();
    let mut at = 0;
    while at < b.len() {
        if b[at] != b'<' || (at > 0 && b[at - 1] == b'\\') {
            at += 1;
            continue;
        }
        let tag = if b.get(at + 1) == Some(&b'/') {
            close_tag(b, at)
        } else {
            open_tag(b, at)
        };
        match tag {
            Some(tag) => {
                at = tag.end;
                tags.push(tag);
            }
            None => at += 1,
        }
    }
    tags
}

/// `[a-z](?:[^\\<>]*+ | \\.)*` then `>`.
fn open_tag(b: &[u8], at: usize) -> Option<Tag> {
    let first = at + 1;
    if !b.get(first)?.is_ascii_alphabetic() {
        return None;
    }
    let mut k = first + 1;
    loop {
        match b.get(k) {
            Some(b'>') => {
                return Some(Tag {
                    start: at,
                    end: k + 1,
                    open: true,
                    name: (first, k),
                });
            }
            Some(b'<') | None => return None,
            Some(b'\\') => match b.get(k + 1) {
                Some(b'\n') | None => return None,
                Some(_) => k += 2,
            },
            Some(_) => k += 1,
        }
    }
}

/// `/([a-z][^<>]*+)?` then `>`.
fn close_tag(b: &[u8], at: usize) -> Option<Tag> {
    let first = at + 2;
    if b.get(first) == Some(&b'>') {
        return Some(Tag {
            start: at,
            end: first + 1,
            open: false,
            name: (first, first),
        });
    }
    if !b.get(first)?.is_ascii_alphabetic() {
        return None;
    }
    let end = first
        + b[first..]
            .iter()
            .take_while(|c| !matches!(c, b'<' | b'>'))
            .count();
    (b.get(end) == Some(&b'>')).then_some(Tag {
        start: at,
        end: end + 1,
        open: false,
        name: (first, end),
    })
}

/// `preg_match_all('/([^=]+)=([^;]+)(;|$)/', $string, PREG_SET_ORDER)`:
/// key and value of each match.
fn inline_style_matches(s: &str) -> Vec<(String, String)> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        // [^=]+ cannot pass an '=', so the key runs to the next '='.
        let Some(eq) = b[at..].iter().position(|&c| c == b'=').map(|p| at + p) else {
            break;
        };
        if eq == at {
            at += 1;
            continue;
        }
        // [^;]+ runs to the next ';' or the end; then ';' or $ must follow.
        let value_end = eq + 1 + b[eq + 1..].iter().take_while(|&&c| c != b';').count();
        if value_end == eq + 1 {
            // An empty value: retry from the next position.
            at += 1;
            continue;
        }
        out.push((s[at..eq].to_owned(), s[eq + 1..value_end].to_owned()));
        at = if value_end < b.len() {
            value_end + 1
        } else {
            value_end
        };
    }
    out
}
