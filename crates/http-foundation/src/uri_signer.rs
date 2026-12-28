//! Port of Symfony\Component\HttpFoundation\UriSigner.php: signs a URI
//! with an HMAC-SHA256 hash of it in a query parameter (`_hash`), with
//! an optional expiration time (`_expiration`), and checks it.
//!
//! The expiration is a [`Expiration`]: a date, an interval from now or a
//! timestamp. An interval is added as `DateTimeImmutable::modify()` adds
//! its fields (php-date does not port `add()`), which is the same for
//! intervals without a month or year that overflows a month's end.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation UriSigner.php

use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use hmac::{Hmac, KeyInit, Mac};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::url::{Url, http_build_query, parse_url};
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value, base64, clock, ops};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use symfony_clock::PsrClockInterface;
use symfony_clock::php::DateTimeImmutable;
use symfony_deprecation_contracts::trigger_deprecation;

use crate::exception::{Class, Error, Result};
use crate::header_utils::parse_query;
use crate::request::Request;

/// `UriSigner::class`.
pub const CLASS: &str = "Symfony\\Component\\HttpFoundation\\UriSigner";

/// What `doVerify()` finds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Valid,
    Invalid,
    Missing,
    Expired,
}

/// `sign()`'s `$expiration`.
#[derive(Debug, Clone)]
pub enum Expiration {
    /// A `\DateTimeInterface`: the exact date and time.
    Date(DateTimeImmutable),
    /// A `\DateInterval`, added to now.
    Interval(DateInterval),
    /// An `int`: a timestamp in seconds.
    Timestamp(i64),
}

/// `checkRequest()`'s and `verify()`'s argument: a request or a URI.
#[derive(Debug, Clone, Copy)]
pub enum UriOrRequest<'a> {
    Uri(&'a [u8]),
    Request(&'a Request),
}

/// The constructor's `$secret`: one secret, or a list of secrets to rotate
/// it. The first one signs, all of them verify.
#[derive(Clone)]
pub struct Secrets(Vec<Vec<u8>>);

impl From<Vec<u8>> for Secrets {
    fn from(secret: Vec<u8>) -> Self {
        Self(vec![secret])
    }
}

impl From<&[u8]> for Secrets {
    fn from(secret: &[u8]) -> Self {
        Self(vec![secret.to_vec()])
    }
}

impl From<&str> for Secrets {
    fn from(secret: &str) -> Self {
        Self(vec![secret.into()])
    }
}

impl From<Vec<Vec<u8>>> for Secrets {
    fn from(secrets: Vec<Vec<u8>>) -> Self {
        Self(secrets)
    }
}

impl From<&[&str]> for Secrets {
    fn from(secrets: &[&str]) -> Self {
        Self(secrets.iter().map(|&secret| secret.into()).collect())
    }
}

/// The constructor's `$defaultExpiration`.
#[derive(Debug, Clone)]
pub enum DefaultExpiration {
    /// A `\DateInterval`.
    Interval(DateInterval),
    /// An `int`: a number of seconds.
    Seconds(i64),
}

/// `Symfony\Component\HttpFoundation\UriSigner`.
#[derive(Clone)]
pub struct UriSigner {
    secrets: Vec<Vec<u8>>,
    hash_parameter: String,
    expiration_parameter: String,
    clock: Option<Arc<dyn PsrClockInterface>>,
    default_expiration: Option<DateInterval>,
}

impl fmt::Debug for UriSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `#[\SensitiveParameter]`: the secret is not shown.
        f.debug_struct("UriSigner")
            .field("hash_parameter", &self.hash_parameter)
            .field("expiration_parameter", &self.expiration_parameter)
            .finish_non_exhaustive()
    }
}

/// `strtr($s, ['/' => '_', '+' => '-'])`.
fn url_safe(bytes: &mut [u8]) {
    for byte in bytes {
        match byte {
            b'/' => *byte = b'_',
            b'+' => *byte = b'-',
            _ => {}
        }
    }
}

/// `rtrim($s, '=')`.
fn trim_padding(bytes: &[u8]) -> &[u8] {
    let end = bytes.iter().rposition(|&b| b != b'=').map_or(0, |i| i + 1);
    &bytes[..end]
}

/// `ksort($params, SORT_STRING)`: keys compared as strings, stable.
fn ksort_string(params: &PhpArray) -> PhpArray {
    let mut entries: Vec<(Key, Value)> =
        params.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    entries.sort_by_key(|(key, _)| key_bytes(key));
    entries.into_iter().collect()
}

