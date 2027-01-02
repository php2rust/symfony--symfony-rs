//! PHP functions the component calls, on bytes.
//!
//! Upstream: none

/// `ltrim($text, $char)`.
pub fn ltrim(mut text: &[u8], char: u8) -> &[u8] {
    while let Some((&first, rest)) = text.split_first() {
        if first != char {
            break;
        }
        text = rest;
    }
    text
}

/// `rtrim($text, $char)`.
pub fn rtrim(mut text: &[u8], char: u8) -> &[u8] {
    while let Some((&last, rest)) = text.split_last() {
        if last != char {
            break;
        }
        text = rest;
    }
    text
}

/// `str_starts_with(parse_url($url, PHP_URL_SCHEME), $prefix)` when the
/// URL has a scheme.
pub fn scheme_starts_with(url: &[u8], prefix: &[u8]) -> bool {
    php2rs_compatibility_tools::value::url::parse_url(url)
        .and_then(|parts| parts.scheme)
        .is_some_and(|scheme| !scheme.is_empty() && scheme.starts_with(prefix))
}

/// `strtolower($text)`: ASCII only, as PHP 8.
pub fn strtolower(text: &[u8]) -> Vec<u8> {
    text.to_ascii_lowercase()
}

/// `str_replace($from, $to, $text)`.
pub fn str_replace(from: &[u8], to: &[u8], mut text: &[u8]) -> Vec<u8> {
    let mut replaced = Vec::with_capacity(text.len());
    while let Some((&first, rest)) = text.split_first() {
        if let Some(rest) = text.strip_prefix(from).filter(|_| !from.is_empty()) {
            replaced.extend_from_slice(to);
            text = rest;
        } else {
            replaced.push(first);
            text = rest;
        }
    }
    replaced
}
