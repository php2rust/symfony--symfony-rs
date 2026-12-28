//! Port of Symfony\Component\BrowserKit\Cookie.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Cookie.php

use std::fmt;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{PhpString, Value};

use crate::error::Error;
use crate::{cookie_date, php};

/// `DATE_FORMATS`: the `expires` formats `fromString()` reads; the first
/// is the one `__toString()` writes.
pub const DATE_FORMATS: [&str; 7] = [
    "D, d M Y H:i:s T",
    "D, d-M-y H:i:s T",
    "D, d-M-Y H:i:s T",
    "D, d-m-y H:i:s T",
    "D, d-m-Y H:i:s T",
    "D M j G:i:s Y",
    "D M d H:i:s Y T",
];

/// The `string|int` expiration time the constructor takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expires {
    Int(i64),
    String(String),
}

impl From<i64> for Expires {
    fn from(timestamp: i64) -> Self {
        Self::Int(timestamp)
    }
}

impl From<&str> for Expires {
    fn from(timestamp: &str) -> Self {
        Self::String(timestamp.to_owned())
    }
}

impl From<String> for Expires {
    fn from(timestamp: String) -> Self {
        Self::String(timestamp)
    }
}

impl fmt::Display for Expires {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int(i) => write!(f, "{i}"),
            Self::String(s) => f.write_str(s),
        }
    }
}

/// `Cookie`: a cookie as a browser keeps it.
#[expect(clippy::struct_excessive_bools, reason = "upstream's properties")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cookie {
    name: String,
    value: PhpString,
    expires: Option<String>,
    path: String,
    domain: String,
    secure: bool,
    httponly: bool,
    raw_value: String,
    samesite: Option<String>,
    host_only: bool,
}

impl Cookie {
    /// `new Cookie($name, $value)`: no expiration time, path `/`, no
    /// domain, not secure, HTTP only.
    #[must_use]
    pub fn new(name: &str, value: Option<&str>) -> Self {
        Self {
            name: name.to_owned(),
            value: PhpString::from(value.unwrap_or_default()),
            expires: None,
            path: "/".to_owned(),
            domain: String::new(),
            secure: false,
            httponly: true,
            raw_value: rawurlencode(value.unwrap_or_default().as_bytes()),
            samesite: None,
            host_only: false,
        }
    }

