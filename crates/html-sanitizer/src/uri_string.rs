//! Port of the part of league/uri-interfaces 7.8.0 (MIT,
//! copyright (c) 2015 ignace nyamagana butera) that the URL sanitizer
//! calls: `UriString::parse()` and `UriString::build()`, with the host
//! check of `HostRecord::from()` (IPv4, IPv6 with a link-local zone,
//! `IPvFuture`, registered names, and IDN hosts through UTS #46 as
//! `IdnConverter::toAsciiOrFail()` with its IDNA2008 options).
//!
//! The host keeps the form it was given (`HostRecord::$value`); the
//! conversion to ASCII only checks it. Parse and build errors are
//! [`SyntaxError`]s with upstream's messages.
//!
//! Version 7.8.0 is the one symfony/html-sanitizer's `UrlSanitizerTest`
//! expects: 7.8.1 rejects every relative path with a colon in its first
//! segment (`:a`), where 7.8.0 rejects it only when a `/` follows.
//!
//! Upstream: none

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

/// `League\Uri\Exceptions\SyntaxError`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError(pub String);

impl fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SyntaxError {}

/// The component map `UriString::parse()` returns: every component, an
/// undefined one `None`, the path never undefined.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Components {
    pub scheme: Option<String>,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub host: Option<String>,
    pub port: Option<u64>,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

/// `UriString::parse($uri)`: the RFC 3986 components.
///
/// # Errors
///
/// A [`SyntaxError`] for control characters or whitespace, an invalid
/// scheme, a first path segment with `:` and no scheme or authority, an
/// invalid port or host.
#[expect(clippy::too_many_lines, reason = "one upstream method")]
pub fn parse(uri: &str) -> Result<Components, SyntaxError> {
    let mut components = Components::default();
    // URI_SHORTCUTS
    match uri {
        "" => return Ok(components),
        "#" => {
            components.fragment = Some(String::new());
            return Ok(components);
        }
        "?" => {
            components.query = Some(String::new());
            return Ok(components);
        }
        "?#" => {
            components.query = Some(String::new());
            components.fragment = Some(String::new());
            return Ok(components);
        }
        "/" => {
            components.path = "/".into();
            return Ok(components);
        }
        "//" => {
            components.host = Some(String::new());
            return Ok(components);
        }
        "///" => {
            components.host = Some(String::new());
            components.path = "/".into();
            return Ok(components);
        }
        _ => {}
    }

    // containsRfc3987Chars(): no control character, DEL or whitespace
    if uri
        .bytes()
        .any(|b| b < 0x20 || b == 0x7f || b == b' ' || b == 0x0b)
    {
        return Err(SyntaxError(format!(
            "The uri `{uri}` contains invalid characters"
        )));
    }

    if let Some(fragment) = uri.strip_prefix('#') {
        components.fragment = Some(fragment.to_owned());
        return Ok(components);
    }
    if let Some(partial) = uri.strip_prefix('?') {
        match partial.split_once('#') {
            Some((query, fragment)) => {
                components.query = Some(query.to_owned());
                components.fragment = Some(fragment.to_owned());
            }
            None => components.query = Some(partial.to_owned()),
        }
        return Ok(components);
    }

    // REGEXP_URI_PARTS (RFC 3986, appendix B)
    let mut rest = uri;
    let scheme = match rest.find([':', '/', '?', '#']) {
        Some(at) if at > 0 && rest.as_bytes()[at] == b':' => {
            let scheme = &rest[..at];
            rest = &rest[at + 1..];
            Some(scheme)
        }
        _ => None,
    };
    let authority = match rest.strip_prefix("//") {
        Some(after) => {
            let end = after.find(['/', '?', '#']).unwrap_or(after.len());
            rest = &after[end..];
            Some(&after[..end])
        }
        None => None,
    };
    let path_end = rest.find(['?', '#']).unwrap_or(rest.len());
    let path = &rest[..path_end];
    rest = &rest[path_end..];
    let (query, fragment) = match rest.strip_prefix('?') {
        Some(after) => match after.split_once('#') {
            Some((query, fragment)) => (Some(query), Some(fragment)),
            None => (Some(after), None),
        },
        None => (None, rest.strip_prefix('#')),
    };

    if let Some(scheme) = scheme
        && !is_scheme(scheme)
    {
        return Err(SyntaxError(format!(
            "The uri `{uri}` contains an invalid scheme"
        )));
    }
    if scheme.is_none() && authority.is_none() {
        // REGEXP_INVALID_PATH `^(([^/]*):)(.*)?/`: a ":" before the first
        // "/", and a "/".
        let first_segment = path.split('/').next().unwrap_or_default();
        if first_segment.contains(':') && path.contains('/') {
            return Err(SyntaxError(format!(
                "The uri `{uri}` contains an invalid path."
            )));
        }
    }

    if let Some(authority) = authority {
        let (user, pass, host, port) = parse_authority(authority)?;
        components.user = user;
        components.pass = pass;
        components.host = Some(host);
        components.port = port;
    }
    components.scheme = scheme.map(str::to_owned);
    path.clone_into(&mut components.path);
    components.query = query.map(str::to_owned);
    components.fragment = fragment.map(str::to_owned);
    Ok(components)
}

