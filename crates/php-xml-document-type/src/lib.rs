//! Whether libxml could parse a document type in an XML document: the
//! method `hasDocumentType()` that symfony/config's `XmlUtils` and
//! symfony/serializer's `XmlEncoder` both have, and the conversion that
//! libxml leaves to iconv. Upstream's patterns, all possessive, are read
//! here by hand.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Encoder/XmlEncoder.php

mod iconv;

use std::borrow::Cow;
use std::ops::Range;

const DOCTYPE: &[u8] = b"<!DOCTYPE";

/// The length above which libxml may give up a comment or a processing
/// instruction and read its content as markup.
const MAX_PROLOG_LENGTH: usize = 50_000;

const fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// `[\0-\x08\x0B\x0C\x0E-\x1F]`.
const fn is_control(byte: u8) -> bool {
    byte < b' ' && !is_blank(byte)
}

/// `[A-Za-z_:\x80-\xFF]`.
const fn is_name_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || matches!(byte, b'_' | b':' | 0x80..)
}

/// A position in a document.
#[derive(Clone, Copy)]
struct Cursor<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn rest(self) -> &'a [u8] {
        self.text.get(self.at..).unwrap_or_default()
    }

    /// Skips the bytes that `accepts` takes and gives their count.
    fn skip(&mut self, accepts: impl Fn(u8) -> bool) -> usize {
        let count = self.rest().iter().take_while(|&&b| accepts(b)).count();
        self.at += count;
        count
    }

    fn take(&mut self, token: &[u8]) -> Option<()> {
        self.rest()
            .starts_with(token)
            .then(|| self.at += token.len())
    }

    /// `["\']`.
    fn quote(&mut self) -> Option<u8> {
        let quote = self
            .rest()
            .first()
            .copied()
            .filter(|b| matches!(b, b'"' | b'\''))?;
        self.at += 1;
        Some(quote)
    }

    /// `[ \t\r\n]*+=[ \t\r\n]*+(["\'])` after a name.
    fn attribute(&mut self, name: &[u8]) -> Option<u8> {
        self.take(name)?;
        self.skip(is_blank);
        self.take(b"=")?;
        self.skip(is_blank);
        self.quote()
    }

    /// The `encoding` of an XML declaration with the white space before it.
    fn encoding(&mut self) -> Option<Range<usize>> {
        if self.skip(is_blank) == 0 {
            return None;
        }
        let quote = self.attribute(b"encoding")?;
        let start = self.at;
        if !self.rest().first().is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        self.skip(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        let name = start..self.at;
        self.take(&[quote])?;
        Some(name)
    }

    /// The `standalone` of an XML declaration with the white space before
    /// it.
    fn standalone(&mut self) -> Option<()> {
        self.skip(is_blank);
        let quote = self.attribute(b"standalone")?;
        self.take(b"yes").or_else(|| self.take(b"no"))?;
        self.take(&[quote])
    }

    /// `<!--...-->` without control characters.
    fn comment(&mut self) -> Option<()> {
        self.take(b"<!--")?;
        loop {
            self.skip(|b| b != b'-' && !is_control(b));
            if self.take(b"-->").is_some() {
                return Some(());
            }
            self.take(b"-")?;
            let next = *self.rest().first()?;
            if next == b'-' || is_control(next) {
                return None;
            }
        }
    }

    /// `<?target ...?>` without control characters, other than an XML
    /// declaration.
    fn processing_instruction(&mut self) -> Option<()> {
        self.take(b"<?")?;
        if let Some((name, [after, ..])) = self.rest().split_at_checked(3)
            && name.eq_ignore_ascii_case(b"xml")
            && (is_blank(*after) || *after == b'?')
        {
            return None;
        }
        if !self.rest().first().copied().is_some_and(is_name_start) {
            return None;
        }
        self.skip(|b| is_name_start(b) || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
        if self.rest().first().copied().is_some_and(is_blank) {
            loop {
                self.skip(|b| b != b'?' && !is_control(b));
                if self.rest().starts_with(b"?>") || self.take(b"?").is_none() {
                    break;
                }
            }
        }
        self.take(b"?>")
    }
}

/// An XML declaration that is well-formed enough: its length, and where the
/// name of its encoding is.
struct Declaration {
    length: usize,
    encoding: Option<Range<usize>>,
}

impl Declaration {
    fn read(text: &[u8]) -> Option<Self> {
        let mut cursor = Cursor { text, at: 0 };
        cursor.take(b"<?xml")?;
        if cursor.skip(is_blank) == 0 {
            return None;
        }
        let quote = cursor.attribute(b"version")?;
        cursor.take(b"1.")?;
        if cursor.skip(|b| b.is_ascii_digit()) == 0 {
            return None;
        }
        cursor.take(&[quote])?;
        let mut after = cursor;
        let encoding = after.encoding();
        if encoding.is_some() {
            cursor = after;
        }
        let mut after = cursor;
        if after.standalone().is_some() {
            cursor = after;
        }
        cursor.skip(is_blank);
        cursor.take(b"?>")?;
        Some(Self {
            length: cursor.at,
            encoding,
        })
    }

    fn encoding<'a>(&self, text: &'a [u8]) -> &'a str {
        self.encoding
            .clone()
            .and_then(|range| std::str::from_utf8(text.get(range)?).ok())
            .unwrap_or_default()
    }
}

