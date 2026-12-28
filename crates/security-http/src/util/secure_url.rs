//! `OidcDiscovery::isSecureUrl()`, without the `oidc` build feature: the
//! configuration of the security bundle checks URLs with it too.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

/// `OidcDiscovery::isSecureUrl($url)`: whether a URL uses HTTPS or a
/// loopback host.
pub fn is_secure_url(url: &str) -> bool {
    let parts = php2rs_compatibility_tools::value::url::parse_url(url.as_bytes());
    let (scheme, host) = parts.map_or((None, None), |parts| (parts.scheme, parts.host));
    // a scheme is case-insensitive
    if scheme.is_some_and(|scheme| scheme.eq_ignore_ascii_case(b"https")) {
        return true;
    }

    // parse_url() keeps the square brackets around IPv6 hosts
    let host = String::from_utf8_lossy(&host.unwrap_or_default()).to_ascii_lowercase();
    let host = host.trim_matches(['[', ']']);

    // domain names that can be considered secure because DNS resolvers
    // should always return the IP loopback address: RFC 6761, Section 6.3
    matches!(host, "localhost" | "127.0.0.1" | "::1") || host.ends_with(".localhost")
}
