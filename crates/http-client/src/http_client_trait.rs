//! Port of Symfony\Component\HttpClient\HttpClientTrait.php: the checks
//! and normalization every client applies to a request's method, URL and
//! options.
//!
//! Options are a php-value [`PhpArray`], as PHP passes them. What PHP takes
//! from the class that uses the trait (`__CLASS__` in messages and the
//! `$emptyDefaults` of the native clients) is an [`HttpClientTrait`] value.
//!
//! Differences from PHP, all for input PHP code could give and Rust code
//! cannot:
//!
//! - A callable is a `\Closure` object (php-value's `Closure`, or a
//!   [`BodyCallback`]); a function name or an `[object, method]` array is
//!   not callable here. Generators and other `\Traversable` bodies do not
//!   exist in php-value: a body that streams is a [`BodyCallback`].
//! - The `buffer` closure is kept as given; the client checks what it
//!   returns.
//! - `idn_to_ascii()` is the `idna` crate's UTS #46 processing
//!   (nontransitional, STD3 rules, bidi and joiner checks, DNS lengths);
//!   PHP's intl extension is assumed loaded.
//!
//! Upstream: symfony/http-client HttpClientTrait.php

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::{fmt, mem};

use php2rs_compatibility_tools::value::object::EnumCase;
use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::url::{self as php_url, QueryEncoding};
use php2rs_compatibility_tools::value::value::debug_class_name;
use php2rs_compatibility_tools::value::{
    Key, PhpArray, PhpObject, PhpString, Thrown, Value, base64, json, numeric, ops, php_array,
};
use symfony_http_client_contracts as contracts;
use symfony_mime::MimeTypeGuesser;

use crate::contracts::Response;
use crate::exception::{Exception, Result};
use crate::internal::array_body_caster;
use crate::internal::dechunker::Dechunker;
use crate::internal::follow_redirects_trait::edit_extra;
use crate::response::stream_wrapper::StreamWrapperObject;
use crate::shared::ResponseValue;
use crate::{callback, native_http_client};

/// `HttpClientTrait::$CHUNK_SIZE`.
pub const CHUNK_SIZE: usize = 16372;
const CHUNK_SIZE_I64: i64 = 16372;

/// `ini_get('default_socket_timeout')` with PHP's default ini.
const DEFAULT_SOCKET_TIMEOUT: f64 = 60.0;

/// `HttpClientInterface::OPTIONS_DEFAULTS['max_redirects']`.
const DEFAULT_MAX_REDIRECTS: i64 = 20;

/// What PHP's trait takes from the class that uses it.
#[derive(Debug, Clone)]
pub struct HttpClientTrait {
    /// `__CLASS__`, for messages.
    class: String,
    /// `self::$emptyDefaults`, when the class declares it.
    empty_defaults: Option<PhpArray>,
}

impl HttpClientTrait {
    /// The trait as used by the class `class`, without `$emptyDefaults`.
    pub fn new(class: impl Into<String>) -> Self {
        Self {
            class: class.into(),
            empty_defaults: None,
        }
    }

    /// The trait as used by a class that declares `$emptyDefaults`.
    #[must_use]
    pub fn with_empty_defaults(mut self, empty_defaults: PhpArray) -> Self {
        self.empty_defaults = Some(empty_defaults);
        self
    }

    /// `__CLASS__`.
    pub fn class(&self) -> &str {
        &self.class
    }

    /// `prepareRequest($method, $url, $options, $defaultOptions,
    /// $allowExtraOptions)`: validates and normalizes method, URL and
    /// options, and merges them with the defaults.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when an option is not supported or
    /// not valid.
    pub fn prepare_request(
        &self,
        method: Option<&[u8]>,
        url: Option<&[u8]>,
        options: PhpArray,
        default_options: &PhpArray,
        allow_extra_options: bool,
    ) -> Result<(Option<UrlParts>, PhpArray)> {
        if let Some(method) = method {
            if !method.iter().all(u8::is_ascii_uppercase) {
                return Err(Exception::invalid_argument(concat(&[
                    b"Invalid HTTP method \"",
                    method,
                    b"\", only uppercase letters are accepted.",
                ])));
            }
            if method.is_empty() {
                return Err(Exception::invalid_argument(
                    "The HTTP method cannot be empty.",
                ));
            }
        }

        let mut options =
            self.merge_default_options(options, default_options, allow_extra_options)?;
        let mut headers = take_array(&mut options, "normalized_headers");

        // `$options['buffer'] ?? true`: null is true too.
        let buffer = get(&options, "buffer")
            .filter(|v| !matches!(v, Value::Null))
            .cloned()
            .unwrap_or(Value::Bool(true));
        match &buffer {
            Value::Bool(_) => {}
            Value::Object(object) if is_closure(object.as_ref()) => {}
            _ => {
                let Some(mode) = stream_mode(&buffer) else {
                    return Err(Exception::invalid_argument(format!(
                        "Option \"buffer\" must be bool, stream resource or Closure, \"{}\" given.",
                        buffer.debug_type()
                    )));
                };
                if !mode.iter().any(|b| b"acew+".contains(b)) {
                    return Err(Exception::invalid_argument(concat(&[
                        b"The stream in option \"buffer\" must be writeable, mode \"",
                        &mode,
                        b"\" given.",
                    ])));
                }
            }
        }

        if isset(&options, "json") {
            if isset(&options, "body")
                && !get(&options, "body").is_some_and(|body| body.identical(&Value::from("")))
            {
                return Err(Exception::invalid_argument(
                    "Define either the \"json\" or the \"body\" option, setting both is not supported.",
                ));
            }
            let json = options.remove(&Key::from("json")).unwrap_or_default();
            options.insert("body", Value::from(json_encode(&json, None, 512)?));

            if !headers.contains_key(&Key::from("content-type")) {
                headers.insert(
                    "content-type",
                    header_list(b"Content-Type: application/json"),
                );
            }
        }

        if !headers.contains_key(&Key::from("accept")) {
            headers.insert("accept", header_list(b"Accept: */*"));
        }

        if isset(&options, "body") {
            let body = options.remove(&Key::from("body")).unwrap_or_default();
            let mut body = normalize_body(body, &mut headers)?;

            if let Value::String(text) = &body {
                let h = first_header(&headers, "content-length").unwrap_or_default();
                let length = text.as_bytes().len().to_string();
                if length.as_bytes() != h.get(16..).unwrap_or_default()
                    && (!h.is_empty() || !text.as_bytes().is_empty())
                {
                    let chunked = first_header(&headers, "transfer-encoding")
                        .and_then(|te| te.get("Transfer-Encoding: ".len()..).map(<[u8]>::to_vec))
                        .is_some_and(|coding| coding == b"chunked");
                    let mut text = text.as_bytes().to_vec();
                    if chunked {
                        headers.remove(&Key::from("transfer-encoding"));
                        text = dechunk(&text)?;
                    }

                    let mut line = if h.is_empty() {
                        b"Content-Length: ".to_vec()
                    } else {
                        h
                    };
                    line.truncate(16);
                    line.extend_from_slice(text.len().to_string().as_bytes());
                    headers.insert("content-length", header_list(&line));
                    body = Value::String(text.into());
                }
            }
            options.insert("body", body);
        }

        if isset(&options, "peer_fingerprint") {
            let fingerprint = get(&options, "peer_fingerprint")
                .cloned()
                .unwrap_or_default();
            options.insert(
                "peer_fingerprint",
                Value::Array(normalize_peer_fingerprint(&fingerprint)?),
            );
        }

        if isset(&options, "crypto_method")
            && !get(&options, "crypto_method").is_some_and(|method| {
                matches!(
                    method,
                    Value::Int(
                        contracts::STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT
                            | contracts::STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT
                            | contracts::STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT
                            | contracts::STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT
                    )
                )
            })
        {
            return Err(Exception::invalid_argument(
                "Option \"crypto_method\" must be one of \"STREAM_CRYPTO_METHOD_TLSv1_*_CLIENT\".",
            ));
        }

        // Validate on_progress
        if let Some(on_progress) = get(&options, "on_progress").filter(|v| !v.is_null())
            && !is_callable(on_progress)
        {
            return Err(Exception::invalid_argument(format!(
                "Option \"on_progress\" must be callable, \"{}\" given.",
                on_progress.debug_type()
            )));
        }

        if let Some(Value::Array(auth)) = get(&options, "auth_basic") {
            let count = auth.len();
            if count == 0 || count > 2 {
                return Err(Exception::invalid_argument(format!(
                    "Option \"auth_basic\" must contain 1 or 2 elements, \"{count}\" given."
                )));
            }

            let parts = auth
                .values()
                .map(|v| ops::to_string(v).map(|s| s.as_bytes().to_vec()))
                .collect::<std::result::Result<Vec<_>, Thrown>>()?;
            options.insert("auth_basic", Value::String(parts.join(&b':').into()));
        }

        match get(&options, "auth_basic") {
            None | Some(Value::Null | Value::String(_)) => {}
            Some(other) => {
                return Err(Exception::invalid_argument(format!(
                    "Option \"auth_basic\" must be string or an array, \"{}\" given.",
                    other.debug_type()
                )));
            }
        }

        if let Some(bearer) = get(&options, "auth_bearer").filter(|v| !v.is_null()) {
            let Value::String(bearer) = bearer else {
                return Err(Exception::invalid_argument(format!(
                    "Option \"auth_bearer\" must be a string, \"{}\" given.",
                    bearer.debug_type()
                )));
            };
            if bearer.as_bytes().iter().any(|b| !(0x21..=0x7e).contains(b)) {
                return Err(Exception::invalid_argument(
                    "Invalid character found in option \"auth_bearer\".",
                ));
            }
        }

        if isset(&options, "auth_basic") && isset(&options, "auth_bearer") {
            return Err(Exception::invalid_argument(
                "Define either the \"auth_basic\" or the \"auth_bearer\" option, setting both is not supported.",
            ));
        }

        let url = match url {
            None => None,
            Some(url) => {
                // Merge auth with headers
                let has_authorization = headers
                    .get(&Key::from("authorization"))
                    .is_some_and(Value::is_truthy);
                if !has_authorization {
                    if let Some(Value::String(basic)) =
                        get(&options, "auth_basic").filter(|v| v.is_truthy())
                    {
                        let mut line = b"Authorization: Basic ".to_vec();
                        line.extend_from_slice(base64::encode(basic.as_bytes()).as_bytes());
                        headers.insert("authorization", header_list(&line));
                    } else if let Some(Value::String(bearer)) =
                        get(&options, "auth_bearer").filter(|v| v.is_truthy())
                    {
                        let line = concat(&[b"Authorization: Bearer ", bearer.as_bytes()]);
                        headers.insert("authorization", header_list(&line));
                    }
                }

                options.remove(&Key::from("auth_basic"));
                options.remove(&Key::from("auth_bearer"));

                // Parse base URI
                let base_uri = match options.remove(&Key::from("base_uri")) {
                    None | Some(Value::Null) => None,
                    Some(Value::String(base)) => {
                        Some(parse_url(base.as_bytes(), &PhpArray::new(), None)?)
                    }
                    Some(Value::Array(parts)) => Some(UrlParts::from_array(&parts)),
                    Some(other) => {
                        return Err(type_error(format!(
                            "{}::resolveUrl(): Argument #2 ($base) must be of type ?array, {} given",
                            self.class,
                            other.debug_type()
                        )));
                    }
                };

                // Validate and resolve URL
                let url = parse_url(url, &query_of(&options), None)?;
                let query_defaults = query_of(default_options);
                let mut url = resolve_url(url, base_uri.as_ref(), &query_defaults)?;
                let has_credentials =
                    isset(&headers, "authorization") || isset(&options, "auth_ntlm");
                if let Some(authorization) = take_userinfo(&mut url)
                    && !has_credentials
                {
                    headers.insert("authorization", header_list(&authorization));
                }
                Some(url)
            }
        };

        // Finalize normalization of options
        let http_version = get(&options, "http_version")
            .map(|v| ops::to_string(v).map(|s| s.as_bytes().to_vec()))
            .transpose()?
            .filter(|v| !v.is_empty() && v != b"0");
        options.insert(
            "http_version",
            http_version.map_or(Value::Null, |v| Value::String(v.into())),
        );
        let mut timeout = get(&options, "timeout")
            .filter(|v| !v.is_null())
            .map_or(DEFAULT_SOCKET_TIMEOUT, numeric::float_cast);
        if 0.0 > timeout {
            timeout = 172_800.0; // 2 days
        }
        options.insert("timeout", Value::Float(timeout));

        for name in ["max_duration", "max_connect_duration"] {
            let value = get(&options, name)
                .filter(|v| !v.is_null())
                .map_or(Value::Int(0), |v| Value::Float(numeric::float_cast(v)));
            options.insert(name, value);
        }
        options.insert("headers", Value::Array(flatten(&headers)));
        options.insert("normalized_headers", Value::Array(headers));

        Ok((url, options))
    }