/// `REGEXP_URI_SCHEME`: a letter, then letters, digits, `+`, `.` and `-`.
fn is_scheme(scheme: &str) -> bool {
    let mut bytes = scheme.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_alphabetic())
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
}

type Authority = (Option<String>, Option<String>, String, Option<u64>);

/// `parseAuthority($authority)` of a defined authority: the user, the
/// password, the host and the port.
fn parse_authority(authority: &str) -> Result<Authority, SyntaxError> {
    if authority.is_empty() {
        return Ok((None, None, String::new(), None));
    }
    let (user, pass, host_port) = match authority.split_once('@') {
        Some((user_info, host_port)) => match user_info.split_once(':') {
            Some((user, pass)) => (Some(user.to_owned()), Some(pass.to_owned()), host_port),
            None => (Some(user_info.to_owned()), None, host_port),
        },
        None => (None, None, authority),
    };
    let (host, port) = split_host_port(host_port);
    let port = filter_port(port)?;
    let host = filter_host(host)?;
    Ok((user, pass, host, port))
}

/// `REGEXP_HOST_PORT`: `\[.*\]` (the longest that leaves nothing or a
/// `:` part) or `[^:]*`, then an optional `:` and the port.
fn split_host_port(host_port: &str) -> (&str, &str) {
    if host_port.starts_with('[') {
        for (at, _) in host_port
            .match_indices(']')
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
        {
            let rest = &host_port[at + 1..];
            if rest.is_empty() {
                return (host_port, "");
            }
            if let Some(port) = rest.strip_prefix(':') {
                return (&host_port[..=at], port);
            }
        }
    }
    match host_port.split_once(':') {
        Some((host, port)) => (host, port),
        None => (host_port, ""),
    }
}

/// `filterPort($port)`: digits only, as `(int) $port` (a value past
/// `PHP_INT_MAX` is `PHP_INT_MAX`).
fn filter_port(port: &str) -> Result<Option<u64>, SyntaxError> {
    if port.is_empty() {
        return Ok(None);
    }
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SyntaxError(format!("The port `{port}` is invalid")));
    }
    let max = u64::try_from(i64::MAX).unwrap_or(u64::MAX);
    Ok(Some(port.parse::<u64>().map_or(max, |p| p.min(max))))
}

/// `filterHost($host)`: the host as given, when `HostRecord::from()`
/// accepts it.
fn filter_host(host: &str) -> Result<String, SyntaxError> {
    if is_valid_host(host) {
        Ok(host.to_owned())
    } else {
        Err(SyntaxError(format!(
            "Host `{host}` is invalid : the IP host is malformed"
        )))
    }
}

