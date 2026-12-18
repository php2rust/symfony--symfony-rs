//! `Symfony\Component\Tui\Widget\Util\StringUtils`: general-purpose string
//! utilities for terminal input handling.
//!
//! Upstream: symfony/tui Widget/Util/StringUtils.php

/// Check if the input data contains control characters (C0 controls + DEL).
///
/// Only checks for ASCII control characters (0x00-0x1F and 0x7F). Does NOT
/// check for C1 control characters (U+0080-U+009F) at the byte level,
/// because bytes 0x80-0x9F are valid UTF-8 continuation bytes used in
/// multi-byte characters like emojis (e.g. 😀 = `\xF0\x9F\x98\x80`).
#[must_use]
pub fn has_control_chars(data: &[u8]) -> bool {
    data.iter().any(|&code| code < 32 || code == 0x7f)
}

/// The length of the well-formed UTF-8 sequence at the start of `bytes`, if
/// one starts there: the first group of the pattern of `sanitizeUtf8()`.
fn well_formed_sequence(bytes: &[u8]) -> Option<usize> {
    let tail = |b: Option<&u8>| b.is_some_and(|b| (0x80..=0xbf).contains(b));
    let (first, second) = (*bytes.first()?, bytes.get(1)?);
    let (len, second_ok) = match first {
        0xc2..=0xdf => (2, tail(Some(second))),
        0xe0 => (3, (0xa0..=0xbf).contains(second)),
        0xe1..=0xec | 0xee | 0xef => (3, tail(Some(second))),
        0xed => (3, (0x80..=0x9f).contains(second)),
        0xf0 => (4, (0x90..=0xbf).contains(second)),
        0xf1..=0xf3 => (4, tail(Some(second))),
        0xf4 => (4, (0x80..=0x8f).contains(second)),
        _ => return None,
    };
    (second_ok && (2..len).all(|at| tail(bytes.get(at)))).then_some(len)
}

/// Sanitize a string by removing invalid UTF-8 byte sequences.
#[must_use]
pub fn sanitize_utf8(value: &[u8]) -> Vec<u8> {
    if std::str::from_utf8(value).is_ok() {
        return value.to_vec();
    }

    // Keep the well-formed multibyte sequences and drop every other non-ASCII byte. iconv() with //IGNORE would return false on a sequence cut at the end of the string, or on any invalid byte with musl.
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while let Some(&byte) = value.get(i) {
        if byte < 0x80 {
            out.push(byte);
            i += 1;
        } else if let Some(len) = well_formed_sequence(&value[i..]) {
            out.extend_from_slice(&value[i..i + len]);
            i += len;
        } else {
            i += 1;
        }
    }
    out
}

/// Strip terminal-escape introducer bytes from untrusted text.
///
/// Removes C0 controls (except TAB and LF), DEL, and the UTF-8 encoding of
/// C1 controls (`\xc2[\x80-\x9f]`). Prevents terminal-escape injection by
/// removing the introducer bytes (ESC, BEL, 8-bit CSI); any payload bytes
/// that followed survive as visible literal text.
///
/// Pass well-formed UTF-8 (run it through [`sanitize_utf8()`] first). The
/// replacement is single-pass, so on malformed input removing a control byte
/// between a lone 0xC2 and a following 0x80-0x9F byte would splice them into
/// a C1 introducer that then survives; `sanitize_utf8()` drops such stray
/// bytes, which is why every caller here sanitizes first.
#[must_use]
pub fn strip_control_bytes(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while let Some(&byte) = value.get(i) {
        if (byte < 0x20 && byte != b'\t' && byte != b'\n') || byte == 0x7f {
            i += 1;
        } else if byte == 0xc2
            && value
                .get(i + 1)
                .is_some_and(|next| (0x80..=0x9f).contains(next))
        {
            i += 2;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    out
}

/// The match of `/\x1b\[(?|(\d+);5u|27;5;(\d+)~)/` at the start of `bytes`:
/// its length and the code point group.
fn ctrl_letter_key(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let rest = bytes.strip_prefix(b"\x1b[")?;
    let digits = |s: &[u8]| s.iter().take_while(|b| b.is_ascii_digit()).count();

    let len = digits(rest);
    if len > 0 && rest[len..].starts_with(b";5u") {
        return Some((2 + len + 3, &rest[..len]));
    }

    let after = rest.strip_prefix(b"27;5;")?;
    let len = digits(after);
    (len > 0 && after[len..].starts_with(b"~")).then(|| (2 + 5 + len + 1, &after[..len]))
}

/// Decode the Ctrl+letter keys of a paste back to their control bytes.
///
/// A tmux popup whose program enabled modifyOtherKeys mode 2, like a nested
/// tmux client, sends the control bytes of a paste as Ctrl+letter keys: a
/// newline arrives as ESC [ 27 ; 5 ; 106 ~, or as ESC [ 106 ; 5 u with
/// extended-keys-format=csi-u. Stripping the ESC would otherwise leave the
/// rest of the sequence, like "[106;5u", in the text.
#[must_use]
pub fn decode_ctrl_letter_keys(value: &[u8]) -> Vec<u8> {
    if !value.windows(2).any(|w| w == b"\x1b[") {
        return value.to_vec();
    }

    let mut out = Vec::with_capacity(value.len());
    let mut i = 0;
    while i < value.len() {
        let Some((len, codepoint)) = ctrl_letter_key(&value[i..]) else {
            out.push(value[i]);
            i += 1;
            continue;
        };
        match crate::php::php_int(codepoint) {
            code @ 97..=122 => out.push(u8::try_from(code - 96).unwrap_or_default()),
            code @ 65..=90 => out.push(u8::try_from(code - 64).unwrap_or_default()),
            _ => out.extend_from_slice(&value[i..i + len]),
        }
        i += len;
    }
    out
}