    /// `mergeDefaultOptions($options, $defaultOptions, $allowExtraOptions)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` when an option is not valid or, unless
    /// `allow_extra_options`, not one of the defaults.
    pub fn merge_default_options(
        &self,
        mut options: PhpArray,
        default_options: &PhpArray,
        allow_extra_options: bool,
    ) -> Result<PhpArray> {
        let mut normalized = normalize_headers(get(&options, "headers").unwrap_or(&Value::Null))?;
        // Headers removed before a decorator forwarded the options must not get their default value back
        if let Some(Value::Array(headers)) = get(&options, "normalized_headers") {
            for (name, lines) in headers.iter() {
                if matches!(lines, Value::Array(lines) if lines.is_empty())
                    && !normalized.contains_key(name)
                {
                    normalized.insert(name.clone(), lines.clone());
                }
            }
        }

        if extra_option(&options, "skip_default_credentials").is_some_and(Value::is_truthy) {
            // Set by NoPrivateNetworkHttpClient on redirects to other origins, for the decorated client and the ones it decorates
            normalized.union(&php_array![
                "authorization" => Value::Array(PhpArray::new()),
                "cookie" => Value::Array(PhpArray::new()),
            ]);
            options.union(&php_array![
                "auth_basic" => Value::Null,
                "auth_bearer" => Value::Null,
                "auth_ntlm" => Value::Null,
            ]);
        }

        if let Some(headers) = get(default_options, "headers").filter(|v| v.is_truthy()) {
            normalized.union(&normalize_headers(headers)?);
        }

        options.insert("headers", Value::Array(flatten(&normalized)));
        options.insert("normalized_headers", Value::Array(normalized));

        if let Some(resolve) = get(&options, "resolve").filter(|v| v.is_truthy()).cloned() {
            let mut resolved = PhpArray::new();
            for (k, v) in iterate(&resolve) {
                let (host, ip) = resolve_entry(&k, &v)?;
                resolved.insert(host, ip);
            }
            options.insert("resolve", Value::Array(resolved));
        }

        // Option "query" is never inherited from defaults
        if !isset(&options, "query") {
            options.insert("query", Value::Array(PhpArray::new()));
        }

        report_defaults(&mut options, default_options)?;

        options.union(default_options);

        if let Some(empty_defaults) = &self.empty_defaults {
            for (k, v) in empty_defaults.iter() {
                if options.get(k).is_none_or(Value::is_null) {
                    options.insert(k.clone(), v.clone());
                }
            }
        }

        if let Some(Value::Array(default_extra)) = get(default_options, "extra") {
            let mut extra = match get(&options, "extra") {
                Some(Value::Array(extra)) => extra.clone(),
                Some(other) => {
                    return Err(type_error(format!(
                        "Unsupported operand types: {} + array",
                        other.debug_type()
                    )));
                }
                None => PhpArray::new(),
            };
            extra.union(default_extra);
            options.insert("extra", Value::Array(extra));
        }

        if let Some(resolve) = get(default_options, "resolve").filter(|v| v.is_truthy()) {
            let mut resolved = match get(&options, "resolve") {
                Some(Value::Array(resolved)) => resolved.clone(),
                _ => PhpArray::new(),
            };
            for (k, v) in iterate(resolve) {
                let (host, ip) = resolve_entry(&k, &v)?;
                if !resolved.contains_key(&host) {
                    resolved.insert(host, ip);
                }
            }
            options.insert("resolve", Value::Array(resolved));
        }

        if allow_extra_options || default_options.is_empty() {
            return Ok(options);
        }

        self.check_supported(&options, default_options)?;

        Ok(options)
    }

    /// `withOptions($options)`: the default options of a copy of a client
    /// whose default options are `default_options`.
    ///
    /// # Errors
    ///
    /// What [`Self::merge_default_options`] raises.
    pub fn with_options(
        &self,
        options: PhpArray,
        default_options: &PhpArray,
        allow_extra_options: bool,
    ) -> Result<PhpArray> {
        let mut merged =
            self.merge_default_options(options, default_options, allow_extra_options)?;
        let query = merge_default_query(&query_of(&merged), &query_of(default_options))?;
        merged.insert("query", Value::Array(query));
        Ok(merged)
    }

    /// The end of `mergeDefaultOptions()`: an error for the first option
    /// that is not one of the defaults.
    fn check_supported(&self, options: &PhpArray, default_options: &PhpArray) -> Result<()> {
        // Look for unsupported options
        for name in options.keys() {
            if default_options.contains_key(name) || name.bytes().as_ref() == b"normalized_headers"
            {
                continue;
            }
            let name = name.bytes();

            if name.as_ref() == b"auth_ntlm" {
                if options
                    .get(&Key::from("auth_ntlm"))
                    .is_none_or(Value::is_null)
                {
                    // Decorators can unset NTLM credentials without knowing if the decorated client supports NTLM
                    continue;
                }

                // The curl extension is not loaded: there is no CurlHttpClient.
                return Err(Exception::invalid_argument(format!(
                    "Option \"auth_ntlm\" is not supported by \"{}\", try installing the \"curl\" extension to use \"{}\" instead.",
                    self.class, "Symfony\\Component\\HttpClient\\CurlHttpClient"
                )));
            }

            if name.as_ref() == b"vars" {
                return Err(Exception::invalid_argument(format!(
                    "Option \"vars\" is not supported by \"{}\", try using \"{}\" instead.",
                    self.class, "Symfony\\Component\\HttpClient\\UriTemplateHttpClient"
                )));
            }

            let mut alternatives: Vec<Vec<u8>> = Vec::new();
            for k in default_options.keys() {
                let k = k.bytes();
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "PHP compares the distance with strlen($name) / 3, a float"
                )]
                let close = php2rs_compatibility_tools::value::string::levenshtein(&name, &k)
                    as f64
                    <= name.len() as f64 / 3.0;
                if close || contains(&k, &name) {
                    alternatives.push(k.into_owned());
                }
            }
            if alternatives.is_empty() {
                alternatives = default_options
                    .keys()
                    .map(|k| k.bytes().into_owned())
                    .collect();
            }

            return Err(Exception::invalid_argument(concat(&[
                b"Unsupported option \"",
                &name,
                b"\" passed to \"",
                self.class.as_bytes(),
                b"\", did you mean \"",
                &alternatives.join(&b"\", \""[..]),
                b"\"?",
            ])));
        }

        Ok(())
    }
}

/// `$options['extra'][$name] ?? null`.
fn extra_option<'a>(options: &'a PhpArray, name: &str) -> Option<&'a Value> {
    match get(options, "extra") {
        Some(Value::Array(extra)) => get(extra, name).filter(|v| !v.is_null()),
        _ => None,
    }
}

/// `$options['extra']['pre_connect'] ?? null`: the callback to call with
/// each IP address before a connection to it.
pub(crate) fn pre_connect_option(options: &PhpArray) -> Option<Value> {
    extra_option(options, "pre_connect")
        .filter(|callback| callback.is_truthy())
        .cloned()
}

/// `$options['extra']['pre_connect_max_redirects'] ?? null`.
pub(crate) fn pre_connect_max_redirects(options: &PhpArray) -> Option<i64> {
    extra_option(options, "pre_connect_max_redirects").map(numeric::int_cast)
}

/// `$preConnect($ip, $host, $port, $url)`.
///
/// # Errors
///
/// What the callback throws to refuse the address.
pub(crate) fn call_pre_connect(
    pre_connect: &Value,
    ip: &str,
    host: &str,
    port: i64,
    url: &[u8],
) -> Result<()> {
    callback::call(
        pre_connect,
        &[
            Value::from(ip),
            Value::from(host),
            Value::Int(port),
            Value::String(url.into()),
        ],
    )
    .map(drop)
}

/// Refuses an IP with an exception, as `pre_connect` does.
type AcceptIp<'a> = dyn Fn(&str) -> Result<()> + 'a;

