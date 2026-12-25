//! `html_entity_decode($string, ENT_QUOTES | ENT_HTML5, 'UTF-8')`, written
//! from the PHP manual and answers of PHP 8.4.27: a named reference is one
//! of HTML 5's, case sensitive and with its `;`; a numeric reference is
//! decoded where HTML 5 allows the character in a document (not a control
//! but tab, line feed and form feed, not a surrogate, not a noncharacter).
//! Anything else stays as it is.
//!
//! Upstream: none

use std::collections::HashMap;
use std::sync::LazyLock;

/// HTML 5's named references, `&` and `;` included.
static ENTITIES: LazyLock<HashMap<&'static [u8], &'static str>> = LazyLock::new(|| {
    entities::ENTITIES
        .iter()
        .filter(|entity| entity.entity.ends_with(';'))
        .map(|entity| (entity.entity.as_bytes(), entity.characters))
        .collect()
});

pub(crate) fn html_entity_decode(string: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(string.len());
    let mut rest = string;
    while let Some(at) = rest.iter().position(|&b| b == b'&') {
        out.extend_from_slice(&rest[..at]);
        rest = &rest[at..];
        let is_name = |b: &&u8| b.is_ascii_alphanumeric() || **b == b'#';
        let len = 1 + rest[1..].iter().take_while(is_name).count();
        let reference = rest.get(..=len).filter(|r| r.ends_with(b";"));
        let mut buffer = [0; 4];
        let characters = reference.and_then(|reference| {
            numeric(reference)
                .map(|c| &*c.encode_utf8(&mut buffer))
                .or_else(|| ENTITIES.get(reference).copied())
        });
        if let Some(characters) = characters {
            out.extend_from_slice(characters.as_bytes());
            rest = &rest[len + 1..];
        } else {
            out.extend_from_slice(&rest[..len]);
            rest = &rest[len..];
        }
    }
    out.extend_from_slice(rest);
    out
}

/// The character of `&#...;` or `&#x...;`, if HTML 5 allows it.
fn numeric(reference: &[u8]) -> Option<char> {
    let number = std::str::from_utf8(reference)
        .ok()?
        .strip_prefix("&#")?
        .strip_suffix(';')?;
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => number.parse(),
    };
    let c = char::from_u32(code.ok()?)?;
    let allowed = match u32::from(c) {
        0x09 | 0x0a | 0x0c | 0x20..=0x7e => true,
        0..=0x9f | 0xfdd0..=0xfdef => false,
        code => code & 0xfffe != 0xfffe,
    };
    allowed.then_some(c)
}

#[cfg(test)]
mod tests {
    use super::html_entity_decode;

    /// Answers of PHP 8.4.27.
    #[test]
    fn html_entity_decode_answers_as_php() {
        for (string, expected) in [
            ("&zacute;", "ź"),
            ("&notit;", "&notit;"),
            ("&#128;", "&#128;"),
            ("&#x80;", "&#x80;"),
            ("&#0;", "&#0;"),
            ("&#13;", "&#13;"),
            ("&#xD800;", "&#xD800;"),
            ("&amp", "&amp"),
            ("&hearts;&hearts", "♥&hearts"),
            ("&NotEqualTilde;", "\u{2242}\u{338}"),
            ("&bne;", "=\u{20e5}"),
            ("&#39;", "'"),
            ("&apos;", "'"),
            ("&#x1;", "&#x1;"),
            ("&#xFDD0;", "&#xFDD0;"),
            ("&#12;", "\u{c}"),
            ("&#127;", "&#127;"),
            ("&AMP;", "&"),
            ("&nbsp;", "\u{a0}"),
            ("&ThickSpace;", "\u{205f}\u{200a}"),
            ("&&amp;lt;", "&&lt;"),
        ] {
            assert_eq!(html_entity_decode(string.as_bytes()), expected.as_bytes());
        }
    }
}