/// Whether `HostRecord::from($host)` accepts a host.
pub fn is_valid_host(host: &str) -> bool {
    if host.is_empty() || host.parse::<Ipv4Addr>().is_ok() {
        return true;
    }
    if let Some(inner) = host.strip_prefix('[') {
        let Some(ip_host) = inner.strip_suffix(']') else {
            return false;
        };
        if let Some(version) = ip_future_version(ip_host) {
            return !matches!(version, '4' | '6');
        }
        return is_valid_ipv6_hostname(ip_host);
    }
    let decoded = raw_url_decode(host);
    // REGEXP_NON_ASCII_PATTERN
    let ascii = decoded.iter().all(|b| (0x20..=0x7f).contains(b));
    if ascii {
        return is_registered_name(&String::from_utf8_lossy(&decoded).to_ascii_lowercase());
    }
    // REGEXP_INVALID_HOST_CHARS
    if decoded
        .iter()
        .any(|b| matches!(b, b':' | b'/' | b'?' | b'#' | b'[' | b']' | b'@' | b' '))
    {
        return false;
    }
    // IdnConverter::toAsciiOrFail() decodes the host once more.
    let Ok(domain_name) = String::from_utf8(raw_url_decode(&String::from_utf8_lossy(&decoded)))
    else {
        return false;
    };
    idn_to_ascii(&domain_name).is_some()
}

/// `REGEXP_IP_FUTURE`: `v<hex>+.` then unreserved, sub-delims or `:`;
/// the last hexadecimal digit of the version.
fn ip_future_version(host: &str) -> Option<char> {
    let rest = host.strip_prefix(['v', 'V'])?;
    let hex = rest.chars().take_while(char::is_ascii_hexdigit).count();
    if hex == 0 {
        return None;
    }
    let tail = rest[hex..].strip_prefix('.')?;
    let valid = !tail.is_empty()
        && tail.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(
                    b,
                    b'_' | b'~'
                        | b'-'
                        | b'.'
                        | b'!'
                        | b'$'
                        | b'&'
                        | b'\''
                        | b'('
                        | b')'
                        | b'*'
                        | b'+'
                        | b','
                        | b';'
                        | b'='
                        | b':'
                )
        });
    valid.then(|| rest[..hex].chars().last()).flatten()
}

/// `isValidIpv6Hostname($host)`: an IPv6 address, or a link-local one
/// (`fe80::/10`'s first 16 bits) with a zone of ASCII and no gen-delims.
fn is_valid_ipv6_hostname(host: &str) -> bool {
    let Some((ipv6, scope)) = host.split_once('%') else {
        return host.parse::<Ipv6Addr>().is_ok();
    };
    let scope = raw_url_decode(&format!("%{scope}"));
    let Ok(address) = ipv6.parse::<Ipv6Addr>() else {
        return false;
    };
    !scope.iter().any(|b| !(0x20..=0x7f).contains(b))
        && !scope
            .iter()
            .any(|b| matches!(b, b':' | b'/' | b'?' | b'#' | b'[' | b']' | b'@' | b' '))
        && address.octets().starts_with(&[0xfe, 0x80])
}

/// `REGEXP_REGISTERED_NAME`: unreserved characters, sub-delims, dots and
/// `%XX` only.
fn is_registered_name(host: &str) -> bool {
    let bytes = host.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%' {
            if bytes.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && bytes.get(i + 2).is_some_and(u8::is_ascii_hexdigit)
            {
                i += 3;
                continue;
            }
            return false;
        }
        let allowed = b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'_' | b'~'
                    | b'-'
                    | b'.'
                    | b'!'
                    | b'$'
                    | b'&'
                    | b'\''
                    | b'('
                    | b')'
                    | b'*'
                    | b'+'
                    | b','
                    | b';'
                    | b'='
            );
        if !allowed {
            return false;
        }
        i += 1;
    }
    true
}

