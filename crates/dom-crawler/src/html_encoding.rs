//! The encoding that `Dom\HTMLDocument::createFromString()` reads a
//! document in, and the document in UTF-8 as `Crawler::parseHtml5()` has
//! it: the parser decodes the ASCII-compatible encodings, and
//! `mb_convert_encoding()` UTF-16 and ISO-2022-JP.
//!
//! Checked against PHP 8.4.27 (`tests/data/encodings.json`).
//!
//! Upstream: none

use encoding_rs::{
    EUC_JP, Encoding, ISO_2022_JP, REPLACEMENT, SHIFT_JIS, UTF_8, UTF_16BE, UTF_16LE,
};

/// How much of a document the parser looks at to guess its encoding.
const PRESCANNED: usize = 1024;

/// The content in UTF-8, and its encoding: the one of the charset, or for
/// an unknown charset the one that the parser guesses. Only then a byte
/// order mark is removed.
#[must_use]
pub fn decode(content: &[u8], charset: &str) -> (String, &'static Encoding) {
    let (content, encoding) = Encoding::for_label(charset.as_bytes()).map_or_else(
        || match content {
            [0xef, 0xbb, 0xbf, rest @ ..] => (rest, UTF_8),
            [0xfe, 0xff, rest @ ..] => (rest, UTF_16BE),
            [0xff, 0xfe, rest @ ..] => (rest, UTF_16LE),
            _ => {
                let start = content.get(..PRESCANNED).unwrap_or(content);
                (content, prescan(start).unwrap_or(UTF_8))
            }
        },
        |encoding| (content, encoding),
    );
    let text = if encoding == UTF_16LE {
        utf16(content, u16::from_le_bytes)
    } else if encoding == UTF_16BE {
        utf16(content, u16::from_be_bytes)
    } else if encoding == ISO_2022_JP {
        iso2022jp(content)
    } else if encoding == REPLACEMENT {
        String::new()
    } else if encoding == SHIFT_JIS {
        shift_jis(content)
    } else {
        encoding.decode_without_bom_handling(content).0.into_owned()
    };
    (text, encoding)
}

/// The parser's `Shift_JIS`: PHP 8.4 knows no character that starts with one
/// of the bytes 0xE1 to 0xFB, almost half of the kanji of the standard.
fn shift_jis(content: &[u8]) -> String {
    // a byte that is an error by itself
    const INVALID: u8 = 0xa0;
    let mut content = content.to_vec();
    let mut at = 0;
    while let Some(byte) = content.get_mut(at) {
        if matches!(byte, 0xe1..=0xfb) {
            *byte = INVALID;
        }
        let is_lead = matches!(byte, 0x81..=0x9f | 0xe0 | 0xfc);
        let has_trail = matches!(content.get(at + 1), Some(0x40..=0x7e | 0x80..=0xfc));
        at += if is_lead && has_trail { 2 } else { 1 };
    }
    SHIFT_JIS
        .decode_without_bom_handling(&content)
        .0
        .into_owned()
}

/// `mb_convert_encoding($content, 'UTF-8', 'UTF-16LE')`, or `UTF-16BE`.
fn utf16(content: &[u8], read: fn([u8; 2]) -> u16) -> String {
    let (units, rest) = content.as_chunks::<2>();
    let units = units.iter().map(|&unit| read(unit));
    char::decode_utf16(units)
        .map(|c| c.unwrap_or('?'))
        .chain((!rest.is_empty()).then_some('?'))
        .collect()
}

/// The character set that ISO-2022-JP's escape sequences select.
#[derive(Clone, Copy, PartialEq, Eq)]
enum JisSet {
    Ascii,
    /// JIS X 0201, its Latin half.
    Latin,
    /// JIS X 0201, its Katakana half.
    Katakana,
    /// JIS X 0208.
    Kanji,
    /// JIS X 0212.
    Supplementary,
}