/// `dnsLookup($host, $accept)`: the first IP address of the host that
/// `accept` doesn't refuse, IPv4 addresses first.
///
/// # Errors
///
/// What `accept` threw for the first refused address, what it throws that
/// is not a `TransportExceptionInterface`, or a `TransportException` for a
/// host without addresses.
pub(crate) fn dns_lookup(host: &str, accept: Option<&AcceptIp>) -> Result<String> {
    let (v4, mut v6): (Vec<IpAddr>, Vec<IpAddr>) = native_http_client::lookup(host)
        .into_iter()
        .partition(IpAddr::is_ipv4);
    if v6.is_empty() && ("localhost" == host || "localhost." == host) {
        v6.push(Ipv6Addr::LOCALHOST.into());
    }

    let mut rejection = None;
    for ip in v4.iter().chain(&v6).map(ToString::to_string) {
        match accept.map_or(Ok(()), |accept| accept(&ip)) {
            Ok(()) => return Ok(ip),
            Err(e) if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) => {
                rejection.get_or_insert(e);
            }
            Err(e) => return Err(e),
        }
    }

    Err(rejection
        .unwrap_or_else(|| Exception::transport(format!("Could not resolve host \"{host}\"."))))
}

const TRANSPORT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";

/// Calls what a decorator set to learn the defaults of the client it
/// decorates.
fn report_defaults(options: &mut PhpArray, default_options: &PhpArray) -> Result<()> {
    if let Some(callback) = extra_option(options, "on_default_max_redirects").cloned()
        && let Some(max_redirects) = get(default_options, "max_redirects").filter(|v| !v.is_null())
        && !max_redirects.identical(&Value::Int(DEFAULT_MAX_REDIRECTS))
    {
        // Set by NoPrivateNetworkHttpClient, which passes "max_redirects: 0", to apply the limit that the client it decorates sets by default
        let max_redirects = Value::Int(numeric::int_cast(max_redirects));
        callback::call(&callback, std::slice::from_ref(&max_redirects))?;
        edit_extra(options, |extra| {
            extra.remove(&Key::from("on_default_max_redirects"));
            if isset(extra, "pre_connect_max_redirects") {
                extra.insert("pre_connect_max_redirects", max_redirects);
            }
        });
    }

    if let Some(callback) = extra_option(options, "on_default_trace_content")
        && let Some(trace_content) = extra_option(default_options, "trace_content")
        && extra_option(options, "trace_content").is_none()
    {
        // Set by TraceableHttpClient, to apply the "trace_content" option that the client it decorates sets by default
        callback::call(callback, &[Value::Bool(trace_content.is_truthy())])?;
    }

    Ok(())
}

/// Removes the user info of a URL, so that it never ends up in reported
/// URLs, and gives it as an `Authorization` header.
fn take_userinfo(url: &mut UrlParts) -> Option<Vec<u8>> {
    let authority = url.authority.as_mut()?;
    let i = authority.iter().rposition(|&b| b == b'@')?;
    let userinfo = authority.get(2..i).unwrap_or_default();
    let (user, pass) = userinfo
        .iter()
        .position(|&b| b == b':')
        .map_or((userinfo, &b""[..]), |at| {
            (&userinfo[..at], &userinfo[at + 1..])
        });
    let credentials = concat(&[
        &php_url::rawurldecode(user),
        b":",
        &php_url::rawurldecode(pass),
    ]);
    let line = format!("Authorization: Basic {}", base64::encode(&credentials));
    *authority = concat(&[b"//", &authority[i + 1..]]);
    Some(line.into_bytes())
}

/// The `query` option, when it is an array.
pub(crate) fn query_of(options: &PhpArray) -> PhpArray {
    match get(options, "query") {
        Some(Value::Array(query)) => query.clone(),
        _ => PhpArray::new(),
    }
}

/// `mergeDefaultQuery($query, $defaultQuery)`: the `query` option merged
/// with the one of the default options, the former taking precedence.
///
/// # Errors
///
/// An `InvalidArgumentException` for a list of pairs with an invalid entry.
pub fn merge_default_query(query: &PhpArray, default_query: &PhpArray) -> Result<PhpArray> {
    if query.is_empty()
        || default_query.is_empty()
        || (!starts_with_array(query) && !starts_with_array(default_query))
    {
        let mut merged = query.clone();
        merged.union(default_query);
        return Ok(merged);
    }

    // Lists of pairs can repeat names, so they are merged as query strings and turned back into pairs
    let default_query = merge_query_string(None, default_query, false)?;
    let merged = merge_query_string(default_query.as_deref(), query, true)?.unwrap_or_default();
    Ok(PhpArray::list(
        merged
            .split(|&b| b == b'&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| {
                let (name, value) = pair
                    .iter()
                    .position(|&b| b == b'=')
                    .map_or((pair, &b""[..]), |at| (&pair[..at], &pair[at + 1..]));
                let mut entry = PhpArray::new();
                entry.insert(
                    Key::from_bytes(&php_url::rawurldecode(name)),
                    Value::String(php_url::rawurldecode(value).into()),
                );
                Value::Array(entry)
            }),
    ))
}

/// `is_array($values[0] ?? null)`.
fn starts_with_array(values: &PhpArray) -> bool {
    matches!(values.get(&Key::Int(0)), Some(Value::Array(_)))
}

/// `encodePairs($values, $option, $encoding, $streamCaster)`: a list of
/// single-entry arrays encoded, which allows repeating names:
/// `[['a' => 'b'], ['a' => 'c']]` is `a=b&a=c`. Entries with a `null`
/// value are skipped. `None` when `values` is not such a list.
///
/// # Errors
///
/// An `InvalidArgumentException` for an entry that is not a pair, or whose
/// value cannot be encoded; what `on_stream` raises.
fn encode_pairs(
    values: &PhpArray,
    option: &str,
    encoding: QueryEncoding,
    mut on_stream: Option<&mut array_body_caster::OnStream<'_>>,
) -> Result<Option<Vec<u8>>> {
    if !values.is_list() || !starts_with_array(values) {
        return Ok(None);
    }

    let stream = if on_stream.is_some() {
        ", a stream"
    } else {
        ""
    };
    let invalid = |i: usize| {
        Exception::invalid_argument(format!(
            "Invalid value for option \"{option}\": item #{i} of the list must be an array with a single name => value entry where value is a scalar, a Stringable, a BackedEnum{stream} or null."
        ))
    };
    let mut encoded: Vec<Vec<u8>> = Vec::new();

    for (i, pair) in values.values().enumerate() {
        let Value::Array(pair) = pair else {
            return Err(invalid(i));
        };
        let (1, Some((k, v))) = (pair.len(), pair.iter().next()) else {
            return Err(invalid(i));
        };

        let v = match v {
            Value::Null => continue,
            Value::Resource(_) | Value::Object(_)
                if is_stream(v)
                    && let Some(on_stream) = on_stream.as_mut() =>
            {
                let cast = array_body_caster::cast(&PhpArray::list([v.clone()]), &mut **on_stream)?;
                cast.values().next().cloned().unwrap_or_default()
            }
            Value::Object(object) => {
                if let Some(value) = object.downcast_ref::<EnumCase>().and_then(EnumCase::value) {
                    value.clone()
                } else if let Some(text) = object.to_php_string() {
                    Value::String(text)
                } else {
                    return Err(invalid(i));
                }
            }
            Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::String(_) => v.clone(),
            _ => return Err(invalid(i)),
        };

        let mut entry = PhpArray::new();
        entry.insert(k.clone(), v);
        encoded.push(
            php_url::http_build_query_with(&entry, b"&", encoding).ok_or_else(|| invalid(i))?,
        );
    }

    Ok(Some(encoded.join(&b'&')))
}

/// The array with the value of each backed enum in its place, as PHP's
/// `http_build_query()` writes them.
fn enum_values(values: &PhpArray) -> PhpArray {
    let mut out = PhpArray::new();
    for (key, value) in values.iter() {
        let value = match value {
            Value::Array(values) => Value::Array(enum_values(values)),
            Value::Object(object) => object
                .downcast_ref::<EnumCase>()
                .and_then(EnumCase::value)
                .map_or_else(|| value.clone(), Clone::clone),
            _ => value.clone(),
        };
        out.insert(key.clone(), value);
    }
    out
}

/// `is_resource($v) || $v instanceof StreamableInterface`.
fn is_stream(value: &Value) -> bool {
    match value {
        Value::Resource(_) => true,
        Value::Object(object) => ResponseValue::of(object).is_some(),
        _ => false,
    }
}

/// A URL as `parseUrl()` and `resolveUrl()` return it: each part with its
/// delimiter (`http:`, `//host`, `?query`, `#fragment`), or `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UrlParts {
    pub scheme: Option<Vec<u8>>,
    pub authority: Option<Vec<u8>>,
    pub path: Option<Vec<u8>>,
    pub query: Option<Vec<u8>>,
    pub fragment: Option<Vec<u8>>,
}

impl UrlParts {
    /// `implode('', $url)`: the URL.
    pub fn implode(&self) -> Vec<u8> {
        [
            &self.scheme,
            &self.authority,
            &self.path,
            &self.query,
            &self.fragment,
        ]
        .into_iter()
        .flatten()
        .flat_map(|part| part.iter().copied())
        .collect()
    }

    /// The array PHP passes around, keyed `scheme`, `authority`, `path`,
    /// `query` and `fragment`.
    pub fn to_array(&self) -> PhpArray {
        let mut array = PhpArray::new();
        for (name, part) in [
            ("scheme", &self.scheme),
            ("authority", &self.authority),
            ("path", &self.path),
            ("query", &self.query),
            ("fragment", &self.fragment),
        ] {
            array.insert(
                name,
                part.as_ref()
                    .map_or(Value::Null, |p| Value::String(p.as_slice().into())),
            );
        }
        array
    }

    /// The parts of such an array; a missing or non-string part is `None`.
    pub fn from_array(array: &PhpArray) -> Self {
        let part = |name: &str| match array.get(&Key::from(name)) {
            Some(Value::String(s)) => Some(s.as_bytes().to_vec()),
            _ => None,
        };
        Self {
            scheme: part("scheme"),
            authority: part("authority"),
            path: part("path"),
            query: part("query"),
            fragment: part("fragment"),
        }
    }
}

impl fmt::Display for UrlParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.implode()))
    }
}

