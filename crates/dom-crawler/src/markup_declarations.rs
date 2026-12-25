//! `Crawler::hasMarkupDeclarations()` and `Crawler::decode()`, and the
//! conversion libxml leaves to iconv.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/dom-crawler Crawler.php

use std::borrow::Cow;

use encoding_rs::{Encoding, UTF_16BE, UTF_16LE};

/// `iconv($encoding, 'UTF-8', $content)`, or `None` where it fails. The
/// encodings are the ones of `encoding_rs`, UTF-32, and ASCII and
/// ISO-8859-1 as iconv reads them.
pub fn decode(content: &[u8], encoding: &str) -> Option<String> {
    let utf32 = |read: fn([u8; 4]) -> u32| {
        let (units, rest) = content.as_chunks::<4>();
        if !rest.is_empty() {
            return None;
        }
        units
            .iter()
            .map(|&unit| char::from_u32(read(unit)))
            .collect()
    };
    let strict = |encoding: &'static Encoding| {
        encoding
            .decode_without_bom_handling_and_without_replacement(content)
            .map(Cow::into_owned)
    };
    match encoding.to_ascii_uppercase().as_str() {
        "ASCII" | "US-ASCII" => content
            .is_ascii()
            .then(|| content.iter().map(|&b| char::from(b)).collect()),
        "ISO-8859-1" | "ISO8859-1" | "ISO_8859-1" | "LATIN1" | "L1" => {
            Some(content.iter().map(|&b| char::from(b)).collect())
        }
        "UTF-16BE" => strict(UTF_16BE),
        "UTF-16LE" => strict(UTF_16LE),
        "UTF-32BE" => utf32(u32::from_be_bytes),
        "UTF-32LE" => utf32(u32::from_le_bytes),
        _ => strict(Encoding::for_label_no_replacement(encoding.as_bytes())?),
    }
}

/// `preg_match('/^<\?xml[^>]*+/', $content)`: the start of the XML
/// declaration, or an empty string.
fn declaration(content: &[u8]) -> &[u8] {
    if !content.starts_with(b"<?xml") {
        return b"";
    }
    let end = content.iter().position(|&b| b == b'>');
    content
        .get(..end.unwrap_or(content.len()))
        .unwrap_or_default()
}

/// The names of
/// `preg_match_all('/encoding\s*=\s*["\']([a-z][\w.-]*+)/i', $declaration)`.
fn declared_encodings(declaration: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = declaration;
    while let Some(at) = rest
        .windows(8)
        .position(|word| word.eq_ignore_ascii_case(b"encoding"))
    {
        rest = rest.get(at + 8..).unwrap_or_default();
        // `\s` also matches a vertical tab
        let skip = |bytes: &'_ [u8]| {
            bytes
                .iter()
                .take_while(|b| b.is_ascii_whitespace() || **b == b'\x0B')
                .count()
        };
        let value = rest.get(skip(rest)..).unwrap_or_default();
        let Some(value) = value.strip_prefix(b"=") else {
            continue;
        };
        let value = value.get(skip(value)..).unwrap_or_default();
        let Some((b'"' | b'\'', value)) = value.split_first() else {
            continue;
        };
        let name: String = value
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
            .map(|&b| char::from(b))
            .collect();
        if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
            names.push(name);
        }
    }
    names
}

fn contains(text: &[u8], word: &[u8]) -> bool {
    text.windows(word.len()).any(|part| part == word)
}

/// `Crawler::hasMarkupDeclarations()`: before libxml 2.11 for entities and
/// 2.12 for attribute defaults, the declarations of an internal subset
/// make the cost of parsing a document and of reading its values grow much
/// faster than the document itself. They are looked for in the text that
/// libxml decodes, and a document whose encoding is ambiguous or can't be
/// decoded is refused.
pub fn has_markup_declarations(content: &[u8]) -> bool {
    if content.starts_with(b"\x4C\x6F\xA7\x94") {
        return true; // EBCDIC
    }

    // in UTF-16 and UTF-32, ASCII characters become single bytes once NUL bytes are removed, and some decoders skip byte order marks anywhere
    let mut texts: Vec<Vec<u8>> = Vec::new();
    if content.contains(&0) {
        let kept = content.iter().filter(|b| !matches!(b, 0 | 0xfe | 0xff));
        texts.push(kept.copied().collect());
    }

    let (content, encoding) = match content {
        [0xef, 0xbb, 0xbf, rest @ ..] => (rest, None),
        [0xfe, 0xff, rest @ ..] => (rest, Some("UTF-16BE")),
        [0xff, 0xfe, rest @ ..] => (rest, Some("UTF-16LE")),
        [0, b'<', 0, b'?', ..] => (content, Some("UTF-16BE")),
        [b'<', 0, b'?', 0, ..] => (content, Some("UTF-16LE")),
        [0, 0, 0, b'<', ..] => (content, Some("UTF-32BE")),
        [b'<', 0, 0, 0, ..] => (content, Some("UTF-32LE")),
        _ => (content, None),
    };
    let content = match encoding {
        Some(encoding) => match decode(content, encoding) {
            Some(text) => text.into_bytes(),
            None => return true,
        },
        None => content.to_vec(),
    };

    let declaration = declaration(&content).to_vec();
    texts.push(content.clone());
    for name in declared_encodings(&declaration) {
        if let Some(encoding) = encoding {
            // depending on its version, libxml ignores another declared encoding or switches to it anywhere
            let name = name.to_ascii_uppercase();
            let family = encoding.get(..6).unwrap_or_default();
            if !["UTF-8", family, encoding].contains(&name.as_str()) {
                return true;
            }
        } else if !name.eq_ignore_ascii_case("utf-8") && !name.eq_ignore_ascii_case("utf8") {
            // libxml may decode what follows with the declared encoding, which must then read the declaration as is
            match decode(&content, &name) {
                Some(text) if text.as_bytes().starts_with(&declaration) => {
                    texts.push(text.into_bytes());
                }
                _ => return true,
            }
        }
    }

    texts.iter().any(|text| {
        contains(text, b"<!DOCTYPE")
            && (contains(text, b"<!ENTITY") || contains(text, b"<!ATTLIST"))
    })
}

/// The document in UTF-8, with a declaration that says so, for an encoding
/// that libxml decodes through iconv.
pub fn transcode(source: &[u8], encoding: &str) -> Option<Vec<u8>> {
    let text = decode(source, encoding)?;
    let head = declaration(text.as_bytes()).len();
    let (head, rest) = text.split_at_checked(head)?;
    Some(
        [&head.replacen(encoding, "UTF-8", 1), rest]
            .concat()
            .into_bytes(),
    )
}
