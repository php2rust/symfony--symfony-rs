//! The PHP functions `HtmlErrorRenderer` and its views call that
//! php-value does not offer in the form they need: `htmlspecialchars()`
//! with `ENT_COMPAT | ENT_SUBSTITUTE`, `strip_tags()` on the renderer's
//! own markup, `nl2br()`, `var_export()` of a scalar, `mb_strlen()`,
//! `trim()` and `strtr()` with pairs. Written from the PHP manual; the pages they build are
//! compared with PHP's in `tests/data/html_renderer.json`.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;

/// `htmlspecialchars($string, ENT_COMPAT | ENT_SUBSTITUTE, $charset)`:
/// `& " < >` as references (`'` is kept). With a UTF-8 charset each
/// invalid sequence becomes U+FFFD; other charsets are single-byte.
pub fn escape(text: &[u8], charset: &str) -> Vec<u8> {
    let utf8 = charset.eq_ignore_ascii_case("utf-8") || charset.eq_ignore_ascii_case("utf8");
    let mut out = Vec::with_capacity(text.len());
    let push = |bytes: &[u8], out: &mut Vec<u8>| {
        for &b in bytes {
            match b {
                b'&' => out.extend_from_slice(b"&amp;"),
                b'"' => out.extend_from_slice(b"&quot;"),
                b'<' => out.extend_from_slice(b"&lt;"),
                b'>' => out.extend_from_slice(b"&gt;"),
                b => out.push(b),
            }
        }
    };
    if !utf8 {
        push(text, &mut out);
        return out;
    }
    for chunk in text.utf8_chunks() {
        push(chunk.valid().as_bytes(), &mut out);
        if !chunk.invalid().is_empty() {
            out.extend_from_slice("\u{FFFD}".as_bytes());
        }
    }
    out
}

/// `strip_tags($html)` for markup whose text is escaped: everything from
/// a `<` to its `>` (outside quotes) is dropped.
pub fn strip_tags(html: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(html.len());
    let mut in_tag = false;
    let mut quote = None;
    for &b in html {
        if in_tag {
            match quote {
                Some(q) if b == q => quote = None,
                None if b == b'"' || b == b'\'' => quote = Some(b),
                None if b == b'>' => in_tag = false,
                Some(_) | None => {}
            }
        } else if b == b'<' {
            in_tag = true;
        } else {
            out.push(b);
        }
    }
    out
}

/// `nl2br($text)`: `<br />` before each `\r\n`, `\n\r`, `\n` and `\r`.
pub fn nl2br(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        let b = text[i];
        if b == b'\n' || b == b'\r' {
            out.extend_from_slice(b"<br />");
            out.push(b);
            if let Some(&next) = text.get(i + 1)
                && (next == b'\n' || next == b'\r')
                && next != b
            {
                out.push(next);
                i += 1;
            }
        } else {
            out.push(b);
        }
        i += 1;
    }
    out
}

/// `var_export($value, true)` of a scalar or null.
pub fn var_export_scalar(value: &Value) -> Vec<u8> {
    match value {
        Value::Null => b"NULL".to_vec(),
        Value::Bool(true) => b"true".to_vec(),
        Value::Bool(false) => b"false".to_vec(),
        Value::Int(i) => i.to_string().into_bytes(),
        Value::Float(f) => {
            php2rs_compatibility_tools::value::numeric::var_export_float(*f).into_bytes()
        }
        Value::String(s) => {
            let mut out = vec![b'\''];
            for &b in s.as_bytes() {
                if b == b'\\' || b == b'\'' {
                    out.push(b'\\');
                }
                out.push(b);
            }
            out.push(b'\'');
            out
        }
        Value::Array(_) | Value::Object(_) | Value::Resource(_) => Vec::new(),
    }
}

/// `mb_strlen($text)` of UTF-8 text.
pub fn mb_strlen(text: &[u8]) -> usize {
    text.iter().filter(|b| !(0x80..0xc0).contains(*b)).count()
}

/// `trim($text)`: `" \t\n\r\0\x0B"` off both ends.
pub fn trim(text: &[u8]) -> &[u8] {
    let blank = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0 | 0x0b);
    let start = text.iter().position(|b| !blank(b)).unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|b| !blank(b))
        .map_or(start, |i| i + 1);
    &text[start..end.max(start)]
}

/// `str_replace($search, $replace, $subject)`.
pub fn str_replace(subject: &[u8], search: &[u8], replace: &[u8]) -> Vec<u8> {
    if search.is_empty() {
        return subject.to_vec();
    }
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        if subject[i..].starts_with(search) {
            out.extend_from_slice(replace);
            i += search.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}

/// PHP's truthiness of a string: neither `""` nor `"0"`.
pub fn string_is_truthy(text: &[u8]) -> bool {
    !text.is_empty() && text != b"0"
}

/// `strtr($subject, $pairs)`: at each position the longest matching key
/// is replaced, and replaced text is not searched again.
pub fn strtr(subject: &[u8], pairs: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut out = Vec::with_capacity(subject.len());
    let mut i = 0;
    while i < subject.len() {
        let found = pairs
            .iter()
            .filter(|(from, _)| !from.is_empty() && subject[i..].starts_with(from))
            .max_by_key(|(from, _)| from.len());
        if let Some((from, to)) = found {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(subject[i]);
            i += 1;
        }
    }
    out
}