/// `mb_convert_encoding($content, 'UTF-8', 'ISO-2022-JP')`.
fn iso2022jp(content: &[u8]) -> String {
    const ESC: u8 = 0x1b;
    let mut out = String::with_capacity(content.len());
    let mut set = JisSet::Ascii;
    let mut rest = content;
    while let Some((&byte, after)) = rest.split_first() {
        rest = after;
        match (byte, set) {
            (ESC, _) => {
                let selected = match after {
                    [b'(', b'B' | b'H', ..] => Some((JisSet::Ascii, 2)),
                    [b'(', b'J', ..] => Some((JisSet::Latin, 2)),
                    [b'(', b'I', ..] => Some((JisSet::Katakana, 2)),
                    [b'$', b'@' | b'B', ..] => Some((JisSet::Kanji, 2)),
                    [b'$', b'(', b'@' | b'B', ..] => Some((JisSet::Kanji, 3)),
                    [b'$', b'(', b'D', ..] => Some((JisSet::Supplementary, 3)),
                    _ => None,
                };
                if let Some((selected, length)) = selected {
                    set = selected;
                    rest = after.get(length..).unwrap_or_default();
                } else {
                    out.push('?');
                    if matches!(after, [b'(' | b'$'] | [b'$', b'(']) {
                        break;
                    }
                }
            }
            (0x0e, _) => set = JisSet::Katakana,
            (0x0f, _) => set = JisSet::Ascii,
            (b'\\', JisSet::Latin) => out.push('\u{A5}'),
            (b'~', JisSet::Latin) => out.push('\u{203E}'),
            (0x21..=0x5f, JisSet::Katakana) => out.push(katakana(byte)),
            (0xa1..=0xdf, _) => out.push(katakana(byte - 0x80)),
            (0x21..=0x7e, JisSet::Kanji | JisSet::Supplementary) => {
                let Some((&trail, after)) = after.split_first() else {
                    out.push('?');
                    break;
                };
                rest = after;
                out.push(jis_pair(byte, trail, set == JisSet::Supplementary).unwrap_or('?'));
            }
            (0..=0x7f, _) => out.push(char::from(byte)),
            _ => out.push('?'),
        }
    }
    out
}

/// A character of JIS X 0201's Katakana half.
fn katakana(byte: u8) -> char {
    char::from_u32(0xff40 + u32::from(byte)).unwrap_or('?')
}

/// A character of JIS X 0208 or JIS X 0212, as mbstring maps it.
fn jis_pair(lead: u8, trail: u8, supplementary: bool) -> Option<char> {
    if !(0x21..=0x7e).contains(&trail) {
        return None;
    }
    if supplementary {
        if (lead, trail) == (0x22, 0x37) {
            return Some('~');
        }
    } else {
        match (lead, trail) {
            (0x21, 0x41) => return Some('\u{301C}'),
            (0x21, 0x42) => return Some('\u{2016}'),
            (0x21, 0x5d) => return Some('\u{2212}'),
            (0x21, 0x71) => return Some('\u{A2}'),
            (0x21, 0x72) => return Some('\u{A3}'),
            (0x22, 0x4c) => return Some('\u{AC}'),
            // the extensions of NEC and IBM are not in the standard
            (0x2d | 0x79..=0x7c, _) => return None,
            _ => {}
        }
    }
    let bytes = [0x8f, lead | 0x80, trail | 0x80];
    let bytes = bytes.get(usize::from(!supplementary)..)?;
    EUC_JP
        .decode_without_bom_handling_and_without_replacement(bytes)?
        .chars()
        .next()
}

const fn is_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | 0x0c | b'\r' | b' ')
}

/// The data up to the first byte that matches, and the data from there; or
/// `None` when no byte does.
fn split_at_byte(data: &[u8], matches: impl Fn(u8) -> bool) -> Option<(&[u8], &[u8])> {
    data.split_at_checked(data.iter().position(|&b| matches(b))?)
}

/// "Prescan a byte stream to determine its encoding" of the HTML
/// standard, as the parser does it: the first `<meta>` that names a
/// charset decides, also when that charset is unknown.
fn prescan(mut data: &[u8]) -> Option<&'static Encoding> {
    loop {
        let (_, tag) = split_at_byte(data, |b| b == b'<')?;
        data = tag.get(1..)?;
        if data.starts_with(b"!--") {
            // the dashes that start the comment can also end it
            let end = data.windows(3).position(|part| part == b"-->")?;
            data = data.get(end + 3..)?;
            continue;
        }
        let name = data.strip_prefix(b"/").unwrap_or(data);
        if name.first().is_some_and(u8::is_ascii_alphabetic) {
            let (name, rest) = split_at_byte(data, |b| is_space(b) || b == b'>')?;
            let (attributes, rest) = attributes(rest);
            if name.eq_ignore_ascii_case(b"meta")
                && let Some(charset) = meta_charset(&attributes)
            {
                return Encoding::for_label(charset);
            }
            data = rest?;
        } else if let Some(b'!' | b'/' | b'?') = data.first() {
            data = split_at_byte(data, |b| b == b'>')?.1;
        }
    }
}

