//! Port of Symfony\Component\HtmlSanitizer\TextSanitizer\StringSanitizer.php:
//! lower-casing names and encoding text for HTML.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer TextSanitizer/StringSanitizer.php

/// `htmlLower($string)`: `strtolower()`, ASCII letters only.
pub fn html_lower(string: &str) -> String {
    string.to_ascii_lowercase()
}

/// `encodeHtmlEntities($string)`: `htmlspecialchars()` with
/// `ENT_QUOTES | ENT_SUBSTITUTE` (invalid UTF-8 becomes U+FFFD), then
/// upstream's replacements: `"` as `&#34;`; `+`, `=`, `@`, the backtick
/// and their full-width forms as numeric references.
pub fn encode_html_entities(string: &[u8]) -> String {
    let text = String::from_utf8_lossy(string);
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&#34;"),
            '\'' => out.push_str("&#039;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '+' => out.push_str("&#43;"),
            '=' => out.push_str("&#61;"),
            '@' => out.push_str("&#64;"),
            '`' => out.push_str("&#96;"),
            '\u{FF1C}' => out.push_str("&#xFF1C;"),
            '\u{FF1E}' => out.push_str("&#xFF1E;"),
            '\u{FF0B}' => out.push_str("&#xFF0B;"),
            '\u{FF1D}' => out.push_str("&#xFF1D;"),
            '\u{FF20}' => out.push_str("&#xFF20;"),
            '\u{FF40}' => out.push_str("&#xFF40;"),
            c => out.push(c),
        }
    }
    out
}
