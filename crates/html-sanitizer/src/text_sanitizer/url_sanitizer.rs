//! Port of Symfony\Component\HtmlSanitizer\TextSanitizer\UrlSanitizer.php:
//! URL checks against the allowed schemes and hosts.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/html-sanitizer TextSanitizer/UrlSanitizer.php

use std::sync::LazyLock;

use regex::bytes::Regex;

use crate::text_sanitizer::built_in;
use crate::uri_string::{self, Components};

/// `DENIED_CHARS_PATTERN`: `BiDi` formatting marks, Unicode whitespace and
/// U+FEFF, matched as UTF-8 byte sequences.
static DENIED_CHARS: LazyLock<Regex> = LazyLock::new(|| {
    built_in(
        r"(?-u)[\t\n\x0B\x0C\r]|\xC2[\x85\xA0]|\xE1\x9A\x80|\xE2\x80[\x80-\x8A\xA8-\xAF]|\xE2\x81[\x9F\xA6-\xA9]|\xE3\x80\x80|\xEF\xBB\xBF",
    )
});

/// `#^[a-z][a-z0-9+.\-]*:#i`.
static SCHEME_PREFIX: LazyLock<Regex> = LazyLock::new(|| built_in(r"(?i-u)^[a-z][a-z0-9+.\-]*:"));

/// `/\s/` without the u modifier: ASCII whitespace.
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| built_in(r"(?-u)[ \t\n\x0B\x0C\r]"));

/// `#^[^/:]*+:#`.
static COLON_IN_FIRST_SEGMENT: LazyLock<Regex> = LazyLock::new(|| built_in(r"(?-u)^[^/:]*:"));

/// `,%(2[1-9A-Fa-f]|[3-7][0-9A-Fa-f]|61|62|64|65|66|7[AB]|5F),`.
static UNRESERVED: LazyLock<Regex> =
    LazyLock::new(|| built_in(r"(?-u)%(2[1-9A-Fa-f]|[3-7][0-9A-Fa-f]|61|62|64|65|66|7[AB]|5F)"));

/// PHP's truthiness of a string: neither `''` nor `'0'`.
fn truthy(value: Option<&str>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != "0")
}

/// `~^(?:https?|ftp|wss?):(?!//[^/])|^///~i`: whether a browser reads
/// another host in the URL than RFC 3986 does.
///
/// Browsers ignore the number of slashes after these schemes, and read
/// `///host` as an authority. So the URL must have exactly the two slashes
/// that RFC 3986 requires.
fn has_ambiguous_authority(input: &str) -> bool {
    if input.starts_with("///") {
        return true;
    }
    input.split_once(':').is_some_and(|(scheme, rest)| {
        ["http", "https", "ftp", "ws", "wss"]
            .iter()
            .any(|special| scheme.eq_ignore_ascii_case(special))
            && !rest
                .strip_prefix("//")
                .is_some_and(|authority| !authority.is_empty() && !authority.starts_with('/'))
    })
}

/// `UrlSanitizer::sanitize()`: the URL when it is valid and its scheme,
/// host and relativity are allowed, with `http` changed to `https` when
/// `force_https` is set; `None` otherwise.
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "mirrors the upstream PHP signature"
)]
pub fn sanitize(
    input: Option<&str>,
    allowed_schemes: Option<&[String]>,
    force_https: bool,
    allowed_hosts: Option<&[String]>,
    allow_relative: bool,
) -> Option<String> {
    let input = input.filter(|i| truthy(Some(i)))?;
    if input.contains('\\') || has_ambiguous_authority(input) {
        return None;
    }
    let mut url = parse(input.as_bytes())?;
    // No scheme and relative not allowed
    if !allow_relative && !truthy(url.scheme.as_deref()) {
        return None;
    }
    // Forbidden scheme
    if let (Some(scheme), Some(allowed)) = (url.scheme.as_deref(), allowed_schemes)
        && truthy(Some(scheme))
        && !allowed.iter().any(|s| s == scheme)
    {
        return None;
    }
    // A view-source URL wraps another URL, which has to pass the same checks.
    if url.scheme.as_deref() == Some("view-source") {
        let nested = input.get("view-source:".len()..).unwrap_or_default();
        if nested
            .get(..12)
            .is_some_and(|p| p.eq_ignore_ascii_case("view-source:"))
        {
            return None;
        }
        let nested = sanitize(
            Some(nested),
            allowed_schemes,
            force_https,
            allowed_hosts,
            allow_relative,
        )?;
        return Some(format!("view-source:{nested}"));
    }
    // If the scheme used is not supposed to have a host, do not check the host
    if !is_hostless_scheme(url.scheme.as_deref()) {
        match url.host.as_deref() {
            // An empty authority is never a valid destination, and the
            // rebuilt URL would have another number of slashes in front of
            // the path, which browsers read as an authority.
            Some("") => return None,
            // Forbidden host
            Some(host) if allowed_hosts.is_some_and(|allowed| !is_allowed_host(host, allowed)) => {
                return None;
            }
            // No host and relative not allowed
            None if !allow_relative => return None,
            _ => {}
        }
    }
    if force_https && url.scheme.as_deref() == Some("http") {
        url.scheme = Some("https".to_owned());
    }
    uri_string::build(&url).ok()
}