/// `idn_to_ascii($domain, IDNA_NONTRANSITIONAL_TO_ASCII | IDNA_CHECK_BIDI
/// | IDNA_USE_STD3_RULES | IDNA_CHECK_CONTEXTJ, INTL_IDNA_VARIANT_UTS46)`
/// without errors (`Option::forIDNA2008Ascii()`).
fn idn_to_ascii(domain: &str) -> Option<String> {
    use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
    Uts46::new()
        .to_ascii(
            domain.as_bytes(),
            AsciiDenyList::STD3,
            Hyphens::CheckFirstLast,
            DnsLength::Verify,
        )
        .ok()
        .map(std::borrow::Cow::into_owned)
}

fn hex_value(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// `rawurldecode($string)`: `%XX` decoded, `+` kept.
pub fn raw_url_decode(string: &str) -> Vec<u8> {
    let bytes = string.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let (Some(h), Some(l)) = (
                bytes.get(i + 1).copied().and_then(hex_value),
                bytes.get(i + 2).copied().and_then(hex_value),
            )
        {
            out.push(h * 16 + l);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

/// `UriString::build($components)`: the URI string.
///
/// # Errors
///
/// A [`SyntaxError`] for a user, password or port without a host, a
/// path that does not start with `/` after an authority, a path that
/// starts with `//` without one, and a first path segment with `:`
/// without a scheme or an authority.
pub fn build(components: &Components) -> Result<String, SyntaxError> {
    let authority = build_authority(components)?;
    let scheme = components.scheme.as_deref();
    let path = components.path.as_str();
    // validateComponents()
    if authority.is_some() {
        if !path.is_empty() && !path.starts_with('/') {
            return Err(SyntaxError(
                "If an authority is present the path must be empty or start with a `/`.".into(),
            ));
        }
    } else if !path.is_empty() {
        if path.starts_with("//") {
            return Err(SyntaxError(format!(
                "If there is no authority the path `{path}` cannot start with a `//`."
            )));
        }
        if scheme.is_none()
            && let Some(pos) = path.find(':')
            && !path[..pos].contains('/')
        {
            return Err(SyntaxError(
                "In absence of a scheme and an authority the first path segment cannot contain a colon (\":\") character.".into(),
            ));
        }
    }
    let mut uri = String::new();
    if let Some(scheme) = scheme {
        uri.push_str(scheme);
        uri.push(':');
    }
    if let Some(authority) = authority {
        uri.push_str("//");
        uri.push_str(&authority);
    }
    uri.push_str(path);
    if let Some(query) = &components.query {
        uri.push('?');
        uri.push_str(query);
    }
    if let Some(fragment) = &components.fragment {
        uri.push('#');
        uri.push_str(fragment);
    }
    Ok(uri)
}

/// `buildAuthority($components)`.
fn build_authority(components: &Components) -> Result<Option<String>, SyntaxError> {
    let Some(host) = &components.host else {
        if components.user.is_some() || components.pass.is_some() {
            return Err(SyntaxError(
                "The user info component must not be set if the host is not defined.".into(),
            ));
        }
        if components.port.is_some() {
            return Err(SyntaxError(
                "The port component must not be set if the host is not defined.".into(),
            ));
        }
        return Ok(None);
    };
    let mut authority = String::new();
    // $userInfo = $user ?? null; with a password, $userInfo .= ':'.$pass
    let user_info = match (&components.user, &components.pass) {
        (user, Some(pass)) => Some(format!("{}:{pass}", user.as_deref().unwrap_or_default())),
        (Some(user), None) => Some(user.clone()),
        (None, None) => None,
    };
    if let Some(user_info) = user_info {
        authority.push_str(&user_info);
        authority.push('@');
    }
    authority.push_str(host);
    if let Some(port) = components.port {
        authority.push(':');
        authority.push_str(&port.to_string());
    }
    Ok(Some(authority))
}
