//! Port of Symfony\Component\BrowserKit\CookieJar.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit CookieJar.php

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, net};

use crate::cookie::Cookie;
use crate::php;
use crate::response::Response;

/// A PHP array of `V`: keys in insertion order, numeric strings as
/// integers.
#[derive(Debug, Clone)]
struct Keyed<V>(Vec<(Key, V)>);

impl<V> Default for Keyed<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<V: Default> Keyed<V> {
    fn entry(&mut self, key: &str) -> &mut V {
        let key = Key::from(key);
        let at = if let Some(at) = self.0.iter().position(|(k, _)| *k == key) {
            at
        } else {
            self.0.push((key, V::default()));
            self.0.len() - 1
        };
        &mut self.0[at].1
    }
}

impl<V> Keyed<V> {
    fn get(&self, key: &str) -> Option<&V> {
        let key = Key::from(key);
        self.0.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn get_mut(&mut self, key: &str) -> Option<&mut V> {
        let key = Key::from(key);
        self.0.iter_mut().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn remove(&mut self, key: &str) {
        let key = Key::from(key);
        self.0.retain(|(k, _)| *k != key);
    }

    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

type NamedCookies = Keyed<Cookie>;
type PathCookies = Keyed<NamedCookies>;

/// The key as the string `foreach` gives (an integer key as its digits).
fn text(key: &Key) -> String {
    String::from_utf8_lossy(&key.bytes()).into_owned()
}

/// PHP's truthiness of an array key.
fn truthy(key: &Key) -> bool {
    match key {
        Key::Int(i) => *i != 0,
        Key::Str(s) => !s.is_empty(),
    }
}

/// `CookieJar`: the cookies of a browser, by domain, path and name.
#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    cookie_jar: Keyed<PathCookies>,
}

impl CookieJar {
    /// `new CookieJar()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `set($cookie)`.
    pub fn set(&mut self, cookie: Cookie) {
        let named = self
            .cookie_jar
            .entry(&normalize_domain(cookie.get_domain()))
            .entry(cookie.get_path());
        let name = Key::from(cookie.get_name());
        match named.0.iter_mut().find(|(k, _)| *k == name) {
            Some((_, slot)) => *slot = cookie,
            None => named.0.push((name, cookie)),
        }
    }

    /// `get($name, $path, $domain)`: the most specific cookie named `name`
    /// that `path` and `domain` (any, when `None`) match.
    ///
    /// When there are several cookies with the same name and path, but on
    /// different domains, the first one set wins.
    pub fn get(&mut self, name: &str, path: &str, domain: Option<&str>) -> Option<Cookie> {
        self.flush_expired_cookies();

        let domain = domain.map(normalize_domain);
        let mut found: Option<&Cookie> = None;
        for (cookie_domain, path_cookies) in &self.cookie_jar.0 {
            if let Some(domain) = domain.as_deref().filter(|d| php::truthy_str(d))
                && truthy(cookie_domain)
            {
                let cookie_domain = format!(".{}", text(cookie_domain).trim_start_matches('.'));
                if !format!(".{domain}").ends_with(&cookie_domain) {
                    continue;
                }
            }

            for (cookie_path, named_cookies) in &path_cookies.0 {
                let Some(cookie) = named_cookies.get(name) else {
                    continue;
                };
                if let Some(domain) = domain.as_deref().filter(|d| php::truthy_str(d))
                    && cookie.is_host_only()
                    && domain.trim_start_matches('.') != normalize_domain(cookie.get_domain())
                {
                    continue;
                }
                if !path_matches(&text(cookie_path), path) {
                    continue;
                }
                if found.is_none_or(|other| is_more_specific(cookie, other)) {
                    found = Some(cookie);
                }
            }
        }
        found.cloned()
    }

    /// `expire($name, $path, $domain)`: removes the cookie; with no domain,
    /// from each domain.
    pub fn expire(&mut self, name: &str, path: Option<&str>, domain: Option<&str>) {
        let path = path.unwrap_or("/");
        let domains: Vec<String> = match domain.filter(|d| php::truthy_str(d)) {
            // an empty domain means any domain
            // this should never happen but it allows for a better BC
            None => self.cookie_jar.0.iter().map(|(k, _)| text(k)).collect(),
            Some(domain) => vec![normalize_domain(domain)],
        };
        for domain in domains {
            let Some(path_cookies) = self.cookie_jar.get_mut(&domain) else {
                continue;
            };
            if let Some(named) = path_cookies.get_mut(path) {
                named.remove(name);
                if named.is_empty() {
                    path_cookies.remove(path);
                }
            }
            if path_cookies.is_empty() {
                self.cookie_jar.remove(&domain);
            }
        }
    }

    /// `clear()`.
    pub fn clear(&mut self) {
        self.cookie_jar = Keyed::default();
    }

    /// `updateFromSetCookie($setCookies, $uri)`: sets the cookies of
    /// `Set-Cookie` header values, which may each hold several cookies
    /// separated by commas. Cookies that are not valid are ignored.
    pub fn update_from_set_cookie(&mut self, set_cookies: &[String], uri: Option<&str>) {
        let mut cookies: Vec<String> = Vec::new();
        for cookie in set_cookies {
            for (i, part) in cookie.split(',').enumerate() {
                match cookies.last_mut() {
                    Some(last) if i != 0 && !starts_with_token(part) => {
                        last.push(',');
                        last.push_str(part);
                    }
                    _ => cookies.push(part.trim_start_matches(is_ltrim_space).to_owned()),
                }
            }
        }

        let host = uri
            .and_then(php::parse_url)
            .and_then(|p| php::part(p.host.as_ref()));

        for cookie in cookies {
            // invalid cookies are just ignored (`InvalidArgumentException`;
            // the only other error, an expiration time that is not a
            // timestamp, cannot come from fromString(), which writes it)
            if let Ok(cookie) = Cookie::from_string(&cookie, uri)
                && host
                    .as_deref()
                    .is_none_or(|host| domain_matches(host, cookie.get_domain()))
            {
                self.set(cookie);
            }
        }
    }

    /// `updateFromResponse($response, $uri)`: the `Set-Cookie` headers of
    /// `response`.
    pub fn update_from_response(&mut self, response: &Response, uri: Option<&str>) {
        self.update_from_set_cookie(&response.get_header_values("Set-Cookie"), uri);
    }

    /// `all()`: the cookies that have not expired.
    pub fn all(&mut self) -> Vec<Cookie> {
        self.flush_expired_cookies();
        self.cookie_jar
            .0
            .iter()
            .flat_map(|(_, paths)| paths.0.iter())
            .flat_map(|(_, named)| named.0.iter())
            .map(|(_, cookie)| cookie.clone())
            .collect()
    }

    /// `allValues($uri)`: the values of the cookies sent to `uri`, by name.
    pub fn all_values(&mut self, uri: &str) -> PhpArray {
        self.values(uri, false)
    }

    /// `allRawValues($uri)`: the raw values of the cookies sent to `uri`,
    /// by name.
    pub fn all_raw_values(&mut self, uri: &str) -> PhpArray {
        self.values(uri, true)
    }

    /// `allValues($uri, $returnsRawValue)`.
    pub fn values(&mut self, uri: &str, returns_raw_value: bool) -> PhpArray {
        self.flush_expired_cookies();

        let parts = php::parse_url(uri);
        let host = parts
            .as_ref()
            .and_then(|p| php::part(p.host.as_ref()))
            .map_or_else(String::new, |host| normalize_domain(&host));
        let request_path = parts
            .as_ref()
            .and_then(|p| php::part(p.path.as_ref()))
            .unwrap_or_else(|| "/".to_owned());
        let scheme = parts.as_ref().and_then(|p| php::part(p.scheme.as_ref()));

        let mut cookies: Vec<(Key, &Cookie)> = Vec::new();
        for (domain, path_cookies) in &self.cookie_jar.0 {
            if truthy(domain) {
                let domain = format!(".{}", text(domain).trim_start_matches('.'));
                if !format!(".{host}").ends_with(&domain) {
                    continue;
                }
            }

            for (path, named_cookies) in &path_cookies.0 {
                if !path_matches(&text(path), &request_path) {
                    continue;
                }

                for (_, cookie) in &named_cookies.0 {
                    if cookie.is_host_only() && host != normalize_domain(cookie.get_domain()) {
                        continue;
                    }

                    if cookie.is_secure() && scheme.as_deref() != Some("https") {
                        continue;
                    }

                    let name = Key::from(cookie.get_name());
                    match cookies.iter_mut().find(|(k, _)| *k == name) {
                        None => cookies.push((name, cookie)),
                        Some((_, current)) => {
                            if is_more_specific(cookie, current) {
                                *current = cookie;
                            }
                        }
                    }
                }
            }
        }

        let mut values = PhpArray::new();
        for (name, cookie) in cookies {
            let value = if returns_raw_value {
                Value::String(cookie.get_raw_value().into())
            } else {
                Value::String(cookie.get_value().clone())
            };
            values.insert(name, value);
        }
        values
    }

    /// `flushExpiredCookies()`.
    pub fn flush_expired_cookies(&mut self) {
        for (_, path_cookies) in &mut self.cookie_jar.0 {
            for (_, named_cookies) in &mut path_cookies.0 {
                named_cookies.0.retain(|(_, cookie)| !cookie.is_expired());
            }
        }
    }
}

/// `normalizeDomain()`: domain names are case-insensitive (RFC 6265 section
/// 5.2.3), and an IPv6 address has several forms.
fn normalize_domain(domain: &str) -> String {
    let domain = domain.to_ascii_lowercase();
    if !domain.contains(':') || domain.contains('\0') {
        return domain;
    }

    let ip = domain.trim_start_matches('.');
    let prefix = &domain[..domain.len() - ip.len()];
    let inner = ip.strip_prefix('[').and_then(|ip| ip.strip_suffix(']'));
    let address = net::inet_pton(inner.unwrap_or(ip).as_bytes())
        .ok()
        .flatten()
        .and_then(|packed| net::inet_ntop(&packed));
    match (address, inner) {
        (Some(address), Some(_)) => format!("{prefix}[{address}]"),
        (Some(address), None) => format!("{prefix}{address}"),
        (None, _) => domain,
    }
}

/// `domainMatches()`: whether `host` can set a cookie for `cookie_domain`.
fn domain_matches(host: &str, cookie_domain: &str) -> bool {
    let host = normalize_domain(host);
    let cookie_domain = normalize_domain(cookie_domain);
    let cookie_domain = cookie_domain.trim_start_matches('.');

    if host == cookie_domain {
        return true;
    }

    // a domain made of a single label is a public suffix: no host can set a cookie for all the hosts under it (RFC 6265 section 5.3)
    if !cookie_domain.trim_end_matches('.').contains('.') {
        return false;
    }

    host.ends_with(&format!(".{cookie_domain}"))
        && host
            .trim_matches(['[', ']'])
            .parse::<std::net::IpAddr>()
            .is_err()
}

/// `isMoreSpecific()`: the longer path wins, then the longer domain.
fn is_more_specific(cookie: &Cookie, other: &Cookie) -> bool {
    let path_length = cookie.get_path().len();
    let other_path_length = other.get_path().len();
    if path_length != other_path_length {
        return path_length > other_path_length;
    }
    cookie.get_domain().trim_start_matches('.').len()
        > other.get_domain().trim_start_matches('.').len()
}

/// `pathMatches()`.
fn path_matches(cookie_path: &str, request_path: &str) -> bool {
    if cookie_path == request_path {
        return true;
    }
    request_path.starts_with(cookie_path)
        && (cookie_path.ends_with('/')
            || request_path.as_bytes().get(cookie_path.len()) == Some(&b'/'))
}

/// `preg_match()` of `updateFromSetCookie()`: optional spaces, then a
/// token (letters, digits and ``!#$%&'*+-.^_`|~``), then `=`.
fn starts_with_token(part: &str) -> bool {
    let rest = part.trim_start_matches(is_pcre_space);
    let token = rest
        .bytes()
        .take_while(|&c| c.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&c))
        .count();
    token > 0 && rest.as_bytes().get(token) == Some(&b'=')
}

/// What `ltrim()` removes.
fn is_ltrim_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B')
}

/// PCRE's `\s`.
fn is_pcre_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0B' | '\x0C')
}