/// `normalizeHeaders($headers)`: header lines (`Name: value`) by
/// lower-case name.
///
/// # Errors
///
/// An `InvalidArgumentException` when a header is not valid.
pub fn normalize_headers(headers: &Value) -> Result<PhpArray> {
    let mut normalized = PhpArray::new();
    // `$lines`: whether the last value of a header was given as a line
    let mut last_is_line: HashMap<Vec<u8>, bool> = HashMap::new();

    for (name, values) in iterate(headers) {
        let is_line = matches!(name, Key::Int(_));
        let values = match &values {
            Value::Object(object) => object
                .to_php_string()
                .map_or_else(|| values.clone(), Value::String),
            _ => values,
        };

        let (name, values): (Vec<u8>, Vec<Value>) = match name {
            Key::Int(index) => {
                let Value::String(line) = &values else {
                    return Err(Exception::invalid_argument(format!(
                        "Invalid value for header \"{index}\": expected string, \"{}\" given.",
                        values.debug_type()
                    )));
                };
                let line = line.as_bytes();
                let (name, value) = line
                    .iter()
                    .position(|&b| b == b':')
                    .map_or((line, &b""[..]), |i| (&line[..i], &line[i + 1..]));
                let value = value.trim_ascii_start_php();
                (name.to_vec(), vec![Value::String(value.into())])
            }
            Key::Str(name) => {
                let values = match values {
                    Value::Array(values) => values.values().cloned().collect(),
                    Value::Object(_) => {
                        return Err(Exception::invalid_argument(concat(&[
                            b"Invalid value for header \"",
                            name.as_bytes(),
                            b"\": expected string, \"",
                            values.debug_type().as_bytes(),
                            b"\" given.",
                        ])));
                    }
                    Value::Null => Vec::new(),
                    scalar => vec![scalar],
                };
                (name.as_bytes().to_vec(), values)
            }
        };

        let lc_name = name.to_ascii_lowercase();
        let key = Key::from_bytes(&lc_name);
        let follows_line = last_is_line.insert(lc_name, is_line).unwrap_or(false);
        // A line adds a value to the previous lines of the same header, anything else replaces the previous values
        let mut lines = match normalized.get(&key) {
            Some(Value::Array(lines)) if is_line && follows_line => lines.clone(),
            _ => PhpArray::new(),
        };

        for value in values {
            let value = match &value {
                Value::Array(_) => PhpString::from("Array"),
                other => other.to_php_string_or_stringable().ok_or_else(|| {
                    type_error(format!(
                        "Object of class {} could not be converted to string",
                        other.debug_type()
                    ))
                })?,
            };
            let line = concat(&[&name, b": ", value.as_bytes()]);

            let is_broken = |text: &[u8]| text.iter().any(|b| matches!(b, b'\r' | b'\n' | b'\0'));
            if is_broken(&line) {
                return Err(Exception::invalid_argument(if is_broken(&name) {
                    b"Invalid header name: CR/LF/NUL found.".to_vec()
                } else {
                    concat(&[
                        b"Invalid value for header \"",
                        &name,
                        b"\": CR/LF/NUL found.",
                    ])
                }));
            }
            push(&mut lines, Value::String(line.into()));
        }
        normalized.insert(key, Value::Array(lines));
    }

    Ok(normalized)
}

/// A request body that the client pulls in pieces: what
/// `normalizeBody()` makes of a multipart form, and the way to give a
/// streamed body (PHP's `\Closure` or generator). Its class is `Closure`.
pub struct BodyCallback {
    read: Mutex<Box<BodyFn>>,
    /// Makes the function again for each request.
    build: Option<Box<BuildFn>>,
}

/// The function of a [`BodyCallback`]: given the most bytes the client
/// wants, the next piece, empty at the end.
pub type BodyFn = dyn FnMut(usize) -> Result<Vec<u8>> + Send;

/// Makes the function of a [`BodyCallback`].
type BuildFn = dyn Fn() -> Box<BodyFn> + Send + Sync;

impl BodyCallback {
    pub fn new(f: impl FnMut(usize) -> Result<Vec<u8>> + Send + 'static) -> Self {
        Self {
            read: Mutex::new(Box::new(f)),
            build: None,
        }
    }

    /// A PHP closure that is a generator function, or an iterator that can
    /// be rewound: `build` makes the function for each request, so the
    /// body can be sent again.
    pub fn generator<F>(build: impl Fn() -> F + Send + Sync + 'static) -> Value
    where
        F: FnMut(usize) -> Result<Vec<u8>> + Send + 'static,
    {
        Value::new_object(Self {
            read: Mutex::new(Box::new(build())),
            build: Some(Box::new(move || Box::new(build()))),
        })
    }

    /// Whether each request makes the function of this body again.
    pub(crate) fn is_generator(&self) -> bool {
        self.build.is_some()
    }

    /// The body of one request, for a [`generator`](Self::generator).
    fn started(&self) -> Option<Value> {
        let build = self.build.as_ref()?;
        Some(Value::new_object(Self {
            read: Mutex::new(build()),
            build: None,
        }))
    }

    /// The callback as a PHP value.
    pub fn object(f: impl FnMut(usize) -> Result<Vec<u8>> + Send + 'static) -> Value {
        Value::new_object(Self::new(f))
    }

    /// `$body($size)`.
    ///
    /// # Errors
    ///
    /// What the callback raises.
    pub fn read(&self, size: usize) -> Result<Vec<u8>> {
        let mut f = self.read.lock().unwrap_or_else(PoisonError::into_inner);
        f(size)
    }
}

impl fmt::Debug for BodyCallback {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Closure")
    }
}

impl PhpObject for BodyCallback {
    fn class(&self) -> &'static str {
        "Closure"
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// `normalizeBody($body, $normalizedHeaders)`: a string, a stream
/// resource or a callable. A form array becomes a URL-encoded string or,
/// when it holds streams or the content type asks for it, a multipart
/// [`BodyCallback`]; `normalized_headers` gets the matching
/// `content-type` and `content-length`.
///
/// # Errors
///
/// An `InvalidArgumentException` for a body of another type, a
/// `TransportException` for a stream that cannot be read.
pub fn normalize_body(body: Value, normalized_headers: &mut PhpArray) -> Result<Value> {
    let body = match body {
        Value::Array(form) => return normalize_form(&form, normalized_headers),
        other => other,
    };

    match &body {
        Value::String(_) => Ok(body),
        Value::Object(object) if is_closure(object.as_ref()) => {
            let started = object
                .downcast_ref::<BodyCallback>()
                .and_then(BodyCallback::started);
            Ok(started.unwrap_or(body))
        }
        Value::Resource(resource) => {
            if stream::stream_get_meta_data(resource).is_err() {
                return Err(Exception::invalid_argument(format!(
                    "Option \"body\" must be string, stream resource, iterable or callable, \"{}\" given.",
                    body.debug_type()
                )));
            }
            Ok(body)
        }
        // PHP's `@stream_get_meta_data($body)` throws on anything that is
        // not a resource.
        other => Err(type_error(format!(
            "stream_get_meta_data(): Argument #1 ($stream) must be of type resource, {} given",
            other.value_name()
        ))),
    }
}

/// One part of a multipart body: its name, its header (with the boundary
/// before it), the stream holding its content, and the length announced
/// for that stream.
struct Part {
    name: Vec<u8>,
    head: Vec<u8>,
    stream: Option<Resource>,
    length: Option<i64>,
}

fn normalize_form(form: &PhpArray, normalized_headers: &mut PhpArray) -> Result<Value> {
    let mut streams: Vec<(Vec<u8>, Resource)> = Vec::new();
    let mut on_stream = |stream| {
        let k = random_token();
        streams.push((k.clone(), stream));
        Ok(Value::String(k.into()))
    };

    let body = if let Some(pairs) =
        encode_pairs(form, "body", QueryEncoding::Rfc1738, Some(&mut on_stream))?
    {
        pairs
    } else {
        let form = array_body_caster::cast(form, &mut on_stream)?;
        php_url::http_build_query(&form, b"&").unwrap_or_default()
    };
    if body.is_empty() {
        return Ok(Value::from(""));
    }

    let content_type = first_header(normalized_headers, "content-type").unwrap_or_default();
    if streams.is_empty() && !contains(&content_type, b"multipart/form-data") {
        if !contains(&content_type, b"application/x-www-form-urlencoded") {
            normalized_headers.insert(
                "content-type",
                header_list(b"Content-Type: application/x-www-form-urlencoded"),
            );
        }

        return Ok(Value::String(body.into()));
    }

    let boundary = if let Some(boundary) = multipart_boundary(&content_type) {
        boundary
    } else {
        let boundary = random_token();
        let line = concat(&[b"Content-Type: multipart/form-data; boundary=", &boundary]);
        normalized_headers.insert("content-type", header_list(&line));
        boundary
    };

    let mut parts: Vec<Part> = Vec::new();
    // `None` once it is unknown (`-1`)
    let mut content_length: Option<i64> = Some(0);

    for (i, pair) in body.split(|&b| b == b'&').enumerate() {
        let (k, v) = pair
            .iter()
            .position(|&b| b == b'=')
            .map_or((pair, &b""[..]), |at| (&pair[..at], &pair[at + 1..]));
        let mut head = if i == 0 { Vec::new() } else { b"\r\n".to_vec() };
        head.extend_from_slice(&concat(&[b"--", &boundary, b"\r\n"]));
        let k = escape_name(&php_url::urldecode(k));

        let Some(stream) = streams
            .iter()
            .find(|(key, _)| key.as_slice() == v)
            .map(|(_, stream)| stream.clone())
        else {
            head.extend_from_slice(&concat(&[
                b"Content-Disposition: form-data; name=\"",
                &k,
                b"\"\r\n\r\n",
                &php_url::urldecode(v),
            ]));
            content_length = add_length(content_length, head.len());
            parts.push(Part {
                name: k,
                head,
                stream: None,
                length: None,
            });
            continue;
        };

        let length = stream_part_head(&mut head, &k, &stream)?;
        content_length = length
            .and_then(|length| content_length?.checked_add(length))
            .and_then(|total| add_length(Some(total), head.len()));
        parts.push(Part {
            name: k,
            head,
            stream: Some(stream),
            length,
        });
    }

    let tail = concat(&[b"\r\n--", &boundary, b"--\r\n"]);
    if let Some(content_length) = add_length(content_length, tail.len()) {
        let line = format!("Content-Length: {content_length}");
        normalized_headers.insert("content-length", header_list(line.as_bytes()));
    } else {
        for part in &mut parts {
            part.length = None;
        }
    }
    parts.push(Part {
        name: Vec::new(),
        head: tail,
        stream: None,
        length: None,
    });

    Ok(multipart_callback(parts))
}

/// Adds `n` to a multipart body's length, unless it is unknown. A length
/// that is no PHP int is unknown too.
fn add_length(content_length: Option<i64>, n: usize) -> Option<i64> {
    content_length?.checked_add(i64::try_from(n).ok()?)
}

/// The content type and the length that the headers of a stream give, when
/// they are not known yet, and whether its content is encoded.
fn read_stream_headers(
    headers: &Value,
    content_type: &mut Option<Vec<u8>>,
    length: &mut Option<i64>,
) -> bool {
    let mut is_encoded = false;

    #[expect(
        clippy::needless_collect,
        reason = "the array's iterator has one direction"
    )]
    if let Value::Array(headers) = headers {
        let headers: Vec<&Value> = headers.values().collect();
        // Only the headers of the last response describe the stream when redirects were followed
        for h in headers.into_iter().rev() {
            let Value::String(h) = h else {
                continue;
            };
            let h = h.as_bytes();
            if h.starts_with(b"HTTP/") {
                break;
            }
            if starts_with_ignore_case(h, b"Content-Type: ") {
                content_type.get_or_insert_with(|| h[14..].to_vec());
            } else if starts_with_ignore_case(h, b"Content-Length: ") {
                length.get_or_insert_with(|| {
                    let digits = &h[16..];
                    if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
                        numeric::int_cast(&Value::String(digits.into()))
                    } else {
                        -1
                    }
                });
            } else if starts_with_ignore_case(h, b"Content-Encoding: ")
                || starts_with_ignore_case(h, b"Transfer-Encoding: ")
            {
                is_encoded = true;
            }
        }
    }

    is_encoded
}