    /// `new Cookie($name, $value, $expires, $path, $domain, $secure,
    /// $httponly, $encodedValue, $samesite)`. With `encoded_value`, `value`
    /// is the raw (URL-encoded) value.
    ///
    /// # Errors
    ///
    /// `UnexpectedValueException`: `expires` is not a Unix timestamp.
    #[expect(
        clippy::too_many_arguments,
        reason = "upstream's constructor arguments, in its order"
    )]
    #[expect(clippy::fn_params_excessive_bools, reason = "upstream's flags")]
    pub fn with(
        name: &str,
        value: Option<&str>,
        expires: Option<Expires>,
        path: Option<&str>,
        domain: &str,
        secure: bool,
        httponly: bool,
        encoded_value: bool,
        samesite: Option<&str>,
    ) -> Result<Self, Error> {
        let (value, raw_value) = if encoded_value {
            let raw = value.unwrap_or_default();
            (
                PhpString::from(php2rs_compatibility_tools::value::url::rawurldecode(
                    raw.as_bytes(),
                )),
                raw.to_owned(),
            )
        } else {
            let value = value.unwrap_or_default();
            (PhpString::from(value), rawurlencode(value.as_bytes()))
        };
        let path = match path {
            Some(path) if php::truthy_str(path) => path.to_owned(),
            _ => "/".to_owned(),
        };
        let expires = match expires {
            None => None,
            Some(expires) => {
                let text = expires.to_string();
                match DateTimeImmutable::create_from_format("U", &text, None) {
                    Ok(date) => Some(date.format("U")),
                    Err(_) => {
                        return Err(Error::UnexpectedValue(format!(
                            "The cookie expiration time \"{text}\" is not valid."
                        )));
                    }
                }
            }
        };
        Ok(Self {
            name: name.to_owned(),
            value,
            expires,
            path,
            domain: domain.to_owned(),
            secure,
            httponly,
            raw_value,
            samesite: samesite.map(str::to_owned),
            host_only: false,
        })
    }

    /// `__toString()`: the cookie as a `Set-Cookie` header value.
    #[must_use]
    pub fn to_php_string(&self) -> String {
        let mut cookie = format!("{}={}", self.name, self.raw_value);
        if let Some(expires) = &self.expires {
            let gmt = DateTimeZone::new("GMT").ok();
            if let Ok(date) = DateTimeImmutable::create_from_format("U", expires, gmt.as_ref()) {
                cookie.push_str("; expires=");
                cookie.push_str(&date.format(DATE_FORMATS[0]).replace("+0000", ""));
            }
        }
        if !self.domain.is_empty() {
            cookie.push_str("; domain=");
            cookie.push_str(&self.domain);
        }
        if php::truthy_str(&self.path) {
            cookie.push_str("; path=");
            cookie.push_str(&self.path);
        }
        if self.secure {
            cookie.push_str("; secure");
        }
        if self.httponly {
            cookie.push_str("; httponly");
        }
        if let Some(samesite) = &self.samesite {
            cookie.push_str("; samesite=");
            cookie.push_str(samesite);
        }
        cookie
    }

    /// `Cookie::fromString($cookie, $url)`: a `Set-Cookie` header value,
    /// received from `url`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException`: the cookie has no `=`, or the URL has
    /// no host.
    pub fn from_string(cookie: &str, url: Option<&str>) -> Result<Self, Error> {
        let mut parts = cookie.split(';');
        let first = parts.next().unwrap_or_default();
        let Some((name, value)) = first.split_once('=') else {
            return Err(Error::InvalidArgument(format!(
                "The cookie string \"{first}\" is not valid."
            )));
        };
        let mut values = Values {
            name: trim(name).to_owned(),
            value: trim(value).to_owned(),
            expires: None,
            path: Some("/".to_owned()),
            domain: String::new(),
            secure: false,
            httponly: false,
            samesite: None,
        };
        let mut url_host = String::new();
        let scheme = if let Some(url) = url {
            let parsed = php::parse_url(url);
            let Some(host) = parsed.as_ref().and_then(|p| php::part(p.host.as_ref())) else {
                return Err(Error::InvalidArgument(format!(
                    "The URL \"{url}\" is not valid."
                )));
            };
            values.domain.clone_from(&host);
            url_host = host;
            values.path = Some(
                match parsed.as_ref().and_then(|p| php::part(p.path.as_ref())) {
                    Some(path) => path[..path.rfind('/').unwrap_or(0)].to_owned(),
                    None => String::new(),
                },
            );
            parsed.and_then(|p| php::part(p.scheme.as_ref()))
        } else {
            None
        };

        let mut host_only = url.is_some();
        let mut max_age = None;
        for part in parts {
            let mut elements = part.splitn(2, '=');
            let attribute = trim(elements.next().unwrap_or_default()).to_lowercase();
            if attribute == "secure" {
                // Ignore the secure flag if the original URI is not given or is not HTTPS
                if url.is_none() || scheme.as_deref() != Some("https") {
                    continue;
                }
                values.secure = true;
                continue;
            }
            if attribute == "httponly" {
                values.httponly = true;
                continue;
            }
            let Some(attribute_value) = elements.next() else {
                continue;
            };
            let attribute_value = trim(attribute_value);
            match attribute.as_str() {
                // A date this port cannot read counts as one PHP cannot.
                "expires" => values.expires = parse_date(attribute_value).ok().flatten(),
                "max-age" => {
                    if is_integer(attribute_value) {
                        max_age = Some(php2rs_compatibility_tools::value::ops::to_int(
                            &Value::String(attribute_value.into()),
                        ));
                    }
                }
                "path" if !attribute_value.starts_with('/') => {}
                "domain" if attribute_value.is_empty() => {}
                "domain" => {
                    attribute_value.clone_into(&mut values.domain);
                    host_only = false;
                }
                "path" => values.path = Some(attribute_value.to_owned()),
                "samesite" => values.samesite = Some(attribute_value.to_owned()),
                _ => {}
            }
        }

        // a host can set a cookie for a public suffix that is its own name, but only for itself (RFC 6265 section 5.3)
        if !host_only && url.is_some() {
            let domain = values.domain.trim_matches('.').to_ascii_lowercase();
            if !domain.contains('.') && url_host.trim_end_matches('.').eq_ignore_ascii_case(&domain)
            {
                host_only = true;
                values.domain = url_host;
            }
        }

        let expires = expiration(max_age, values.expires);
        let mut cookie = Self::with(
            &values.name,
            Some(&values.value),
            expires,
            values.path.as_deref(),
            &values.domain,
            values.secure,
            values.httponly,
            true,
            values.samesite.as_deref(),
        )?;
        cookie.host_only = host_only;
        Ok(cookie)
    }

    /// `getName()`.
    #[must_use]
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `getValue()`.
    #[must_use]
    pub fn get_value(&self) -> &PhpString {
        &self.value
    }

    /// `getRawValue()`.
    #[must_use]
    pub fn get_raw_value(&self) -> &str {
        &self.raw_value
    }

    /// `getExpiresTime()`: the Unix timestamp, as a string.
    #[must_use]
    pub fn get_expires_time(&self) -> Option<&str> {
        self.expires.as_deref()
    }

    /// `getPath()`.
    #[must_use]
    pub fn get_path(&self) -> &str {
        &self.path
    }

    /// `getDomain()`.
    #[must_use]
    pub fn get_domain(&self) -> &str {
        &self.domain
    }

    /// `isSecure()`.
    #[must_use]
    pub fn is_secure(&self) -> bool {
        self.secure
    }

    /// `isHttpOnly()`.
    #[must_use]
    pub fn is_http_only(&self) -> bool {
        self.httponly
    }

    /// `isHostOnly()`: whether the cookie is sent only to the host that set
    /// it, not to its subdomains.
    #[must_use]
    pub fn is_host_only(&self) -> bool {
        self.host_only
    }

    /// `isExpired()`: the expiration time is set, not `0`, and not in the
    /// future.
    #[must_use]
    pub fn is_expired(&self) -> bool {
        self.expires.as_deref().is_some_and(|expires| {
            let expires =
                php2rs_compatibility_tools::value::ops::to_int(&Value::String(expires.into()));
            0 != expires && expires <= php2rs_compatibility_tools::value::clock::time()
        })
    }

    /// `getSameSite()`.
    #[must_use]
    pub fn get_same_site(&self) -> Option<&str> {
        self.samesite.as_deref()
    }
}

