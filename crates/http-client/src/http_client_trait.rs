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
//! - The multipart boundary and the keys that stand for streams are fresh
//!   random bytes, where PHP chains xxh128 hashes from a random seed: both
//!   are only unique tokens. Their lengths follow PHP's `static $cookie`:
//!   8 bytes (a 10-character boundary) until a body has held a stream, and
//!   16 bytes (the xxh128 hash, a 22-character boundary) from then on.
//! - `idn_to_ascii()` is the `idna` crate's UTS #46 processing
//!   (nontransitional, STD3 rules, bidi and joiner checks, DNS lengths);
//!   PHP's intl extension is assumed loaded.
//!
//! Upstream: symfony/http-client HttpClientTrait.php

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::{fmt, mem};

use php_value::json::{self, JsonFlags};
use php_value::stream::{self, Resource};
use php_value::url::{self as php_url, QueryEncoding};
use php_value::value::debug_class_name;
use php_value::{Key, PhpArray, PhpObject, PhpString, Thrown, Value, base64, numeric, ops};
use symfony_http_client_contracts as contracts;
use symfony_mime::MimeTypeGuesser;

use crate::contracts::Response;
use crate::exception::{Exception, Result};
use crate::internal::dechunker::Dechunker;
use crate::response::stream_wrapper::StreamWrapperObject;

/// `HttpClientTrait::$CHUNK_SIZE`.
pub const CHUNK_SIZE: usize = 16372;
const CHUNK_SIZE_I64: i64 = 16372;

/// `ini_get('default_socket_timeout')` with PHP's default ini.
const DEFAULT_SOCKET_TIMEOUT: f64 = 60.0;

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
                let encoded = json::encode_string(bearer.as_bytes(), JsonFlags::default())
                    .unwrap_or_default();
                return Err(Exception::invalid_argument(format!(
                    "Invalid character found in option \"auth_bearer\": {encoded}."
                )));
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
                let query = match get(&options, "query") {
                    Some(Value::Array(query)) => query.clone(),
                    _ => PhpArray::new(),
                };
                let url = parse_url(url, &query, None)?;
                let query_defaults = match get(default_options, "query") {
                    Some(Value::Array(query)) => query.clone(),
                    _ => PhpArray::new(),
                };
                Some(resolve_url(url, base_uri.as_ref(), &query_defaults)?)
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
                let close =
                    php_value::string::levenshtein(&name, &k) as f64 <= name.len() as f64 / 3.0;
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

    for (name, values) in iterate(headers) {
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
        let mut lines = PhpArray::new();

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

            if line.iter().any(|b| matches!(b, b'\r' | b'\n' | b'\0')) {
                return Err(Exception::invalid_argument(concat(&[
                    b"Invalid header: CR/LF/NUL found in \"",
                    &line,
                    b"\".",
                ])));
            }
            push(&mut lines, Value::String(line.into()));
        }
        normalized.insert(Key::from_bytes(&lc_name), Value::Array(lines));
    }

    Ok(normalized)
}

/// A request body that the client pulls in pieces: what
/// `normalizeBody()` makes of a multipart form, and the way to give a
/// streamed body (PHP's `\Closure` or generator). Its class is `Closure`.
pub struct BodyCallback(Mutex<Box<BodyFn>>);

/// The function of a [`BodyCallback`]: given the most bytes the client
/// wants, the next piece, empty at the end.
pub type BodyFn = dyn FnMut(usize) -> Result<Vec<u8>> + Send;

impl BodyCallback {
    pub fn new(f: impl FnMut(usize) -> Result<Vec<u8>> + Send + 'static) -> Self {
        Self(Mutex::new(Box::new(f)))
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
        let mut f = self.0.lock().unwrap_or_else(PoisonError::into_inner);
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
        Value::Array(form) => return normalize_form(form, normalized_headers),
        other => other,
    };