/// The header of a file part: its name, file name and content type, from
/// the stream's metadata. Gives the length of the stream, when it is
/// known.
fn stream_part_head(head: &mut Vec<u8>, k: &[u8], stream: &Resource) -> Result<Option<i64>> {
    let Ok(mut meta) = stream::stream_get_meta_data(stream) else {
        return Err(Exception::transport(concat(&[
            b"Invalid \"",
            stream::get_resource_type(stream).as_bytes(),
            b"\" resource found in body part \"",
            k,
            b"\".",
        ])));
    };
    if stream::feof(stream)? {
        return Err(stream_ended(k));
    }

    // `$m += stream_context_get_options($v)['http'] ?? []`
    if let Some(Value::Array(http)) =
        stream::stream_context_get_options(stream)?.get(&Key::from("http"))
    {
        for (key, value) in http.iter() {
            if meta.get(key).is_none() {
                meta.insert(key.clone(), value.clone());
            }
        }
    }

    let meta_string = |name: &str| match meta.get(&Key::from(name)) {
        Some(Value::String(s)) => Some(s.as_bytes().to_vec()),
        _ => None,
    };
    let filename = meta_string("filename")
        .or_else(|| meta_string("uri"))
        .unwrap_or_else(|| b"unknown".to_vec());
    let filename = escape_name(php2rs_compatibility_tools::value::path::basename(&filename));
    let mut content_type = meta_string("content_type");

    // `$m['wrapper_data']`: a `StreamWrapper`'s response headers, or the
    // header lines of PHP's `http://` wrapper.
    let wrapper_data = meta.get(&Key::from("wrapper_data")).cloned();
    let stream_wrapper = match &wrapper_data {
        Some(Value::Object(object)) => object
            .downcast_ref::<StreamWrapperObject>()
            .map(|w| Response::clone(w.get_response())),
        _ => None,
    };
    let mut length: Option<i64> = None;
    let headers = if let Some(response) = stream_wrapper {
        response.get_info(Some("response_headers"))
    } else {
        length = stream_length(stream, &meta)?;
        if length.is_some_and(|length| 0 >= length) {
            return Err(stream_ended(k));
        }
        wrapper_data.unwrap_or(Value::Null)
    };
    let is_encoded = read_stream_headers(&headers, &mut content_type, &mut length);

    if content_type.is_none()
        && meta_string("wrapper_type").as_deref() == Some(b"plainfile")
        && let Some(uri) = meta_string("uri")
    {
        content_type = symfony_mime::MimeTypes::get_default()
            .guess_mime_type(&uri)
            .ok()
            .flatten()
            .map(String::into_bytes);
    }
    let content_type = content_type.unwrap_or_else(|| b"application/octet-stream".to_vec());

    head.extend_from_slice(&concat(&[
        b"Content-Disposition: form-data; name=\"",
        k,
        b"\"; filename=\"",
        &filename,
        b"\"\r\nContent-Type: ",
        &content_type,
        b"\r\n\r\n",
    ]));
    Ok(length.filter(|&length| !is_encoded && 0 <= length))
}

/// The multipart body as the client reads it.
fn multipart_callback(parts: Vec<Part>) -> Value {
    // PHP's generator, created with $CHUNK_SIZE, wrapped in a closure that
    // returns its next non-empty piece.
    let mut parts = parts.into_iter();
    let mut current: Option<Part> = None;
    BodyCallback::object(move |_| {
        loop {
            if let Some(part) = &mut current {
                if !part.head.is_empty() {
                    return Ok(mem::take(&mut part.head));
                }
                if let Some(stream) = &part.stream
                    && !stream::feof(stream)?
                {
                    let Some(piece) = stream::fread(stream, CHUNK_SIZE_I64)? else {
                        let mut message =
                            b"Error while reading uploaded stream for body part \"".to_vec();
                        message.extend_from_slice(&part.name);
                        message.extend_from_slice(b"\".");
                        return Err(Exception::transport(message));
                    };
                    let piece = piece.as_bytes();
                    if let Some(length) = &mut part.length {
                        *length -= i64::try_from(piece.len()).unwrap_or(i64::MAX);
                        if 0 > *length {
                            return Err(broken_part("longer", &part.name));
                        }
                    }
                    if !piece.is_empty() {
                        return Ok(piece.to_vec());
                    }
                    continue;
                }
                if part.length.is_some_and(|length| 0 != length) {
                    return Err(broken_part("shorter", &part.name));
                }
            }
            current = parts.next();
            if current.is_none() {
                return Ok(Vec::new());
            }
        }
    })
}

/// The error for a stream that does not have the announced length.
fn broken_part(comparison: &str, name: &[u8]) -> Exception {
    Exception::transport(concat(&[
        b"Uploaded stream is ",
        comparison.as_bytes(),
        b" than expected for body part \"",
        name,
        b"\".",
    ]))
}

/// `substr(strtr(base64_encode(random_bytes(16)), '+/', '-_'), 0, -2)`.
fn random_token() -> Vec<u8> {
    let mut bytes = [0; 16];
    // Without an OS random source PHP's random_bytes() throws; the bytes
    // here are only unique tokens, which the zeroes keep for one part.
    let _ = getrandom::fill(&mut bytes);
    let mut encoded: Vec<u8> = base64::encode(&bytes)
        .bytes()
        .map(|b| match b {
            b'+' => b'-',
            b'/' => b'_',
            other => other,
        })
        .collect();
    encoded.truncate(encoded.len().saturating_sub(2));
    encoded
}

/// `str_replace(['"', "\r", "\n"], ['%22', '%0D', '%0A'], $name)`.
fn escape_name(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(name.len());
    for &b in name {
        match b {
            b'"' => out.extend_from_slice(b"%22"),
            b'\r' => out.extend_from_slice(b"%0D"),
            b'\n' => out.extend_from_slice(b"%0A"),
            other => out.push(other),
        }
    }
    out
}

/// The boundary of a `multipart/form-data; boundary=` content type, quoted
/// or as a token.
fn multipart_boundary(content_type: &[u8]) -> Option<Vec<u8>> {
    const PREFIX: &[u8] = b"multipart/form-data; boundary=";
    let is_token = |b: &u8| b.is_ascii_alphanumeric() || b"-!#$%&'*+.^_`|~".contains(b);
    let mut from = 0;
    while let Some(at) = find(&content_type[from..], PREFIX) {
        let rest = &content_type[from + at + PREFIX.len()..];
        if let Some(quoted) = rest.strip_prefix(b"\"") {
            let n = quoted
                .iter()
                .take_while(|&&b| !matches!(b, b'"' | b'\r' | b'\n'))
                .count();
            if 0 < n && quoted.get(n) == Some(&b'"') {
                return Some(quoted[..n].to_vec());
            }
        } else {
            let n = rest.iter().take_while(|b| is_token(b)).count();
            if 0 < n {
                return Some(rest[..n].to_vec());
            }
        }
        from += at + 1;
    }
    None
}

