//! `JsonPathUtils`: reduces a stream to the smallest part a query needs,
//! and the string helpers of the tokenizer and the crawler.
//!
//! Upstream: symfony/json-path JsonPathUtils.php

use php2rs_compatibility_tools::value::Value;
use symfony_json_streamer::read::splitter::{self, Boundary};
use symfony_json_streamer::stream::Stream;

use crate::exception::{Error, Result};
use crate::php::{pcre, preg_match, trim};
use crate::tokenizer::{JsonPathToken, TokenType};

/// Reducing the stream by one more token scans again what is left of it.
const MAX_REDUCED_TOKENS: usize = 16;

/// What [`find_smallest_deserializable_string_and_path`] gives: the JSON
/// and the tokens left to apply to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reduced {
    /// `['json']`.
    pub json: Vec<u8>,
    /// `['tokens']`.
    pub tokens: Vec<JsonPathToken>,
}

/// `findSmallestDeserializableStringAndPath($tokens, $json)`: the
/// smallest deserializable JSON string from a list of tokens that doesn't
/// need any processing.
///
/// # Errors
///
/// What the splitter throws for an invalid document
/// (`UnexpectedValueException`).
pub fn find_smallest_deserializable_string_and_path(
    tokens: &[JsonPathToken],
    json: &Stream,
) -> std::result::Result<Reduced, symfony_json_streamer::Error> {
    let mut current_offset = 0;
    let mut current_length = None;
    let mut remaining_tokens = tokens.to_vec();
    json.rewind();

    for token in tokens.iter().take(MAX_REDUCED_TOKENS) {
        let mut boundary = None;

        if token.r#type == TokenType::Name && token.value != "*" {
            if let Some(bounds) = splitter::split_dict(json, current_offset, current_length, None)?
            {
                for bound in bounds {
                    let (key, Boundary { offset, length, .. }) = bound?;
                    if matches!(&key, Value::String(key) if key.as_bytes() == token.value.as_bytes())
                    {
                        // JsonStreamer < 8.2 also splits a list as a dict, with values that start at the beginning of the stream
                        if current_offset < offset {
                            boundary = Some((offset, length));
                        }
                        break;
                    }
                }
            }
        } else if token.r#type == TokenType::Bracket
            && preg_match(pcre!("/^\\d+$/"), &token.value)
            && let Some(bounds) = splitter::split_list(json, current_offset, current_length, None)?
        {
            for bound in bounds {
                let (key, Boundary { offset, length, .. }) = bound?;
                if matches!(key, Value::Int(index) if index.to_string() == token.value) {
                    boundary = Some((offset, length));
                    break;
                }
            }
        }

        // in case of a recursive descent or a filter, we can't reduce the JSON string;
        // the key given in the path may not be found by the splitter, or there may be no remaining token to shift
        let Some((offset, length)) = boundary else {
            break;
        };
        if remaining_tokens.len() <= 1 {
            break;
        }

        // boundaries for the current token are found, we can remove it from the list
        // and substring the JSON string later
        current_offset = offset;
        current_length = Some(length);
        remaining_tokens.remove(0);
    }

    Ok(Reduced {
        json: json
            .get_contents(current_length, Some(current_offset))
            .unwrap_or_default(),
        tokens: remaining_tokens,
    })
}

/// `unescapeString($str, $quoteChar)`.
///
/// # Errors
///
/// A `JsonCrawlerException` when an invalid escape sequence occurs.
pub fn unescape_string(s: &str, quote_char: char) -> Result<String> {
    if quote_char == '"' {
        // try JSON decoding first for unicode sequences
        let json = format!("\"{s}\"");
        if let Ok(Value::String(decoded)) =
            php2rs_compatibility_tools::value::json::decode_assoc(json.as_bytes(), 512, false)
            && let Ok(decoded) = String::from_utf8(decoded.as_bytes().to_vec())
        {
            return Ok(decoded);
        }
    }

    let bytes = s.as_bytes();
    let mut result: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            match next {
                b'\\' => result.push(b'\\'),
                b'/' => result.push(b'/'),
                b'b' => result.push(0x08),
                b'f' => result.push(0x0c),
                b'n' => result.push(b'\n'),
                b'r' => result.push(b'\r'),
                b't' => result.push(b'\t'),
                b'u' => result.extend(unescape_unicode_sequence(s, &mut i)?.as_bytes()),
                q if char::from(q) == quote_char => result.push(q),
                other => {
                    return Err(Error::json_crawler(
                        "",
                        &format!(
                            "Invalid escape sequence \"\\{}\" in {}-quoted string",
                            String::from_utf8_lossy(&[other]),
                            if quote_char == '\'' {
                                "single"
                            } else {
                                "double"
                            }
                        ),
                    ));
                }
            }
            i += 2;
        } else {
            result.push(c);
            i += 1;
        }
    }

    Ok(String::from_utf8_lossy(&result).into_owned())
}