/// `utf-?8`, `(us-)?ascii` or no encoding.
fn is_utf8(encoding: &str) -> bool {
    ["", "utf-8", "utf8", "ascii", "us-ascii"]
        .iter()
        .any(|name| encoding.eq_ignore_ascii_case(name))
}

/// The encodings in which ASCII characters are single bytes, or two in
/// UTF-16.
fn is_plain(encoding: &str) -> bool {
    let encoding = encoding.to_ascii_lowercase();
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    !encoding.is_empty() && is_utf8(&encoding)
        || matches!(
            encoding.as_str(),
            "utf-16" | "utf16" | "utf-16be" | "utf16be" | "utf-16le" | "utf16le"
        )
        || encoding.strip_prefix("iso-8859-").is_some_and(digits)
        || encoding
            .strip_prefix("windows-125")
            .is_some_and(|digit| digit.len() == 1 && digits(digit))
}

/// The length of the comments, processing instructions and white space
/// that come before the first element, up to its name, or `None` when
/// something else comes first.
fn prolog_length(text: &[u8], offset: usize) -> Option<usize> {
    let mut cursor = Cursor { text, at: offset };
    loop {
        cursor.skip(is_blank);
        let mut after = cursor;
        if after.comment().is_some() {
            cursor = after;
            continue;
        }
        let mut after = cursor;
        if after.processing_instruction().is_some() {
            cursor = after;
            continue;
        }
        cursor.take(b"<")?;
        return cursor
            .rest()
            .first()
            .copied()
            .is_some_and(is_name_start)
            .then(|| cursor.at + 1 - offset);
    }
}

/// `hasDocumentType($content)`: whether libxml could parse a document type in
/// the document, since it processes its internal subset before it can be
/// refused.
pub fn has_document_type(data: &[u8]) -> bool {
    // in UTF-16 and UCS-4, ASCII characters become single bytes once NUL
    // bytes are removed, and some decoders skip byte order marks anywhere
    let mut wide = data.contains(&0);
    let mut text = if wide {
        Cow::Owned(
            data.iter()
                .copied()
                .filter(|b| !matches!(b, 0 | 0xfe | 0xff))
                .collect::<Vec<_>>(),
        )
    } else {
        Cow::Borrowed(data)
    };
    for mark in [b"\xEF\xBB\xBF".as_slice(), b"\xFE\xFF", b"\xFF\xFE"] {
        if text.starts_with(mark) {
            text = Cow::Owned(text[mark.len()..].to_vec());
            break;
        }
    }

    if text.iter().find(|b| !is_blank(**b)) != Some(&b'<') {
        return text.starts_with(b"\x4C\x6F\xA7\x94"); // EBCDIC
    }

    let mut offset = 0;
    let mut factor = 1;
    if text.starts_with(b"<?xml") && text.get(5).copied().is_some_and(is_blank) {
        // libxml also reads the encoding of declarations that it reports as
        // malformed
        let Some(declaration) = Declaration::read(&text) else {
            return true;
        };
        offset = declaration.length;
        let encoding = declaration.encoding(&text).to_owned();

        if !encoding.is_empty() && !is_plain(&encoding) {
            // libxml reads what follows the declaration with the declared
            // encoding
            if wide {
                return true;
            }
            let Some(decoded) = iconv::decode(&text, &encoding) else {
                return true;
            };
            text = Cow::Owned([&*text, b"\n", decoded.as_bytes()].concat());
            wide = true;
        }

        if !is_utf8(&encoding) {
            // libxml applies its limits to the decoded content, where a byte
            // of the document can take three
            factor = 3;
        }
    }

    if !text.windows(DOCTYPE.len()).any(|word| word == DOCTYPE) {
        return false;
    }

    // a document type can only follow the XML declaration, comments,
    // processing instructions and white space; libxml gives up the ones
    // that exceed its limits and reads their content as markup, hence the
    // limit on their length
    wide || prolog_length(&text, offset).is_none_or(|length| MAX_PROLOG_LENGTH < factor * length)
}

/// The document in UTF-8, with a declaration that says so, when it declares
/// an encoding that libxml decodes through iconv.
pub fn with_known_encoding(data: &[u8]) -> Cow<'_, [u8]> {
    const OF_LIBXML: [&str; 9] = [
        "",
        "UTF-8",
        "UTF8",
        "UTF-16",
        "UTF-16LE",
        "UTF-16BE",
        "ISO-8859-1",
        "ASCII",
        "US-ASCII",
    ];
    let converted = || {
        let declaration = Declaration::read(data)?;
        let encoding = declaration.encoding(data);
        if OF_LIBXML
            .iter()
            .any(|known| encoding.eq_ignore_ascii_case(known))
        {
            return None;
        }
        let text = iconv::decode(data, encoding)?;
        let (head, rest) = text.split_at_checked(declaration.length)?;
        Some([&head.replacen(encoding, "UTF-8", 1), rest].concat())
    };
    converted().map_or(Cow::Borrowed(data), |text| Cow::Owned(text.into_bytes()))
}
