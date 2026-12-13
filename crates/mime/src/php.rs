//! PHP functions the e-mail part of the component calls that `php-value`
//! does not have: `quoted_printable_encode()` (its behaviour learned from
//! PHP 8.4 and recorded in `tests/data/quoted_printable_encode.json`) and
//! `str_replace()` with arrays.
//!
//! Upstream: none

/// `str_replace([$search...], [$replace...], $subject)`: each pair in
/// turn over the result of the previous one.
pub(crate) fn str_replace(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = subject.to_vec();
    for &(search, replace) in pairs {
        if search.is_empty() {
            continue;
        }
        let mut next = Vec::with_capacity(out.len());
        let mut i = 0;
        while i < out.len() {
            if out[i..].starts_with(search) {
                next.extend_from_slice(replace);
                i += search.len();
            } else {
                next.push(out[i]);
                i += 1;
            }
        }
        out = next;
    }
    out
}

/// The longest line `quoted_printable_encode()` writes before a soft
/// break.
const MAX_LINE: usize = 75;

/// `quoted_printable_encode($string)` (RFC 2045): a CRLF pair is kept,
/// a control character, DEL, a byte above 0x7F, `=` and a space before CR
/// are written as `=XX`, and a soft break (`=\r\n`) keeps lines within 75
/// characters (an encoded byte breaks earlier, by the length of the rest
/// of the UTF-8 sequence it would start).
pub fn quoted_printable_encode(string: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = Vec::with_capacity(string.len() * 3);
    let mut line = 0usize;
    let mut i = 0;
    while i < string.len() {
        let c = string[i];
        let next = string.get(i + 1).copied();
        if c == b'\r' && next == Some(b'\n') {
            out.extend_from_slice(b"\r\n");
            i += 2;
            line = 0;
            continue;
        }
        let encode =
            c.is_ascii_control() || c >= 0x80 || c == b'=' || (c == b' ' && next == Some(b'\r'));
        if encode {
            // the line counts the three characters first; a soft break
            // keeps room for the rest of a UTF-8 sequence (a byte above
            // 0xF4 never breaks)
            line += 3;
            let break_line = match c {
                0x00..=0x7f => line > MAX_LINE,
                0x80..=0xdf => line + 3 > MAX_LINE,
                0xe0..=0xef => line + 6 > MAX_LINE,
                0xf0..=0xf4 => line + 9 > MAX_LINE,
                _ => false,
            };
            if break_line {
                out.extend_from_slice(b"=\r\n");
                line = 3;
            }
            out.push(b'=');
            out.push(HEX[usize::from(c >> 4)]);
            out.push(HEX[usize::from(c & 0x0f)]);
        } else {
            if line + 1 > MAX_LINE {
                out.extend_from_slice(b"=\r\n");
                line = 0;
            }
            out.push(c);
            line += 1;
        }
        i += 1;
    }
    out
}