fn key_bytes(key: &Key) -> Vec<u8> {
    match key {
        Key::Int(i) => i.to_string().into_bytes(),
        Key::Str(s) => s.as_bytes().to_vec(),
    }
}

/// `$url['query'] = http_build_query($params, '', '&')` and the URL put
/// back together, as `buildUrl()` does.
fn build_url(url: &Url, params: &PhpArray) -> Vec<u8> {
    let query = http_build_query(&ksort_string(params), b"&").unwrap_or_default();

    let mut out = Vec::new();
    if let Some(scheme) = &url.scheme {
        out.extend_from_slice(scheme);
        out.extend_from_slice(b"://");
    } else if url.host.is_some() {
        out.extend_from_slice(b"//");
    }
    let user = url.user.clone().unwrap_or_default();
    out.extend_from_slice(&user);
    let pass = url
        .pass
        .as_ref()
        .map_or_else(Vec::new, |p| [b":".as_slice(), p].concat());
    if url.user.is_some() || url.pass.is_some() {
        out.extend_from_slice(&pass);
        out.push(b'@');
    }
    if let Some(host) = &url.host {
        out.extend_from_slice(host);
    }
    if let Some(port) = url.port {
        out.extend_from_slice(format!(":{port}").as_bytes());
    }
    if let Some(path) = &url.path {
        out.extend_from_slice(path);
    }
    // `$url['query'] ? '?'.$url['query'] : ''`
    if !query.is_empty() && query != b"0" {
        out.push(b'?');
        out.extend_from_slice(&query);
    }
    if let Some(fragment) = &url.fragment {
        out.push(b'#');
        out.extend_from_slice(fragment);
    }
    out
}

/// `parse_url($uri)` and `parse_str($url['query'], $params)`; a URI
/// `parse_url()` fails on is an empty URL, as `false` becomes `[]`.
fn parse(uri: &[u8]) -> (Url, PhpArray) {
    let url = parse_url(uri).unwrap_or_default();
    let params = url.query.as_deref().map_or_else(PhpArray::new, parse_str);
    (url, params)
}

/// The number of values that are not arrays, at any depth.
fn count_values(params: &PhpArray) -> usize {
    params
        .values()
        .map(|value| match value {
            Value::Array(values) => count_values(values),
            _ => 1,
        })
        .sum()
}

/// `$date->add($interval)`. A date whose timestamp does not fit in 64 bits
/// gives the timestamp that is left when its higher bits are cut off, as in
/// PHP.
///
/// # Errors
///
/// A date that PHP cannot represent (`\DateRangeError`).
pub fn add_interval(
    date: &DateTimeImmutable,
    interval: &DateInterval,
) -> Result<DateTimeImmutable> {
    /// The Gregorian calendar repeats after 400 years, in seconds.
    const CYCLE: i64 = 146_097 * 86_400;

    let e = match date.modify(&interval_modifier(interval)) {
        Ok(date) => return Ok(date),
        Err(e) => Error::new(Class::PhpError, e.to_string()),
    };
    let cycles = interval.y / 400;
    if cycles == 0 {
        return Err(e);
    }
    let rest = DateInterval {
        y: interval.y % 400,
        ..*interval
    };
    let date = date
        .modify(&interval_modifier(&rest))
        .map_err(|e| Error::new(Class::PhpError, e.to_string()))?;
    let seconds = cycles.wrapping_mul(CYCLE);
    Ok(date.set_timestamp(if interval.invert {
        date.get_timestamp().wrapping_sub(seconds)
    } else {
        date.get_timestamp().wrapping_add(seconds)
    }))
}

fn interval_modifier(interval: &DateInterval) -> String {
    let signed = |value: i64| {
        if interval.invert {
            value.saturating_neg()
        } else {
            value
        }
    };
    format!(
        "{:+} year {:+} month {:+} day {:+} hour {:+} minute {:+} second {:+} usec",
        signed(interval.y),
        signed(interval.m),
        signed(interval.d),
        signed(interval.h),
        signed(interval.i),
        signed(interval.s),
        signed(interval.microsecond)
    )
}

/// `computeHash($secret, $uri, $version)`: the URL-safe base64 of the HMAC,
/// unpadded.
fn compute_hash(secret: &[u8], uri: &[u8], version: Option<&[u8]>) -> String {
    let hash = match <Hmac<Sha256> as KeyInit>::new_from_slice(secret) {
        Ok(mut mac) => {
            mac.update(uri);
            if let Some(version) = version {
                // the NUL byte safely separates the version from the URI, which can never contain one
                mac.update(b"\0");
                mac.update(version);
            }
            mac.finalize().into_bytes().to_vec()
        }
        // HMAC takes keys of any length.
        Err(_) => Vec::new(),
    };
    let encoded = base64::encode(&hash);
    let mut bytes = trim_padding(encoded.as_bytes()).to_vec();
    url_safe(&mut bytes);
    String::from_utf8_lossy(&bytes).into_owned()
}

