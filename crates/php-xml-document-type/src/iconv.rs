//! `iconv($encoding, 'UTF-8', $content)`, which libxml also uses for the
//! encodings it does not decode itself.
//!
//! Upstream: none

use encoding_rs::Encoding;

/// `iconv($encoding, 'UTF-8', $content)`: `None` for content that is not
/// valid in the encoding and for an unknown encoding (its names are read as
/// WHATWG labels, UTF-7 added).
pub fn decode(content: &[u8], encoding: &str) -> Option<String> {
    if ["UTF-7", "UTF7"]
        .iter()
        .any(|name| encoding.eq_ignore_ascii_case(name))
    {
        return utf7(content);
    }
    Encoding::for_label_no_replacement(encoding.as_bytes())?
        .decode_without_bom_handling_and_without_replacement(content)
        .map(std::borrow::Cow::into_owned)
}

const fn base64(byte: u8) -> Option<u32> {
    Some(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    } as u32)
}

/// RFC 2152: ASCII, and UTF-16 in base64 between `+` and `-`.
fn utf7(content: &[u8]) -> Option<String> {
    let mut out = String::with_capacity(content.len());
    let mut bytes = content.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'+' => {
                let mut units = Vec::new();
                let (mut bits, mut count, mut empty) = (0, 0, true);
                while let Some(value) = bytes.peek().copied().and_then(base64) {
                    bytes.next();
                    empty = false;
                    bits = (bits << 6) | value;
                    count += 6;
                    if count >= 16 {
                        count -= 16;
                        units.push(u16::try_from(bits >> count).ok()?);
                        bits &= (1 << count) - 1;
                    }
                }
                let end = bytes.peek().copied();
                // what is left pads the last character
                if end.is_some() && (count >= 6 || bits != 0) {
                    return None;
                }
                match (end, empty) {
                    (Some(b'-'), true) => out.push('+'),
                    (_, true) => return None,
                    _ => out.push_str(&String::from_utf16(&units).ok()?),
                }
                if end == Some(b'-') {
                    bytes.next();
                }
            }
            b'~' | b'\\' => return None,
            b'\t' | b'\n' | b'\r' | b' '..=b'}' => out.push(char::from(byte)),
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::decode;

    /// What PHP 8.4.27 (glibc) gives.
    #[rstest]
    #[case("caf+AOk- +- a+AGE b", Some("caf\u{e9} + aa b"))]
    #[case("+", None)]
    #[case("+-", Some("+"))]
    #[case("+AD", Some(""))]
    #[case("+ADw", Some("<"))]
    #[case("+ADwA", Some("<"))]
    #[case("+ADw~", None)]
    #[case("+2D3eAA-", Some("\u{1f600}"))]
    #[case("~", None)]
    #[case("\\", None)]
    #[case("+AGE-b", Some("ab"))]
    fn utf7_is_read_as_php_reads_it(#[case] content: &str, #[case] expected: Option<&str>) {
        assert_eq!(expected, decode(content.as_bytes(), "utf-7").as_deref());
    }
}