/// `0 === stripos($h, $prefix)`.
fn starts_with_ignore_case(h: &[u8], prefix: &[u8]) -> bool {
    h.len() >= prefix.len() && h[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// The bytes of a stream after its position, `fstat($v)['size'] -
/// ftell($v)`, when its size is known and not zero.
fn stream_length(stream: &Resource, meta: &PhpArray) -> Result<Option<i64>> {
    if matches!(meta.get(&Key::from("seekable")), Some(Value::Bool(false))) {
        return Ok(None);
    }
    let Some(position) = stream::ftell(stream)? else {
        return Ok(None);
    };
    if stream::fseek(stream, 0, 2)? != 0 {
        return Ok(None);
    }
    let size = stream::ftell(stream)?.unwrap_or(0);
    stream::fseek(stream, position, 0)?;
    Ok((0 < size).then(|| size - position))
}

fn stream_ended(k: &[u8]) -> Exception {
    Exception::transport(concat(&[
        b"Uploaded stream ended for body part \"",
        k,
        b"\".",
    ]))
}

/// `dechunk($body)`: a chunked request body, decoded.
///
/// # Errors
///
/// A `TransportException` when the body is not complete, valid chunked
/// encoding.
pub fn dechunk(body: &[u8]) -> Result<Vec<u8>> {
    let mut dechunker = Dechunker::new();
    match dechunker.dechunk(body) {
        Ok(body) if dechunker.is_finished() => Ok(body),
        _ => Err(Exception::transport(
            "Request body has broken chunked encoding.",
        )),
    }
}

/// `normalizePeerFingerprint($fingerprint)`: hashes by algorithm.
///
/// # Errors
///
/// An `InvalidArgumentException` for a string of unknown length or a value
/// of another type.
pub fn normalize_peer_fingerprint(fingerprint: &Value) -> Result<PhpArray> {
    let mut normalized = PhpArray::new();
    match fingerprint {
        Value::String(fingerprint) => {
            let fingerprint: Vec<u8> = fingerprint
                .as_bytes()
                .iter()
                .copied()
                .filter(|&b| b != b':')
                .collect();
            let value = Value::String(fingerprint.as_slice().into());
            match fingerprint.len() {
                32 => normalized.insert("md5", value),
                40 => normalized.insert("sha1", value),
                44 => normalized.insert("pin-sha256", Value::Array(PhpArray::list([value]))),
                64 => normalized.insert("sha256", value),
                _ => {
                    return Err(Exception::invalid_argument(concat(&[
                        b"Cannot auto-detect fingerprint algorithm for \"",
                        &fingerprint,
                        b"\".",
                    ])));
                }
            }
        }
        Value::Array(fingerprints) => {
            for (algo, hash) in fingerprints.iter() {
                let value = if algo.bytes().as_ref() == b"pin-sha256" {
                    Value::Array(php2rs_compatibility_tools::value::object::to_array(hash))
                } else {
                    let hash = ops::to_string(hash)?;
                    Value::String(
                        hash.as_bytes()
                            .iter()
                            .copied()
                            .filter(|&b| b != b':')
                            .collect::<Vec<u8>>()
                            .into(),
                    )
                };
                normalized.insert(algo.clone(), value);
            }
        }
        other => {
            return Err(Exception::invalid_argument(format!(
                "Option \"peer_fingerprint\" must be string or array, \"{}\" given.",
                other.debug_type()
            )));
        }
    }
    Ok(normalized)
}

/// `jsonEncode($value, $flags, $maxDepth)`; `None` flags are
/// `JSON_HEX_TAG | JSON_HEX_APOS | JSON_HEX_AMP | JSON_HEX_QUOT |
/// JSON_PRESERVE_ZERO_FRACTION`.
///
/// # Errors
///
/// An `InvalidArgumentException` when the value cannot be encoded.
pub fn json_encode(value: &Value, flags: Option<i64>, max_depth: usize) -> Result<String> {
    use php2rs_compatibility_tools::value::json::{
        JSON_HEX_AMP, JSON_HEX_APOS, JSON_HEX_QUOT, JSON_HEX_TAG, JSON_PRESERVE_ZERO_FRACTION,
        JSON_THROW_ON_ERROR,
    };
    let flags = flags.unwrap_or(
        JSON_HEX_TAG | JSON_HEX_APOS | JSON_HEX_AMP | JSON_HEX_QUOT | JSON_PRESERVE_ZERO_FRACTION,
    );
    match json::encode(value, flags | JSON_THROW_ON_ERROR, max_depth) {
        Ok(json::Encoded {
            json: Some(json), ..
        }) => Ok(json),
        Ok(json::Encoded { error, .. }) => Err(Exception::invalid_argument(format!(
            "Invalid value for \"json\" option: {}",
            error.map_or("", |e| e.message())
        ))),
        Err(json::EncodeFailure::Json { error, .. }) => Err(Exception::invalid_argument(format!(
            "Invalid value for \"json\" option: {}",
            error.message()
        ))),
        Err(json::EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
    }
}

/// `resolveUrl($url, $base, $queryDefaults)`: `url` resolved against
/// `base` (RFC 3986, section 5.2.2).
///
/// # Errors
///
/// An `InvalidArgumentException` when the URL cannot be resolved.
pub fn resolve_url(
    mut url: UrlParts,
    base: Option<&UrlParts>,
    query_defaults: &PhpArray,
) -> Result<UrlParts> {
    let given_url = url.clone();

    if let Some(base) = base
        && base.scheme.is_none()
        && base.authority.as_deref().is_none_or(<[u8]>::is_empty)
        && base.scheme.as_deref().is_none_or(<[u8]>::is_empty)
    {
        return Err(Exception::invalid_argument(concat(&[
            b"Invalid \"base_uri\" option: host or scheme is missing",
            &quote_url_for_message(&base.implode(), b" in "),
            b".",
        ])));
    }

    if url.scheme.is_none() && base.is_none_or(|base| base.scheme.is_none()) {
        return Err(Exception::invalid_argument(concat(&[
            b"Invalid URL: scheme is missing",
            &quote_url_for_message(&base.unwrap_or(&url).implode(), b" in "),
            b". Did you forget to add \"http(s)://\"?",
        ])));
    }

    let Some(base) = base else {
        if url.scheme.as_deref().unwrap_or_default().is_empty()
            && url.authority.as_deref().unwrap_or_default().is_empty()
        {
            return Err(Exception::invalid_argument(concat(&[
                b"Invalid URL: no \"base_uri\" option was provided and host or scheme is missing in \"",
                &url.implode(),
                b"\".",
            ])));
        }
        url.path = Some(remove_dot_segments(url.path.as_deref().unwrap_or_default()));
        return finish_url(url, &given_url);
    };

    if url.scheme.is_some() {
        url.path = Some(remove_dot_segments(url.path.as_deref().unwrap_or_default()));
    } else {
        if url.authority.is_some() {
            url.path = Some(remove_dot_segments(url.path.as_deref().unwrap_or_default()));
        } else {
            match url.path.take() {
                None => {
                    url.path.clone_from(&base.path);
                    if url.query.is_none() {
                        url.query.clone_from(&base.query);
                    }
                }
                Some(path) => {
                    let path = if path.first() == Some(&b'/') {
                        path
                    } else if let Some(base_path) = &base.path {
                        let mut segments: Vec<&[u8]> = base_path.split(|&b| b == b'/').collect();
                        segments.pop();
                        segments.push(&path);
                        segments.join(&b'/')
                    } else {
                        concat(&[b"/", &path])
                    };

                    url.path = Some(remove_dot_segments(&path));
                }
            }

            url.authority.clone_from(&base.authority);

            if !query_defaults.is_empty() {
                let query = url
                    .query
                    .as_deref()
                    .map_or(&b""[..], |q| q.get(1..).unwrap_or_default());
                let merged =
                    merge_query_string(Some(query), query_defaults, false)?.unwrap_or_default();
                url.query = Some(concat(&[b"?", &merged]));
            }
        }

        url.scheme.clone_from(&base.scheme);
    }

    finish_url(url, &given_url)
}

fn finish_url(mut url: UrlParts, given_url: &UrlParts) -> Result<UrlParts> {
    if url.path.as_deref().is_none_or(<[u8]>::is_empty) {
        url.path = Some(b"/".to_vec());
    }

    if url.query.as_deref() == Some(b"?") {
        url.query = None;
    }

    if url.scheme.is_some() && url.authority.is_none() {
        return Err(Exception::invalid_argument(concat(&[
            b"Invalid URL: host is missing",
            &quote_url_for_message(&given_url.implode(), b" in "),
            b".",
        ])));
    }

    Ok(url)
}

/// The host of `url` in ASCII, with its port when it is not the default
/// one (0).
fn normalize_host(url: &[u8], host: &[u8], port: i64) -> Result<Vec<u8>> {
    let mut host = idn_to_ascii(host).unwrap_or_else(|| host.to_ascii_lowercase());
    // Transports percent-decode or IDN-convert such hosts on their own, to another name than the one that decorators check and pin
    if !(host.starts_with(b"[") && host.ends_with(b"]"))
        && host.iter().any(|&b| b == b'%' || !b.is_ascii())
    {
        return Err(malformed(
            url,
            b": percent-encoded and invalid IDN hosts are not allowed.",
        ));
    }
    if port != 0 {
        host.push(b':');
        host.extend_from_slice(port.to_string().as_bytes());
    }
    Ok(host)
}

/// `parseUrl($url, $query, $allowedSchemes)`: a URL's parts, with its
/// encoding fixed and `query` merged into its query string.
/// `allowed_schemes` (scheme and default port) defaults to `http` (80) and
/// `https` (443).
///
/// # Errors
///
/// An `InvalidArgumentException` for a malformed URL or a scheme that is
/// not allowed.
pub fn parse_url(
    url: &[u8],
    query: &PhpArray,
    allowed_schemes: Option<&[(&str, i64)]>,
) -> Result<UrlParts> {
    let allowed_schemes = allowed_schemes.unwrap_or(&[("http", 80), ("https", 443)]);
    let before_query = url
        .iter()
        .position(|&b| b == b'?' || b == b'#')
        .unwrap_or(url.len());

    if url
        .iter()
        .position(|&b| b == b'\\')
        .is_some_and(|i| i < before_query)
    {
        return Err(malformed(url, b": backslashes are not allowed."));
    }
    if url.iter().any(|&b| matches!(b, b'\r' | b'\n' | b'\t')) {
        return Err(malformed(url, b": CR/LF/TAB characters are not allowed."));
    }
    if let (Some(&first), Some(&last)) = (url.first(), url.last())
        && (first <= 32 || last <= 32)
    {
        return Err(malformed(
            url,
            b": leading/trailing ASCII control characters or spaces are not allowed.",
        ));
    }

    let tail: &[u8] = if before_query == url.len() { b"#" } else { b"" };

    let Some(mut parts) = php_url::parse_url(&concat(&[url, tail])) else {
        return Err(malformed(url, b"."));
    };

    if !query.is_empty() {
        parts.query = merge_query_string(parts.query.as_deref(), query, true)?;
    }

    let mut scheme = parts.scheme.clone();
    let mut host = parts.host.clone();

    if !truthy(scheme.as_deref()) && truthy(host.as_deref()) && !url.starts_with(b"//") {
        parts = php_url::parse_url(&concat(&[b":/", url, tail])).unwrap_or_default();
        parts.path = Some(
            parts
                .path
                .as_deref()
                .and_then(|p| p.get(2..))
                .unwrap_or_default()
                .to_vec(),
        );
        scheme = None;
        host = None;
    }

    let mut port = parts.port.unwrap_or(0);

    let scheme = match scheme {
        None => None,
        Some(scheme) => {
            let scheme = scheme.to_ascii_lowercase();
            let Some(&(_, default_port)) = allowed_schemes
                .iter()
                .find(|(name, _)| name.as_bytes() == scheme.as_slice())
            else {
                let expected: Vec<&str> = allowed_schemes.iter().map(|(name, _)| *name).collect();
                return Err(Exception::invalid_argument(concat(&[
                    b"Unsupported scheme",
                    &quote_url_for_message(url, b" in "),
                    b": \"",
                    expected.join("\" or \"").as_bytes(),
                    b"\" expected.",
                ])));
            };

            if default_port == port {
                port = 0;
            }
            Some(concat(&[&scheme, b":"]))
        }
    };

    let host = host
        .map(|host| normalize_host(url, &host, port))
        .transpose()?;

    for part in [
        &mut parts.user,
        &mut parts.pass,
        &mut parts.path,
        &mut parts.query,
        &mut parts.fragment,
    ]
    .into_iter()
    .flatten()
    {
        *part = encode_part(&decode_unreserved(part));
    }

    let authority = host.map(|host| authority(parts.user.as_deref(), parts.pass.as_deref(), &host));

    Ok(UrlParts {
        scheme,
        authority,
        path: parts.path.filter(|p| !p.is_empty()),
        query: parts.query.map(|q| concat(&[b"?", &q])),
        fragment: parts
            .fragment
            .filter(|_| tail.is_empty())
            .map(|f| concat(&[b"#", &f])),
    })
}

/// `'//'.$user.':'.$pass.'@'.$host`, without the parts that are missing.
fn authority(user: Option<&[u8]>, pass: Option<&[u8]>, host: &[u8]) -> Vec<u8> {
    let mut authority = b"//".to_vec();
    if let Some(user) = user {
        authority.extend_from_slice(user);
        if let Some(pass) = pass {
            authority.push(b':');
            authority.extend_from_slice(pass);
        }
        authority.push(b'@');
    }
    authority.extend_from_slice(host);
    authority
}

fn malformed(url: &[u8], reason: &[u8]) -> Exception {
    Exception::invalid_argument(concat(&[
        b"Malformed URL",
        &quote_url_for_message(url, b" "),
        reason,
    ]))
}

/// `quoteUrlForMessage($url, $prefix)`: a URL quoted for an exception
/// message, or nothing when the URL might contain credentials.
fn quote_url_for_message(url: &[u8], prefix: &[u8]) -> Vec<u8> {
    if url.contains(&b'@') {
        return Vec::new();
    }
    concat(&[prefix, b"\"", url, b"\""])
}

/// PHP's `idn_to_ascii($host, IDNA_DEFAULT | IDNA_USE_STD3_RULES |
/// IDNA_CHECK_BIDI | IDNA_CHECK_CONTEXTJ | IDNA_NONTRANSITIONAL_TO_ASCII,
/// INTL_IDNA_VARIANT_UTS46)`: `None` (PHP's `false`) on any error.
fn idn_to_ascii(host: &[u8]) -> Option<Vec<u8>> {
    use idna::uts46::{AsciiDenyList, DnsLength, Hyphens, Uts46};
    Uts46::new()
        .to_ascii(
            host,
            AsciiDenyList::STD3,
            Hyphens::Check,
            DnsLength::VerifyAllowRootDot,
        )
        .ok()
        .map(|ascii| ascii.into_owned().into_bytes())
}

/// `preg_replace_callback('/(?<!%)(?<!%[0-9A-F])%(?:2[DE]|3[0-9]|[46][1-9A-F]|5F|[57][0-9A]|7E)++/i',
/// fn ($m) => rawurldecode($m[0]), $part)`: percent-encoded unreserved
/// characters (RFC 3986, section 2.3) decoded. A triplet that follows a `%`
/// or a `%` and one hex digit is kept: decoded, it would complete a new
/// triplet.
fn decode_unreserved(part: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(part.len());
    let mut i = 0;
    while i < part.len() {
        let completes_triplet = match part[..i] {
            [.., b'%'] => true,
            [.., b'%', digit] => digit.is_ascii_hexdigit(),
            _ => false,
        };
        if part[i] == b'%'
            && !completes_triplet
            && let Some(byte) = part
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok())
            && part[i + 1].is_ascii_hexdigit()
            && (byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'))
        {
            out.push(byte);
            i += 3;
            continue;
        }
        out.push(part[i]);
        i += 1;
    }
    out
}

/// `preg_replace_callback("#[^-A-Za-z0-9._~!$&/'()[\]*+,;=:@{}%]++#",
/// fn ($m) => rawurlencode($m[0]), $part)` (RFC 3986, section 3.3).
fn encode_part(part: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(part.len());
    for &b in part {
        if b.is_ascii_alphanumeric() || b"-._~!$&/'()[]*+,;=:@{}%".contains(&b) {
            out.push(b);
        } else {
            out.extend_from_slice(&php_url::rawurlencode(&[b]));
        }
    }
    out
}

/// `removeDotSegments($path)` (RFC 3986, section 5.2.4).
pub fn remove_dot_segments(path: &[u8]) -> Vec<u8> {
    let mut path = path.to_vec();
    if path.ends_with(b"/.") || path.ends_with(b"/..") {
        path.push(b'/');
    }

    // The result is a list of segments, to keep the cost linear
    let mut segments: Vec<&[u8]> = Vec::new();
    let mut rest = path.as_slice();

    while !matches!(rest, b"" | b"." | b"..") {
        if let Some(after) = rest
            .strip_prefix(b"../")
            .or_else(|| rest.strip_prefix(b"./"))
        {
            rest = after;
        } else if rest.starts_with(b"/./") {
            rest = &rest[2..];
        } else if rest.starts_with(b"/../") {
            segments.pop();
            rest = &rest[3..];
        } else {
            let end = rest
                .iter()
                .skip(1)
                .position(|&b| b == b'/')
                .map_or(rest.len(), |i| i + 1);
            let (segment, after) = rest.split_at(end);
            segments.push(segment);
            rest = after;
        }
    }

    segments.concat()
}

/// `mergeQueryString($queryString, $queryArray, $replace)`: `query_array`
/// encoded and merged into `query_string`, replacing its keys when
/// `replace` (a `null` value then removes the key), else only adding
/// missing ones.
///
/// # Errors
///
/// An `InvalidArgumentException` for a list of pairs with an invalid
/// entry, or for an object in another `query_array`, which php-value's
/// `http_build_query()` does not encode.
pub fn merge_query_string(
    query_string: Option<&[u8]>,
    query_array: &PhpArray,
    replace: bool,
) -> Result<Option<Vec<u8>>> {
    if query_array.is_empty() {
        return Ok(query_string.map(<[u8]>::to_vec));
    }

    let mut query = PhpArray::new();

    if let Some(query_string) = query_string {
        for v in query_string.split(|&b| b == b'&') {
            if v.is_empty() {
                continue;
            }
            let name = v.split(|&b| b == b'=').next().unwrap_or_default();
            let k = Key::from_bytes(&php_url::urldecode(name));
            let joined = match query.get(&k) {
                Some(Value::String(existing)) => concat(&[existing.as_bytes(), b"&", v]),
                _ => v.to_vec(),
            };
            query.insert(k, Value::String(joined.into()));
        }
    }

    let encoded_pairs = encode_pairs(query_array, "query", QueryEncoding::Rfc3986, None)?;
    let is_pair_list = encoded_pairs.is_some();
    if replace {
        for (k, v) in query_array.iter() {
            let entry = match v {
                Value::Array(pair) if is_pair_list => pair.iter().next(),
                _ => Some((k, v)),
            };
            if let Some((k, Value::Null)) = entry {
                query.remove(k);
            }
        }
    }

    let Some(mut encoded) = encoded_pairs.or_else(|| {
        php_url::http_build_query_with(&enum_values(query_array), b"&", QueryEncoding::Rfc3986)
    }) else {
        return Err(Exception::invalid_argument(
            "Invalid query-string value: objects are not supported.",
        ));
    };
    let mut pairs = PhpArray::new();

    if !encoded.is_empty() {
        if encoded.contains(&b'%') {
            // https://tools.ietf.org/html/rfc3986#section-2.3 + some chars not encoded by browsers
            encoded = unescape_browser_chars(&encoded);
        }

        for v in encoded.split(|&b| b == b'&') {
            let name = v.split(|&b| b == b'=').next().unwrap_or_default();
            let k = Key::from_bytes(&php_url::rawurldecode(name));
            let joined = match pairs.get(&k) {
                Some(Value::String(existing)) if is_pair_list => {
                    concat(&[existing.as_bytes(), b"&", v])
                }
                _ => v.to_vec(),
            };
            pairs.insert(k, Value::String(joined.into()));
        }
    }

    if replace {
        for (k, v) in pairs.iter() {
            query.insert(k.clone(), v.clone());
        }
    } else {
        query.union(&pairs);
    }

    let joined: Vec<Vec<u8>> = query
        .values()
        .map(|v| {
            v.as_string()
                .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
        })
        .collect();
    Ok(Some(joined.join(&b'&')))
}

/// The `strtr()` that keeps `! $ ( ) * / : ; @ [ ]` unencoded.
fn unescape_browser_chars(encoded: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(encoded.len());
    let mut i = 0;
    while i < encoded.len() {
        let replacement = match encoded.get(i..i + 3) {
            Some(b"%21") => Some(b'!'),
            Some(b"%24") => Some(b'$'),
            Some(b"%28") => Some(b'('),
            Some(b"%29") => Some(b')'),
            Some(b"%2A") => Some(b'*'),
            Some(b"%2F") => Some(b'/'),
            Some(b"%3A") => Some(b':'),
            Some(b"%3B") => Some(b';'),
            Some(b"%40") => Some(b'@'),
            Some(b"%5B") => Some(b'['),
            Some(b"%5D") => Some(b']'),
            _ => None,
        };
        if let Some(b) = replacement {
            out.push(b);
            i += 3;
        } else {
            out.push(encoded[i]);
            i += 1;
        }
    }
    out
}

/// What `getProxy()` gives: the proxy's `tcp://` or `ssl://` address,
/// its `Proxy-Authorization` value, and the `no_proxy` rules.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(clippy::struct_field_names, reason = "the keys of PHP's array")]
pub struct Proxy {
    /// `$proxy['url']`.
    pub url: String,
    /// `$proxy['auth']`.
    pub auth: Option<Vec<u8>>,
    /// `$proxy['no_proxy']`.
    pub no_proxy: Vec<String>,
}

/// Changes the process made to variables: a value, or `None` once unset.
type Changes = LazyLock<Mutex<HashMap<String, Option<String>>>>;

/// Changes to `$_SERVER`.
static SERVER_CHANGES: Changes = LazyLock::new(Mutex::default);
/// Changes to `$_ENV`, or made with `putenv()`.
static ENV_CHANGES: Changes = LazyLock::new(Mutex::default);

fn change(changes: &Changes, name: &str, value: Option<&str>) {
    changes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_owned(), value.map(str::to_owned));
}

/// The variable `name` of the environment, with `changes`.
fn changed_var(changes: &Changes, name: &str) -> Option<String> {
    changes
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(name)
        .cloned()
        .unwrap_or_else(|| std::env::var(name).ok())
}

/// `$_SERVER[$name] = $value`, or `unset($_SERVER[$name])` for `None`:
/// PHP's CLI fills `$_SERVER` from the environment, and a script may
/// change it without changing the environment.
pub fn set_server_var(name: &str, value: Option<&str>) {
    change(&SERVER_CHANGES, name, value);
}

/// `putenv("$name=$value")`, or `putenv($name)` for `None`, for what this
/// component reads from the environment (`HTTP_PROXY`). The environment of
/// the process does not change: Rust cannot do that safely.
pub fn set_env_var(name: &str, value: Option<&str>) {
    change(&ENV_CHANGES, name, value);
}

/// `$_SERVER[$name]` of a CLI process: its environment, with the changes
/// of [`set_server_var`].
pub(crate) fn server_var(name: &str) -> Option<String> {
    changed_var(&SERVER_CHANGES, name)
}

/// `getProxyUrl($proxy, $url)`: the `proxy` option, else the
/// `http_proxy`, `HTTP_PROXY`, `all_proxy` or `ALL_PROXY` variables (for
/// `https:`, `https_proxy` or `HTTPS_PROXY` first), as PHP's CLI reads
/// them: `HTTP_PROXY` from the environment, the others from `$_SERVER`.
pub fn get_proxy_url(proxy: Option<&[u8]>, url: &UrlParts) -> Option<Vec<u8>> {
    if let Some(p) = proxy {
        return Some(p.to_vec());
    }
    // Ignore HTTP_PROXY except on the CLI to work around httpoxy set of vulnerabilities, and read it from
    // the environment there, since HTTP workers that run on the CLI put request headers in $_SERVER
    let mut found = server_var("http_proxy")
        .or_else(|| changed_var(&ENV_CHANGES, "HTTP_PROXY"))
        .or_else(|| server_var("all_proxy"))
        .or_else(|| server_var("ALL_PROXY"));
    if url.scheme.as_deref() == Some(b"https:") {
        found = server_var("https_proxy")
            .or_else(|| server_var("HTTPS_PROXY"))
            .or(found);
    }
    found.map(String::into_bytes)
}

/// `getProxy($proxy, $url, $noProxy)`: the `proxy` option, else the
/// `http_proxy`, `HTTP_PROXY`, `all_proxy` or `ALL_PROXY` variables (for
/// `https:`, `https_proxy` or `HTTPS_PROXY` first), as PHP's CLI reads
/// them from `$_SERVER`.
///
/// # Errors
///
/// A `TransportException` for a proxy without host or with another scheme
/// than `http` or `https`.
pub fn get_proxy(
    proxy: Option<&[u8]>,
    url: &UrlParts,
    no_proxy: Option<&[u8]>,
) -> Result<Option<Proxy>> {
    let proxy = get_proxy_url(proxy, url);
    let Some(proxy) = proxy else {
        return Ok(None);
    };

    let parsed = php2rs_compatibility_tools::value::url::parse_url(&proxy);
    let host = parsed.as_ref().and_then(|p| p.host.clone());
    let Some(host) = host else {
        return Err(Exception::transport("Invalid HTTP proxy: host is missing."));
    };
    let scheme = parsed
        .as_ref()
        .and_then(|p| p.scheme.clone())
        .unwrap_or_else(|| b"http".to_vec());
    let port = parsed.as_ref().and_then(|p| p.port);
    let host = String::from_utf8_lossy(&host).into_owned();
    let url = match scheme.as_slice() {
        b"http" => format!(
            "tcp://{host}:{}",
            port.map_or_else(|| "80".to_owned(), |p| p.to_string())
        ),
        b"https" => format!(
            "ssl://{host}:{}",
            port.map_or_else(|| "443".to_owned(), |p| p.to_string())
        ),
        other => {
            return Err(Exception::transport(format!(
                "Unsupported proxy scheme \"{}\": \"http\" or \"https\" expected.",
                String::from_utf8_lossy(other)
            )));
        }
    };

    let no_proxy = match no_proxy {
        Some(n) => String::from_utf8_lossy(n).into_owned(),
        None => server_var("no_proxy")
            .or_else(|| server_var("NO_PROXY"))
            .unwrap_or_default(),
    };
    let no_proxy: Vec<String> = if no_proxy.is_empty() || no_proxy == "0" {
        Vec::new()
    } else {
        // preg_split('/[\s,]+/', $noProxy)
        let mut rules = vec![String::new()];
        let mut in_separator = false;
        for c in no_proxy.chars() {
            if c.is_ascii_whitespace() || c == ',' || c == '\x0B' {
                if !in_separator {
                    rules.push(String::new());
                }
                in_separator = true;
            } else {
                in_separator = false;
                if let Some(last) = rules.last_mut() {
                    last.push(c);
                }
            }
        }
        rules
    };

    let auth = parsed.as_ref().and_then(|p| p.user.clone()).map(|user| {
        let pass = parsed
            .as_ref()
            .and_then(|p| p.pass.clone())
            .unwrap_or_default();
        let credentials = [
            php2rs_compatibility_tools::value::url::rawurldecode(&user),
            b":".to_vec(),
            php2rs_compatibility_tools::value::url::rawurldecode(&pass),
        ]
        .concat();
        [
            b"Basic ".as_slice(),
            php2rs_compatibility_tools::value::base64::encode(&credentials).as_bytes(),
        ]
        .concat()
    });

    Ok(Some(Proxy {
        url,
        auth,
        no_proxy,
    }))
}

/// `shouldBuffer($headers)`: whether a response with these normalized
/// headers is text, JSON or XML.
pub fn should_buffer(headers: &PhpArray) -> bool {
    let Some(content_type) = first_header(headers, "content-type") else {
        return false;
    };
    let content_type = match content_type.iter().position(|&b| b == b';') {
        Some(i) => &content_type[..i],
        None => &content_type[..],
    };
    let lower = content_type.to_ascii_lowercase();
    if lower.starts_with(b"text/") {
        return true;
    }
    let Some(subtype) = lower.strip_prefix(b"application/") else {
        return false;
    };
    // `$` also matches before a final newline.
    let subtype = subtype.strip_suffix(b"\n").unwrap_or(subtype);
    let suffix = |name: &[u8]| {
        subtype == name
            || subtype
                .strip_suffix(name)
                .and_then(|rest| rest.strip_suffix(b"+"))
                .is_some_and(|rest| !rest.is_empty())
    };
    suffix(b"json") || suffix(b"xml")
}

// PHP array helpers.

fn get<'a>(array: &'a PhpArray, name: &str) -> Option<&'a Value> {
    array.get(&Key::from(name))
}

