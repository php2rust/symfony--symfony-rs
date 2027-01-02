//! Port of Symfony\Component\Mime\Header\AbstractHeader: what every
//! header shares (name, charset, language, line length) and the
//! tokenizing, phrase and encoded-word logic. A header class's override
//! of `tokenNeedsEncoding()` is the [`NeedsEncoding`] it passes.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mime Header/AbstractHeader.php

use super::phrase::is_phrase;
use crate::encoder::{EncoderInterface, MimeHeaderEncoderInterface, QpMimeHeaderEncoder};
use crate::exception::{Class, Error, Result};
use crate::php::str_replace;

/// What a header class takes as a token needing encoding
/// (`tokenNeedsEncoding()`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NeedsEncoding {
    /// `AbstractHeader`: a control character (but HT) or a byte above
    /// 0x7E.
    Text,
    /// `MailboxHeader`, `MailboxListHeader`: the RFC 5322 specials too.
    Address,
}

impl NeedsEncoding {
    pub(crate) fn test(self, token: &[u8]) -> bool {
        let text = token
            .iter()
            .any(|&b| matches!(b, 0x00..=0x08 | 0x0A..=0x1F | 0x7F..=0xFF));
        match self {
            Self::Text => text,
            Self::Address => text || token.iter().any(|b| b"()<>[]:;@\\,.\"".contains(b)),
        }
    }
}

/// The state `AbstractHeader` holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeaderBase {
    name: String,
    line_length: i64,
    lang: Option<String>,
    charset: String,
}

impl HeaderBase {
    /// The state made from stored properties, as `unserialize()` restores
    /// it (no check).
    pub(crate) fn from_raw(
        name: String,
        line_length: i64,
        lang: Option<String>,
        charset: String,
    ) -> Self {
        Self {
            name,
            line_length,
            lang,
            charset,
        }
    }