impl fmt::Display for Cookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_php_string())
    }
}

/// What `fromString()` collects before it calls the constructor.
#[expect(clippy::struct_excessive_bools, reason = "upstream's array of values")]
struct Values {
    name: String,
    value: String,
    expires: Option<String>,
    path: Option<String>,
    domain: String,
    secure: bool,
    httponly: bool,
    samesite: Option<String>,
}

/// The expiration time of a cookie: `max-age` goes before `expires`.
fn expiration(max_age: Option<i64>, expires: Option<String>) -> Option<Expires> {
    match max_age {
        // 1 is the earliest expiration time, 0 means a session cookie
        Some(max_age) if 0 < max_age => Some(Expires::Int(
            php2rs_compatibility_tools::value::clock::time().saturating_add(max_age),
        )),
        Some(_) => Some(Expires::Int(1)),
        None if expires.as_deref() == Some("0") => Some(Expires::Int(1)),
        None => expires.map(Expires::String),
    }
}

/// `parseDate()`: the Unix timestamp of an `expires` value, as a string.
///
/// # Errors
///
/// A date this port cannot read as PHP would (see [`cookie_date`]).
pub fn parse_date(date_value: &str) -> Result<Option<String>, cookie_date::Unsupported> {
    // trim single quotes around date if present
    let date_value =
        if date_value.len() > 1 && date_value.starts_with('\'') && date_value.ends_with('\'') {
            &date_value[1..date_value.len() - 1]
        } else {
            date_value
        };
    for date_format in DATE_FORMATS {
        if let Some(date) = cookie_date::create_from_format(date_format, date_value)? {
            return Ok(Some(date));
        }
    }
    // attempt a fallback for unusual formatting
    cookie_date::date_create(date_value)
}

/// `preg_match('/^-?\d+$/D', $value)`.
fn is_integer(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())
}

/// PHP's `trim()`.
fn trim(s: &str) -> &str {
    s.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}

/// `rawurlencode()`.
fn rawurlencode(bytes: &[u8]) -> String {
    String::from_utf8_lossy(&php2rs_compatibility_tools::value::url::rawurlencode(bytes))
        .into_owned()
}