impl UriSigner {
    /// `new UriSigner($secret, $hashParameter, $expirationParameter,
    /// $clock)`: an empty secret or list is upstream's
    /// `InvalidArgumentException`.
    pub fn new(
        secret: impl Into<Secrets>,
        hash_parameter: Option<&str>,
        expiration_parameter: Option<&str>,
        clock: Option<Arc<dyn PsrClockInterface>>,
    ) -> Result<Self> {
        let Secrets(secrets) = secret.into();
        if secrets.is_empty() || secrets.iter().any(Vec::is_empty) {
            return Err(Error::new(
                Class::PhpInvalidArgument,
                "A non-empty secret is required.",
            ));
        }
        Ok(Self {
            secrets,
            hash_parameter: hash_parameter.unwrap_or("_hash").to_owned(),
            expiration_parameter: expiration_parameter.unwrap_or("_expiration").to_owned(),
            clock,
            default_expiration: None,
        })
    }

    /// The constructor's `$defaultExpiration`: the expiration when `sign()`
    /// gets none.
    #[must_use]
    pub fn with_default_expiration(mut self, expiration: Option<DefaultExpiration>) -> Self {
        self.default_expiration = expiration.map(|expiration| match expiration {
            DefaultExpiration::Interval(interval) => interval,
            DefaultExpiration::Seconds(s) => DateInterval {
                s,
                ..DateInterval::default()
            },
        });
        self
    }

    /// `sign($uri, $expiration, $version)`: the URI with its query
    /// parameters sorted and the hash (and the expiration) added. A URI
    /// that already has either parameter is a `LogicException`.
    ///
    /// `version` is a token bound to the state of the URI, for example a
    /// user's password hash, so that a new password makes the old links
    /// invalid. It is a part of the signature and not of the URI.
    pub fn sign(
        &self,
        uri: &[u8],
        expiration: Option<&Expiration>,
        version: Option<&[u8]>,
    ) -> Result<PhpString> {
        let default = self.default_expiration.map(Expiration::Interval);
        let expiration = expiration.or(default.as_ref());
        if expiration.is_none() {
            trigger_deprecation(
                b"symfony/http-foundation",
                b"8.2",
                format!("Not passing an expiration to \"{CLASS}::sign()\" is deprecated and will be required in 9.0; pass one explicitly, or set a default via the \"$defaultExpiration\" argument of \"{CLASS}::__construct()\".").as_bytes(),
            );
        }

        let (url, mut params) = parse(uri);

        for parameter in [&self.hash_parameter, &self.expiration_parameter] {
            // `isset()`: a null value is not set.
            if params
                .get(&Key::from(parameter.as_str()))
                .is_some_and(|v| !v.is_null())
            {
                return Err(Error::new(
                    Class::Logic,
                    format!(
                        "URI query parameter conflict: parameter name \"{parameter}\" is reserved."
                    ),
                ));
            }
        }

        if let Some(expiration) = expiration {
            let time = self.get_expiration_time(expiration)?;
            params.insert(
                Key::from(self.expiration_parameter.as_str()),
                Value::from(time),
            );
        }

        let unsigned = build_url(&url, &params);
        params.insert(
            Key::from(self.hash_parameter.as_str()),
            Value::from(compute_hash(
                self.secrets.first().map_or(&[], Vec::as_slice),
                &unsigned,
                version,
            )),
        );

        Ok(PhpString::from(build_url(&url, &params)))
    }

    /// `check($uri, $version)`: whether the URI has the right hash (for this
    /// version) and has not expired.
    pub fn check(&self, uri: &[u8], version: Option<&[u8]>) -> Result<bool> {
        Ok(self.do_verify(uri, version)? == Status::Valid)
    }

    /// `checkRequest($request, $version)`.
    pub fn check_request(&self, request: &Request, version: Option<&[u8]>) -> Result<bool> {
        let uri = Self::normalize(UriOrRequest::Request(request))?;
        Ok(self.do_verify(&uri, version)? == Status::Valid)
    }