/// `isset($array[$name])`.
fn isset(array: &PhpArray, name: &str) -> bool {
    get(array, name).is_some_and(|v| !v.is_null())
}

fn take_array(array: &mut PhpArray, name: &str) -> PhpArray {
    match array.remove(&Key::from(name)) {
        Some(Value::Array(a)) => a,
        _ => PhpArray::new(),
    }
}

/// `$headers[$name][0] ?? null`.
fn first_header(headers: &PhpArray, name: &str) -> Option<Vec<u8>> {
    match get(headers, name)? {
        Value::Array(lines) => lines
            .values()
            .next()
            .and_then(Value::as_string)
            .map(|s| s.as_bytes().to_vec()),
        _ => None,
    }
}

fn header_list(line: &[u8]) -> Value {
    Value::Array(PhpArray::list([Value::String(line.into())]))
}

fn push(array: &mut PhpArray, value: Value) {
    // A fresh list always has a next index.
    let _ = array.push(value);
}

/// `array_merge(...array_values($normalizedHeaders))`.
pub(crate) fn flatten(headers: &PhpArray) -> PhpArray {
    let mut flat = PhpArray::new();
    for lines in headers.values() {
        if let Value::Array(lines) = lines {
            for line in lines.values() {
                push(&mut flat, line.clone());
            }
        }
    }
    flat
}