    match &body {
        Value::String(_) => Ok(body),
        Value::Object(object) if is_closure(object.as_ref()) => Ok(body),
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
/// before it), and the stream holding its content.
struct Part {
    name: Vec<u8>,
    head: Vec<u8>,
    stream: Option<Resource>,
}

fn normalize_form(mut form: PhpArray, normalized_headers: &mut PhpArray) -> Result<Value> {
    let mut streams: Vec<(Vec<u8>, Resource)> = Vec::new();
    cast_form(&mut form, &mut streams)?;

    let body = php_url::http_build_query(&form, b"&").unwrap_or_default();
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
        // `$cookie ??= random_bytes(8)`: the cookie is an xxh128 hash
        // (16 bytes) once any body held a stream (`static $cookie`).
        let boundary = if COOKIE_HASHED.load(Ordering::Relaxed) {
            token(&random_bytes::<16>())
        } else {
            token(&random_bytes::<8>())
        };
        let line = concat(&[b"Content-Type: multipart/form-data; boundary=", &boundary]);
        normalized_headers.insert("content-type", header_list(&line));
        boundary
    };

    let mut parts: Vec<Part> = Vec::new();
    let mut content_length: i64 = 0;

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
            add_length(&mut content_length, head.len());
            parts.push(Part {
                name: k,
                head,
                stream: None,
            });
            continue;
        };

        stream_part_head(&mut head, &k, &stream, &mut content_length)?;
        add_length(&mut content_length, head.len());
        parts.push(Part {
            name: k,
            head,
            stream: Some(stream),
        });
    }

    let tail = concat(&[b"\r\n--", &boundary, b"--\r\n"]);
    if 0 < content_length {
        content_length += i64::try_from(tail.len()).unwrap_or(i64::MAX);
        let line = format!("Content-Length: {content_length}");
        normalized_headers.insert("content-length", header_list(line.as_bytes()));
    }
    parts.push(Part {
        name: Vec::new(),
        head: tail,
        stream: None,
    });

    Ok(multipart_callback(parts))
}

/// Adds `n` to a multipart body's length, unless it is unknown (`-1`).
fn add_length(content_length: &mut i64, n: usize) {
    if 0 <= *content_length {
        *content_length += i64::try_from(n).unwrap_or(i64::MAX);
    }
}

/// The header of a file part: its name, file name and content type, from
/// the stream's metadata.
fn stream_part_head(
    head: &mut Vec<u8>,
    k: &[u8],
    stream: &Resource,
    content_length: &mut i64,
) -> Result<()> {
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
        return Err(Exception::transport(concat(&[
            b"Uploaded stream ended for body part \"",
            k,
            b"\".",
        ])));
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
    let filename = escape_name(php_value::path::basename(&filename));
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
    let (mut has_content_length, headers) = if let Some(response) = stream_wrapper {
        (false, response.get_info(Some("response_headers")))
    } else {
        let size = stream_size(stream, &meta)?;
        if 0 < size {
            add_length(content_length, size);
        }
        (0 < size, wrapper_data.unwrap_or(Value::Null))
    };

    if let Value::Array(headers) = &headers {
        for h in headers.values() {
            let Value::String(h) = h else {
                continue;
            };
            let h = h.as_bytes();
            if starts_with_ignore_case(h, b"Content-Type: ") {
                if content_type.is_none() {
                    content_type = Some(h[14..].to_vec());
                }
            } else if !has_content_length && starts_with_ignore_case(h, b"Content-Length: ") {
                has_content_length = true;
                if 0 <= *content_length {
                    *content_length = content_length.saturating_add(php_value::numeric::int_cast(
                        &Value::String(h[16..].to_vec().into()),
                    ));
                }
            } else if starts_with_ignore_case(h, b"Content-Encoding: ") {
                *content_length = -1;
            }
        }
    }

    if !has_content_length {
        *content_length = -1;
    }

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
    Ok(())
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
                    if !piece.as_bytes().is_empty() {
                        return Ok(piece.as_bytes().to_vec());
                    }
                    continue;
                }
            }
            current = parts.next();
            if current.is_none() {
                return Ok(Vec::new());
            }
        }
    })
}