/// An attribute of the prescan; the value is `None` when nothing follows
/// the name.
struct Attribute<'a> {
    name: &'a [u8],
    value: Option<&'a [u8]>,
}

/// The attributes of a tag without the repeated ones, and the data after
/// them, or `None` when the data ends before the tag.
fn attributes(mut data: &[u8]) -> (Vec<Attribute<'_>>, Option<&[u8]>) {
    let mut attributes: Vec<Attribute<'_>> = Vec::new();
    loop {
        let start = split_at_byte(data, |b| !is_space(b) && b != b'/');
        let Some((_, start)) = start else {
            return (attributes, None);
        };
        if start.first() == Some(&b'>') {
            return (attributes, Some(start));
        }
        let Some((attribute, rest)) = attribute(start) else {
            return (attributes, None);
        };
        data = rest;
        if !attributes
            .iter()
            .any(|other| other.name.eq_ignore_ascii_case(attribute.name))
        {
            attributes.push(attribute);
        }
    }
}

/// "Get an attribute": the attribute at the start of the data, and the
/// data after it.
fn attribute(data: &[u8]) -> Option<(Attribute<'_>, &[u8])> {
    // a name can start with an equals sign
    let length = data
        .iter()
        .enumerate()
        .position(|(i, &b)| is_space(b) || matches!(b, b'/' | b'>') || b == b'=' && i > 0)?;
    let (name, rest) = data.split_at_checked(length)?;
    let (_, after) = split_at_byte(rest, |b| !is_space(b))?;
    let Some(value) = after.strip_prefix(b"=") else {
        return Some((Attribute { name, value: None }, after));
    };
    let (_, value) = split_at_byte(value, |b| !is_space(b))?;
    let (value, rest) = match value.split_first()? {
        (b'>', _) => return Some((Attribute { name, value: None }, value)),
        (&quote @ (b'"' | b'\''), quoted) => {
            let (value, rest) = split_at_byte(quoted, |b| b == quote)?;
            (value, rest.get(1..)?)
        }
        _ => split_at_byte(value, |b| is_space(b) || b == b'>')?,
    };
    let value = Some(value);
    Some((Attribute { name, value }, rest))
}

/// The charset that the attributes of a `<meta>` name. The one of a
/// `content` counts with `http-equiv="content-type"`, or when a `charset`
/// comes after it.
fn meta_charset<'a>(attributes: &[Attribute<'a>]) -> Option<&'a [u8]> {
    let mut charset = None;
    let mut is_content_type = false;
    let mut needs_content_type = false;
    for attribute in attributes {
        let Some(value) = attribute.value else {
            continue;
        };
        match attribute.name.to_ascii_lowercase().as_slice() {
            b"http-equiv" => is_content_type = value.eq_ignore_ascii_case(b"content-type"),
            b"content" if charset.is_none() => {
                charset = content_charset(value);
                needs_content_type = charset.is_some();
            }
            b"charset" => {
                charset = charset.or(Some(value));
                needs_content_type = false;
            }
            _ => {}
        }
    }
    charset.filter(|_| is_content_type || !needs_content_type)
}

/// "Extract a character encoding from a meta element": the charset in
/// `text/html; charset=...`.
fn content_charset(mut content: &[u8]) -> Option<&[u8]> {
    const NAME: &[u8] = b"charset";
    loop {
        let at = content
            .windows(NAME.len())
            .position(|part| part.eq_ignore_ascii_case(NAME))?;
        content = content.get(at + NAME.len()..)?;
        let (_, after) = split_at_byte(content, |b| !is_space(b))?;
        let Some(value) = after.strip_prefix(b"=") else {
            continue;
        };
        let (_, value) = split_at_byte(value, |b| !is_space(b))?;
        return match value.split_first()? {
            (&quote @ (b'"' | b'\''), quoted) => {
                split_at_byte(quoted, |b| b == quote).map(|(value, _)| value)
            }
            _ => value.split(|&b| is_space(b) || b == b';').next(),
        };
    }
}