fn hex4(s: &str, start: usize) -> Option<u32> {
    let digits = s.get(start..start + 4)?;
    digits
        .bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

/// `unescapeUnicodeSequence($str, $i)`: `$i` is on the backslash and is
/// left on the last character of the sequence minus one (the caller
/// steps over two).
fn unescape_unicode_sequence(s: &str, i: &mut usize) -> Result<String> {
    let Some(mut codepoint) = hex4(s, *i + 2).filter(|_| s.len() > *i + 5) else {
        return Err(Error::json_crawler("", "Invalid unicode escape sequence"));
    };

    let bytes = s.as_bytes();
    // looks like a valid Unicode codepoint, string length is sufficient and it starts with \u
    let low = (0xd800..=0xdbff).contains(&codepoint)
        && s.len() > *i + 11
        && bytes[*i + 6] == b'\\'
        && bytes[*i + 7] == b'u';
    match low.then(|| hex4(s, *i + 8)).flatten() {
        Some(low_surrogate) if (0xdc00..=0xdfff).contains(&low_surrogate) => {
            codepoint = 0x10000 + ((codepoint & 0x3ff) << 10) + (low_surrogate & 0x3ff);
            *i += 10; // skip surrogate pair
        }
        // single Unicode character or invalid surrogate, skip the sequence
        _ => *i += 4,
    }

    char::from_u32(codepoint).map(String::from).ok_or_else(|| {
        Error::json_crawler("", &format!("Invalid Unicode codepoint: U+{codepoint:04X}"))
    })
}

/// `normalizeWhitespace($input)`: RFC 9535, section 2.1.1.
pub fn normalize_whitespace(input: &str) -> String {
    trim(&input.replace(['\t', '\n', '\r'], " ")).to_owned()
}

/// `isJsonNumber($value)`: a number in the strict JSON format.
pub fn is_json_number(value: &str) -> bool {
    preg_match(
        pcre!("/^-?(0|[1-9]\\d*)(\\.\\d+)?([eE][+-]?\\d+)?$/"),
        value,
    )
}

/// `maskStringLiterals($expr)`: blanks out the content of string literals
/// while keeping the offsets, so that operators and parentheses inside a
/// literal are not mistaken for the expression's (RFC 9535, section
/// 2.3.1.1).
pub fn mask_string_literals(expr: &str) -> String {
    let bytes = expr.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let quote = bytes[i];
        if quote == b'"' || quote == b'\'' {
            // "(?:[^"\\]|\\.)*+"
            let mut j = i + 1;
            let mut closed = None;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' if j + 1 < bytes.len() => j += 2,
                    b'\\' => break,
                    c if c == quote => {
                        closed = Some(j);
                        break;
                    }
                    _ => j += 1,
                }
            }
            if let Some(end) = closed {
                out.push(quote);
                out.extend(std::iter::repeat_n(b'_', end - i - 1));
                out.push(quote);
                i = end + 1;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    // the masked bytes replace whole characters: the result stays UTF-8
    String::from_utf8_lossy(&out).into_owned()
}

/// `parseCommaSeparatedValues($expr)`.
pub fn parse_comma_separated_values(expr: &str) -> Vec<String> {
    let bytes = expr.as_bytes();
    let mut parts = Vec::new();
    let mut current: Vec<u8> = Vec::new();
    let mut in_quotes = false;
    let mut quote_char = 0;
    let mut depth: i64 = 0;
    let mut i = 0;

    let push = |parts: &mut Vec<String>, current: &[u8]| {
        parts.push(trim(&String::from_utf8_lossy(current)).to_owned());
    };

    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' && i + 1 < bytes.len() {
            current.push(c);
            current.push(bytes[i + 1]);
            i += 2;
            continue;
        }

        if c == b'"' || c == b'\'' {
            if !in_quotes {
                in_quotes = true;
                quote_char = c;
            } else if c == quote_char {
                in_quotes = false;
                quote_char = 0;
            }
        } else if !in_quotes {
            if c == b'[' || c == b'(' {
                depth += 1;
            } else if c == b']' || c == b')' {
                depth -= 1;
            } else if depth == 0 && c == b',' {
                push(&mut parts, &current);
                current.clear();
                i += 1;
                continue;
            }
        }

        current.push(c);
        i += 1;
    }

    if !current.is_empty() || !parts.is_empty() {
        push(&mut parts, &current);
    }

    parts
}

/// `hasLeadingZero($s)`.
pub fn has_leading_zero(s: &str) -> bool {
    let s = match s.strip_prefix('-') {
        Some("") => return false,
        Some(rest) => rest,
        None => s,
    };
    s.starts_with('0') && s.len() > 1
}

/// `isIntegerOverflow($s)`: the safe integer range is
/// [-(2^53) + 1, (2^53) - 1] (RFC 9535, section 2.1).
pub fn is_integer_overflow(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }

    let negative = s.starts_with('-');
    let max_length = if negative { 17 } else { 16 };
    let len = s.len();

    if len > max_length {
        return true;
    }

    if len < max_length {
        return false;
    }

    // PHP compares the two numeric strings as numbers
    let value: f64 = s.parse().unwrap_or(0.0);
    if negative {
        value < -9_007_199_254_740_991.0
    } else {
        value > 9_007_199_254_740_991.0
    }
}