/// `foreach ($value as $k => $v)`: an array's entries; nothing for a
/// scalar (PHP warns).
fn iterate(value: &Value) -> Vec<(Key, Value)> {
    match value {
        Value::Array(array) => array.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        _ => Vec::new(),
    }
}

/// One entry of the `resolve` option: the host as `parseUrl()` gives it,
/// and the IP (brackets of an IPv6 address removed), or `null` for an
/// empty one.
fn resolve_entry(host: &Key, ip: &Value) -> Result<(Key, Value)> {
    let ip = match ip {
        Value::Array(_) => PhpString::from("Array"),
        other => ops::to_string(other)?,
    };
    let ip = ip.as_bytes();
    let ip = if ip.is_empty() {
        Value::Null
    } else if ip.len() >= 2 && ip[0] == b'[' && ip.ends_with(b"]") && ip.contains(&b':') {
        Value::String(ip[1..ip.len() - 1].into())
    } else {
        Value::String(ip.into())
    };
    let url = parse_url(
        &concat(&[b"http://", &host.bytes()]),
        &PhpArray::new(),
        None,
    )?;
    let host = url
        .authority
        .as_deref()
        .and_then(|a| a.get(2..))
        .unwrap_or_default();
    Ok((Key::from_bytes(host), ip))
}

/// PHP's truthiness of an optional string.
fn truthy(value: Option<&[u8]>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v != b"0")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    find(haystack, needle).is_some()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn concat(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn type_error(message: String) -> Exception {
    Exception::other("TypeError", message)
}

/// `$value instanceof \Closure`.
fn is_closure(object: &dyn PhpObject) -> bool {
    debug_class_name(object.class()) == "Closure"
}

/// `is_callable($value)`, for the callables php-value has.
fn is_callable(value: &Value) -> bool {
    matches!(value, Value::Object(object) if is_closure(object.as_ref()))
}

/// The mode of a stream resource, or `None` for anything else.
fn stream_mode(value: &Value) -> Option<Vec<u8>> {
    let Value::Resource(resource) = value else {
        return None;
    };
    let meta = stream::stream_get_meta_data(resource).ok()?;
    meta.get(&Key::from("mode"))
        .and_then(Value::as_string)
        .map(|s| s.as_bytes().to_vec())
}

trait TrimPhp {
    /// `ltrim($s)`: spaces, tabs, newlines, carriage returns, NUL and
    /// vertical tabs.
    fn trim_ascii_start_php(&self) -> &[u8];
}

impl TrimPhp for [u8] {
    fn trim_ascii_start_php(&self) -> &[u8] {
        let n = self
            .iter()
            .take_while(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\0' | b'\x0B'))
            .count();
        &self[n..]
    }
}