    /// `verify($uri, $version)`: `UnsignedUriException`,
    /// `UnverifiedSignedUriException` or `ExpiredSignedUriException`
    /// unless the URI is valid.
    pub fn verify(&self, uri: UriOrRequest<'_>, version: Option<&[u8]>) -> Result<()> {
        let uri = Self::normalize(uri)?;
        match self.do_verify(&uri, version)? {
            Status::Valid => Ok(()),
            Status::Invalid => Err(Error::new(
                Class::UnverifiedSignedUri,
                "The URI signature is invalid.",
            )),
            Status::Expired => Err(Error::new(Class::ExpiredSignedUri, "The URI has expired.")),
            Status::Missing => Err(Error::new(Class::UnsignedUri, "The URI is not signed.")),
        }
    }

    /// `getExpirationTime($expiration)`: the timestamp, as a string.
    fn get_expiration_time(&self, expiration: &Expiration) -> Result<String> {
        Ok(match expiration {
            Expiration::Date(date) => date.get_timestamp().to_string(),
            Expiration::Interval(interval) => add_interval(&self.now()?, interval)?
                .get_timestamp()
                .to_string(),
            Expiration::Timestamp(timestamp) => timestamp.to_string(),
        })
    }

    /// `now()`: the clock's, or the current second.
    fn now(&self) -> Result<DateTimeImmutable> {
        match &self.clock {
            Some(clock) => Ok(clock.now()),
            None => DateTimeImmutable::create_from_timestamp(clock::time())
                .map_err(|e| Error::new(Class::PhpError, e.to_string())),
        }
    }

    /// `doVerify($uri, $version)`.
    fn do_verify(&self, uri: &[u8], version: Option<&[u8]>) -> Result<Status> {
        let (url, mut params) = parse(uri);

        let hash_key = Key::from(self.hash_parameter.as_str());
        let hash = match params.get(&hash_key) {
            Some(Value::String(hash)) if !hash.as_bytes().is_empty() => hash.as_bytes().to_vec(),
            _ => return Ok(Status::Missing),
        };

        // parse_url() replaces control bytes with underscores. PHP preserves them in $_GET.
        if uri.iter().any(u8::is_ascii_control) {
            return Ok(Status::Invalid);
        }

        // PHP rewrites names like "user.id" to "user_id". Reject these aliases,
        // including aliases of the hash parameter, because sign() never emits them.
        let query = url.query.as_deref().unwrap_or_default();
        if !params.keys().eq(parse_query(query, false, b"&")?.keys()) {
            return Ok(Status::Invalid);
        }

        // sign() writes one pair per value. PHP ignores some pairs, lets a later pair replace an earlier one
        // and stops reading after max_input_vars pairs: none of those is hashed, while another reader of
        // the same query string can take them into account.
        let pairs = query.split(|&b| b == b'&').filter(|pair| !pair.is_empty());
        if count_values(&params) != pairs.count() {
            return Ok(Status::Invalid);
        }

        params.remove(&hash_key);

        let unsigned = build_url(&url, &params);
        let mut given = trim_padding(&hash).to_vec();
        url_safe(&mut given);
        let verified = self.secrets.iter().any(|secret| {
            let known = compute_hash(secret, &unsigned, version);
            // `hash_equals()`: in constant time for a given length.
            known.len() == given.len() && bool::from(known.as_bytes().ct_eq(&given))
        });
        if !verified {
            return Ok(Status::Invalid);
        }

        let expiration = match params.get(&Key::from(self.expiration_parameter.as_str())) {
            None | Some(Value::Null) => return Ok(Status::Valid),
            Some(expiration) => expiration.clone(),
        };

        let now = Value::Int(self.now()?.get_timestamp());
        if ops::compare(&now, &expiration) == Ordering::Less {
            return Ok(Status::Valid);
        }

        Ok(Status::Expired)
    }

    /// `normalize($uri)`: a request as its scheme, host, base URL, path
    /// info and `QUERY_STRING`.
    fn normalize(uri: UriOrRequest<'_>) -> Result<Vec<u8>> {
        let request = match uri {
            UriOrRequest::Uri(uri) => return Ok(uri.to_vec()),
            UriOrRequest::Request(request) => request,
        };
        // The getters cache, so they read a copy.
        let mut request = request.clone();
        let qs = request.server_mut().get("QUERY_STRING", Value::Null);
        let qs = if qs.is_truthy() {
            [
                b"?".as_slice(),
                qs.to_php_string().unwrap_or_default().as_bytes(),
            ]
            .concat()
        } else {
            Vec::new()
        };
        Ok([
            request.get_scheme_and_http_host()?.as_bytes(),
            request.get_base_url()?.as_bytes(),
            request.get_path_info()?.as_bytes(),
            &qs,
        ]
        .concat())
    }
}