    /// `parent::__construct($name)`: a name of printable ASCII
    /// characters but space.
    pub(crate) fn new(name: &str) -> Result<Self> {
        if name.is_empty() || !name.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
            return Err(Error::new(
                Class::RfcCompliance,
                format!(
                    "The header name \"{name}\" contains characters that are not allowed in a header name."
                ),
            ));
        }
        Ok(Self {
            name: name.to_owned(),
            line_length: 76,
            lang: None,
            charset: "utf-8".to_owned(),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn charset(&self) -> &str {
        &self.charset
    }

    pub fn set_charset(&mut self, charset: &str) {
        charset.clone_into(&mut self.charset);
    }

    pub fn language(&self) -> Option<&str> {
        self.lang.as_deref()
    }

    pub fn set_language(&mut self, lang: &str) {
        self.lang = Some(lang.to_owned());
    }

    pub fn max_line_length(&self) -> i64 {
        self.line_length
    }

    pub fn set_max_line_length(&mut self, line_length: i64) {
        self.line_length = line_length;
    }

    /// `createPhrase($this, $string, $charset, $shorten)`: the string as
    /// it is when it is a phrase (quoted when it holds a `(`, or quotes
    /// other than those of one quoted string), quoted when it is other
    /// ASCII text, otherwise encoded words.
    pub(crate) fn create_phrase(
        &self,
        needs: NeedsEncoding,
        string: &[u8],
        shorten: bool,
    ) -> Result<Vec<u8>> {
        let quote = |s: &[u8]| {
            let escaped = str_replace(s, &[(b"\\", b"\\\\"), (b"\"", b"\\\"")]);
            let mut quoted = Vec::with_capacity(escaped.len() + 2);
            quoted.push(b'"');
            quoted.extend_from_slice(&escaped);
            quoted.push(b'"');
            quoted
        };
        // upstream takes a string with many parentheses as no phrase: without
        // its JIT, PCRE can exhaust the stack on nested comments
        let parentheses = string.split(|&b| b == b'(').count() - 1;
        if parentheses > 100 || !is_phrase(string) {
            if string
                .iter()
                .all(|&b| matches!(b, 0x00..=0x08 | 0x0B | 0x0C | 0x0E..=0x7F))
            {
                return Ok(quote(string));
            }
            let used_length = if shorten {
                i64::try_from(self.name.len() + 2).unwrap_or(i64::MAX)
            } else {
                0
            };
            return self.encode_words(needs, string, used_length);
        }
        // comments and the quotes around a quoted-string are not displayed, so the name is escaped;
        // without parentheses, a name that is one quoted-string is kept, as it can have been quoted on purpose
        if parentheses > 0 || (string.contains(&b'"') && !is_one_quoted_string(string)) {
            return Ok(quote(string));
        }
        Ok(string.to_vec())
    }

    /// `encodeWords($this, $input, $usedLength)`: the tokens that need it
    /// as encoded words (a leading space or tab kept).
    pub(crate) fn encode_words(
        &self,
        needs: NeedsEncoding,
        input: &[u8],
        mut used_length: i64,
    ) -> Result<Vec<u8>> {
        let mut value = Vec::new();
        for token in encodable_word_tokens(needs, input) {
            if needs.test(&token) {
                let mut token: &[u8] = &token;
                if let Some(&first @ (b' ' | b'\t')) = token.first() {
                    value.push(first);
                    token = &token[1..];
                }
                if used_length == -1 {
                    used_length =
                        i64::try_from(self.name.len() + 2 + value.len()).unwrap_or(i64::MAX);
                }
                value.extend_from_slice(&self.token_as_encoded_word(token, used_length)?);
            } else {
                value.extend_from_slice(&token);
            }
        }
        Ok(value)
    }

    /// `getTokenAsEncodedWord($token, $firstLineOffset)`: `=?charset?Q?...?=`
    /// lines joined by CRLF and a space.
    pub(crate) fn token_as_encoded_word(
        &self,
        token: &[u8],
        first_line_offset: i64,
    ) -> Result<Vec<u8>> {
        let qp = QpMimeHeaderEncoder;
        let mut charset_decl = self.charset.clone();
        if let Some(lang) = &self.lang {
            charset_decl.push('*');
            charset_decl.push_str(lang);
        }
        let wrapper_length = i64::try_from(format!("=?{charset_decl}?{}??=", qp.get_name()).len())
            .unwrap_or(i64::MAX);
        let first_line_offset = if first_line_offset >= 75 {
            0
        } else {
            first_line_offset
        };
        let encoded = qp.encode_string(
            token,
            Some(&self.charset),
            first_line_offset,
            75 - wrapper_length,
        )?;
        let mut lines: Vec<Vec<u8>> = split_crlf(&encoded);
        if !self.charset.eq_ignore_ascii_case("iso-2022-jp") {
            for line in &mut lines {
                let mut word = format!("=?{charset_decl}?{}?", qp.get_name()).into_bytes();
                word.extend_from_slice(line);
                word.extend_from_slice(b"?=");
                *line = word;
            }
        }
        Ok(lines.join(&b"\r\n "[..]))
    }

    /// `tokensToString($tokens)`: the header's lines, a new one before a
    /// token that would pass the line length and at each CRLF token.
    pub(crate) fn tokens_to_string(&self, tokens: &[Vec<u8>]) -> Vec<u8> {
        let mut lines: Vec<Vec<u8>> = vec![format!("{}: ", self.name).into_bytes()];
        for (i, token) in tokens.iter().enumerate() {
            let crlf = token.as_slice() == b"\r\n";
            let current = lines.last().map_or(0, Vec::len);
            let too_long = i > 0
                && i64::try_from(current + token.len()).unwrap_or(i64::MAX) > self.line_length;
            if crlf || (too_long && current != 0) {
                lines.push(Vec::new());
            }
            if !crlf && let Some(line) = lines.last_mut() {
                line.extend_from_slice(token);
            }
        }
        lines.join(&b"\r\n"[..])
    }
}

/// `explode("\r\n", $string)`.
pub(crate) fn split_crlf(string: &[u8]) -> Vec<Vec<u8>> {
    let mut parts = Vec::new();
    let mut rest = string;
    while let Some(at) = rest.windows(2).position(|w| w == b"\r\n") {
        parts.push(rest[..at].to_vec());
        rest = &rest[at + 2..];
    }
    parts.push(rest.to_vec());
    parts
}

/// `preg_split('~(?=[\t ])~', $string)`: a piece before each space or
/// tab (an empty first piece when the string starts with one).
pub(crate) fn split_before_whitespace(string: &[u8]) -> Vec<Vec<u8>> {
    let mut pieces = Vec::new();
    let mut start = 0;
    for (k, &b) in string.iter().enumerate() {
        if b == b' ' || b == b'\t' {
            pieces.push(string[start..k].to_vec());
            start = k;
        }
    }
    pieces.push(string[start..].to_vec());
    pieces
}

/// `getEncodableWordTokens($string)`: words that need encoding run
/// together, whitespace-only tokens between two of them joined to them.
pub(crate) fn encodable_word_tokens(needs: NeedsEncoding, string: &[u8]) -> Vec<Vec<u8>> {
    let mut tokens: Vec<Vec<u8>> = Vec::new();
    let mut encoded_token: Vec<u8> = Vec::new();
    for token in split_before_whitespace(string) {
        if needs.test(&token) {
            encoded_token.extend_from_slice(&token);
        } else {
            if !encoded_token.is_empty() {
                tokens.push(std::mem::take(&mut encoded_token));
            }
            tokens.push(token);
        }
    }
    if !encoded_token.is_empty() {
        tokens.push(encoded_token);
    }

    let blank = |t: &[u8]| !t.is_empty() && t.iter().all(|&b| b == b' ' || b == b'\t');
    let mut merged = vec![tokens[0].clone()];
    let (mut i, mut j) = (1, 1);
    let mut run_ends_encoded = false;
    while i < tokens.len() {
        if j <= i {
            // whitespace-only token(s) between 2 encoded tokens; a gap of N spaces yields N - 1 of them
            j = i;
            while tokens.get(j).is_some_and(|t| blank(t)) {
                j += 1;
            }
            run_ends_encoded = j > i && tokens.get(j).is_some_and(|t| needs.test(t));
        }

        if run_ends_encoded
            && needs.test(&tokens[i - 1])
            && let Some(last) = merged.last_mut()
        {
            last.extend(tokens[i..=j].iter().flatten());
            i = j + 1;
        } else {
            merged.push(tokens[i].clone());
            i += 1;
        }
    }
    merged
}

/// `generateTokenLines($token)`: the token split at CRLF, each CRLF a
/// token of its own.
pub(crate) fn generate_token_lines(token: &[u8]) -> Vec<Vec<u8>> {
    let parts = split_crlf(token);
    let mut lines = Vec::with_capacity(parts.len() * 2);
    for (i, part) in parts.into_iter().enumerate() {
        if i > 0 {
            lines.push(b"\r\n".to_vec());
        }
        lines.push(part);
    }
    lines
}

/// `toTokens($string)`: atoms split before each space or tab, then at
/// CRLF.
pub(crate) fn to_tokens(string: &[u8]) -> Vec<Vec<u8>> {
    split_before_whitespace(string)
        .iter()
        .flat_map(|token| generate_token_lines(token))
        .collect()
}

/// `preg_match('/^"[^"]*+"$/D', $string)`.
fn is_one_quoted_string(string: &[u8]) -> bool {
    matches!(string, [b'"', inside @ .., b'"'] if !inside.contains(&b'"'))
}
