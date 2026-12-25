//! PHP string functions the bridge's formatters use.
//!
//! Upstream: none

/// `strtr($subject, $pairs)`: at each position the longest key that
/// matches is replaced; replaced text is not searched again. An empty key
/// is ignored.
pub fn strtr(subject: &str, pairs: &[(String, String)]) -> String {
    let mut pairs: Vec<&(String, String)> = pairs.iter().filter(|(k, _)| !k.is_empty()).collect();
    pairs.sort_by_key(|a| std::cmp::Reverse(a.0.len()));
    let mut out = String::with_capacity(subject.len());
    let mut rest = subject;
    'outer: while !rest.is_empty() {
        for (key, value) in &pairs {
            if let Some(after) = rest.strip_prefix(key.as_str()) {
                out.push_str(value);
                rest = after;
                continue 'outer;
            }
        }
        let mut chars = rest.chars();
        if let Some(c) = chars.next() {
            out.push(c);
        }
        rest = chars.as_str();
    }
    out
}

/// `sprintf($format, $value)` for a format of `%s` conversions with an
/// optional `-` flag and width (`'%-9s'`), and `%%`. Another conversion
/// gives `None`.
pub fn sprintf_s(format: &str, value: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = format;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        let spec = &rest[at + 1..];
        if let Some(after) = spec.strip_prefix('%') {
            out.push('%');
            rest = after;
            continue;
        }
        let (left, spec) = spec.strip_prefix('-').map_or((false, spec), |s| (true, s));
        let digits = spec.bytes().take_while(u8::is_ascii_digit).count();
        let width: usize = spec[..digits].parse().unwrap_or(0);
        let after = spec[digits..].strip_prefix('s')?;
        let pad = " ".repeat(width.saturating_sub(value.len()));
        if left {
            out.push_str(value);
            out.push_str(&pad);
        } else {
            out.push_str(&pad);
            out.push_str(value);
        }
        rest = after;
    }
    out.push_str(rest);
    Some(out)
}

/// `rtrim($s)`: without trailing `" \t\n\r\0\x0B"`.
pub fn rtrim(s: &str) -> &str {
    s.trim_end_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// `/^("""|")(.*)\1$/sD`: what is between the quotes, or `$s` without any.
pub fn unquote(s: &str) -> &str {
    ["\"\"\"", "\""]
        .into_iter()
        .find_map(|quote| s.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(s)
}