/// `UrlSanitizer::parse()`: the URL components, or `None` for a
/// malformed URL or one with denied characters. Bytes that are not UTF-8
/// (after the denied characters check) give `None`.
pub fn parse(url: &[u8]) -> Option<Components> {
    if url.is_empty() || url == b"0" || DENIED_CHARS.is_match(url) {
        return None;
    }
    let url = std::str::from_utf8(url).ok()?;
    let mut url = url.to_owned();
    // Browsers percent-encode spaces in the path, query and fragment.
    if url.contains(' ') {
        if url.starts_with(' ') {
            return None;
        }
        let authority_end = |start: usize| {
            start
                + url[start..]
                    .find(['/', '?', '#'])
                    .unwrap_or(url.len() - start)
        };
        let i = if let Some(i) = url.find("://") {
            authority_end(i + 3)
        } else if url.starts_with("//") {
            authority_end(2)
        } else if SCHEME_PREFIX.is_match(url.as_bytes()) {
            // Hostless scheme (data:, mailto:, …): browsers percent-encode spaces in the query, as
            // in "mailto:a@b.c?subject=Hello World". The whitespace check rejects one in the path.
            url.find('?').unwrap_or(url.len())
        } else {
            0
        };
        url = format!("{}{}", &url[..i], url[i..].replace(' ', "%20"));
    }
    if WHITESPACE.is_match(url.as_bytes()) {
        return None;
    }
    let mut parsed = uri_string::parse(&url).ok()?;
    if let Some(scheme) = &mut parsed.scheme {
        scheme.make_ascii_lowercase();
    }
    // RFC 3986 (section 4.2) forbids a colon in the first path segment
    // without a scheme and an authority: it would be read as a scheme.
    if parsed.scheme.is_none()
        && parsed.host.is_none()
        && COLON_IN_FIRST_SEGMENT.is_match(parsed.path.as_bytes())
    {
        return None;
    }
    if let Some(host) = &parsed.host
        && decode_unreserved_characters(host) != host.as_bytes()
    {
        return None;
    }
    // Denied characters reachable through percent-encoding.
    let hostless = is_hostless_scheme(parsed.scheme.as_deref());
    let parts = [
        (&parsed.user, false),
        (&parsed.pass, false),
        (&parsed.host, false),
        (&Some(parsed.path.clone()), false),
        (&parsed.query, true),
        (&parsed.fragment, true),
    ];
    for (part, query_or_fragment) in parts {
        let Some(part) = part else { continue };
        let mut decoded = uri_string::raw_url_decode(part);
        if hostless && query_or_fragment {
            decoded.retain(|b| !matches!(b, b'\r' | b'\n' | b'\t'));
        }
        if DENIED_CHARS.is_match(&decoded) {
            return None;
        }
    }
    Some(parsed)
}

fn is_hostless_scheme(scheme: Option<&str>) -> bool {
    scheme.is_some_and(|s| {
        matches!(
            s,
            "blob" | "chrome" | "data" | "file" | "geo" | "mailto" | "maps" | "tel" | "sms"
        )
    })
}

/// `isAllowedHost()`: the host ends with the labels of an allowed host.
fn is_allowed_host(host: &str, allowed_hosts: &[String]) -> bool {
    let host = host.to_ascii_lowercase();
    let parts: Vec<&str> = host.split('.').rev().collect();
    allowed_hosts.iter().any(|allowed| {
        let allowed = allowed.to_ascii_lowercase();
        allowed
            .split('.')
            .rev()
            .enumerate()
            .all(|(key, trusted)| parts.get(key) == Some(&trusted))
    })
}

/// `decodeUnreservedCharacters()`: `%XX` of unreserved characters decoded.
fn decode_unreserved_characters(host: &str) -> Vec<u8> {
    UNRESERVED
        .replace_all(host.as_bytes(), |caps: &regex::bytes::Captures<'_>| {
            uri_string::raw_url_decode(std::str::from_utf8(&caps[0]).unwrap_or_default())
        })
        .into_owned()
}