/// The caster `normalizeBody()` passes to `array_walk_recursive()`:
/// streams become keys, objects their public properties (cast again), a
/// string or an empty array.
fn cast_form(form: &mut PhpArray, streams: &mut Vec<(Vec<u8>, Resource)>) -> Result<()> {
    let keys: Vec<Key> = form.keys().cloned().collect();
    for key in keys {
        let Some(value) = form.get_mut(&key) else {
            continue;
        };
        match value {
            Value::Array(children) => cast_form(children, streams)?,
            Value::Resource(resource) => {
                COOKIE_HASHED.store(true, Ordering::Relaxed);
                let k = token(&random_bytes::<16>());
                streams.push((k.clone(), resource.clone()));
                *value = Value::String(k.into());
            }
            Value::Object(object) => {
                let mut vars = object.properties();
                if !vars.is_empty() {
                    cast_form(&mut vars, streams)?;
                    *value = Value::Array(vars);
                } else if let Some(text) = object.to_php_string() {
                    *value = Value::String(text);
                } else {
                    *value = Value::Array(PhpArray::new());
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// `substr(strtr(base64_encode($bytes), '+/', '-_'), 0, -2)`.
fn token(bytes: &[u8]) -> Vec<u8> {
    let mut encoded: Vec<u8> = base64::encode(bytes)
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

/// Whether PHP's `static $cookie` in `normalizeBody()` is an xxh128 hash
/// yet: it becomes one the first time a body part is a stream, and stays
/// one for the rest of the process.
static COOKIE_HASHED: AtomicBool = AtomicBool::new(false);

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    // Without an OS random source PHP's random_bytes() throws; the bytes
    // here are only unique tokens, which the zeroes keep for one part.
    let _ = getrandom::fill(&mut bytes);
    bytes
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

/// `fstat($stream)['size'] ?? 0`: the stream's length, its position
/// kept; 0 for a stream that cannot seek (PHP's `fstat()` is false for
/// an `http://` stream).
fn stream_size(stream: &Resource, meta: &PhpArray) -> Result<usize> {
    if matches!(meta.get(&Key::from("seekable")), Some(Value::Bool(false))) {
        return Ok(0);
    }
    let Some(position) = stream::ftell(stream)? else {
        return Ok(0);
    };
    if stream::fseek(stream, 0, 2)? != 0 {
        return Ok(0);
    }
    let size = stream::ftell(stream)?.unwrap_or(0);
    stream::fseek(stream, position, 0)?;
    Ok(usize::try_from(size).unwrap_or(0))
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
                    Value::Array(php_value::object::to_array(hash))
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
    use php_value::json::{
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
            b"Invalid \"base_uri\" option: host or scheme is missing in \"",
            &base.implode(),
            b"\".",
        ])));
    }

    if url.scheme.is_none() && base.is_none_or(|base| base.scheme.is_none()) {
        return Err(Exception::invalid_argument(concat(&[
            b"Invalid URL: scheme is missing in \"",
            &base.unwrap_or(&url).implode(),
            b"\". Did you forget to add \"http(s)://\"?",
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
            b"Invalid URL: host is missing in \"",
            &given_url.implode(),
            b"\".",
        ])));
    }

    Ok(url)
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
                    b"Unsupported scheme in \"",
                    url,
                    b"\": \"",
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

    let host = host.map(|host| {
        let mut host = idn_to_ascii(&host).unwrap_or_else(|| host.to_ascii_lowercase());
        if port != 0 {
            host.push(b':');
            host.extend_from_slice(port.to_string().as_bytes());
        }
        host
    });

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
    Exception::invalid_argument(concat(&[b"Malformed URL \"", url, b"\"", reason]))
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

/// `preg_replace_callback('/%(?:2[DE]|3[0-9]|[46][1-9A-F]|5F|[57][0-9A]|7E)++/i',
/// fn ($m) => rawurldecode($m[0]), $part)`: percent-encoded unreserved
/// characters (RFC 3986, section 2.3) decoded.
fn decode_unreserved(part: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(part.len());
    let mut i = 0;
    while i < part.len() {
        if part[i] == b'%'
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
    let mut result: Vec<u8> = Vec::new();
    let mut path = path.to_vec();

    while !matches!(path.as_slice(), b"" | b"." | b"..") {
        if path.starts_with(b"../") {
            path.drain(..3);
        } else if path.starts_with(b"./") {
            path.drain(..2);
        } else if path == b"/." || path.starts_with(b"/./") {
            path.splice(..path.len().min(3), *b"/");
        } else if path == b"/.." || path.starts_with(b"/../") {
            let i = result.iter().rposition(|&b| b == b'/').unwrap_or(0);
            result.truncate(i);
            path.splice(..path.len().min(4), *b"/");
        } else {
            let i = path
                .iter()
                .skip(1)
                .position(|&b| b == b'/')
                .map_or(path.len(), |i| i + 1);
            result.extend(path.drain(..i));
        }
    }

    result
}

/// `mergeQueryString($queryString, $queryArray, $replace)`: `query_array`
/// encoded and merged into `query_string`, replacing its keys when
/// `replace` (a `null` value then removes the key), else only adding
/// missing ones.
///
/// # Errors
///
/// An `InvalidArgumentException` for an object in `query_array`, which
/// php-value's `http_build_query()` does not encode.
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

    if replace {
        for (k, v) in query_array.iter() {
            if v.is_null() {
                query.remove(k);
            }
        }
    }

    let Some(mut encoded) =
        php_url::http_build_query_with(query_array, b"&", QueryEncoding::Rfc3986)
    else {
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
            pairs.insert(
                Key::from_bytes(&php_url::rawurldecode(name)),
                Value::String(v.into()),
            );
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

/// Changes to `$_SERVER` made by the process: a value, or `None` once
/// unset.
fn server_changes() -> &'static Mutex<std::collections::HashMap<String, Option<String>>> {
    static CHANGES: std::sync::OnceLock<Mutex<std::collections::HashMap<String, Option<String>>>> =
        std::sync::OnceLock::new();
    CHANGES.get_or_init(Mutex::default)
}

/// `$_SERVER[$name] = $value`, or `unset($_SERVER[$name])` for `None`:
/// PHP's CLI fills `$_SERVER` from the environment, and a script may
/// change it without changing the environment.
pub fn set_server_var(name: &str, value: Option<&str>) {
    server_changes()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(name.to_owned(), value.map(str::to_owned));
}

/// `$_SERVER[$name]` of a CLI process: its environment, with the changes
/// of [`set_server_var`].
pub(crate) fn server_var(name: &str) -> Option<String> {
    if let Some(changed) = server_changes()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(name)
    {
        return changed.clone();
    }
    std::env::var(name).ok()
}

/// `getProxyUrl($proxy, $url)`: the `proxy` option, else the
/// `http_proxy`, `HTTP_PROXY`, `all_proxy` or `ALL_PROXY` variables (for
/// `https:`, `https_proxy` or `HTTPS_PROXY` first), as PHP's CLI reads
/// them from `$_SERVER`.
pub fn get_proxy_url(proxy: Option<&[u8]>, url: &UrlParts) -> Option<Vec<u8>> {
    if let Some(p) = proxy {
        return Some(p.to_vec());
    }
    // Ignore HTTP_PROXY except on the CLI to work around httpoxy set of vulnerabilities
    let mut found = server_var("http_proxy")
        .or_else(|| server_var("HTTP_PROXY"))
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

    let parsed = php_value::url::parse_url(&proxy);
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
            php_value::url::rawurldecode(&user),
            b":".to_vec(),
            php_value::url::rawurldecode(&pass),
        ]
        .concat();
        [
            b"Basic ".as_slice(),
            php_value::base64::encode(&credentials).as_bytes(),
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
fn flatten(headers: &PhpArray) -> PhpArray {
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
