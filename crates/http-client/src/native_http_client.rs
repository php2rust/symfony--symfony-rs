//! Port of Symfony\Component\HttpClient\NativeHttpClient.php: a client on
//! PHP's `http://` stream wrapper, which reads response bodies
//! concurrently but opens each request in turn.
//!
//! PHP builds a stream context and closures that capture the request's
//! `$info` by reference; here the context is an
//! [`HttpContext`], the closures are [`Resolver`], [`RedirectResolver`],
//! [`OnProgress`] and [`notification`], and `$info` is the response's
//! info array, which they lock for each update. The wrapper itself is
//! [`http_wrapper`].
//!
//! Not supported: the `ssl` options `passphrase` and `ciphers`, which the
//! wrapper does not get. PHP's logger is not ported.
//!
//! Upstream: symfony/http-client NativeHttpClient.php

use std::collections::HashMap;
use std::net::{IpAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, clock, stream};

use crate::callback::{self, Callback};
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{
    self, BodyCallback, CHUNK_SIZE, HttpClientTrait, Proxy, UrlParts, call_pre_connect, dns_lookup,
    get_proxy, get_proxy_url, pre_connect_max_redirects, pre_connect_option,
};
use crate::internal::http_wrapper::{HttpContext, Notification, SslOptions};
use crate::internal::native_client_state::NativeClientState;
use crate::response::native_response::NativeResponse;
use crate::response::transport::Core;

const CLASS: &str = "Symfony\\Component\\HttpClient\\NativeHttpClient";

/// `STREAM_CRYPTO_METHOD_TLSv1_0_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT: i64 = 9;
/// `STREAM_CRYPTO_METHOD_TLSv1_1_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT: i64 = 17;
/// `STREAM_CRYPTO_METHOD_TLSv1_2_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT: i64 = 33;
/// `STREAM_CRYPTO_METHOD_TLSv1_3_CLIENT`.
pub const STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT: i64 = 65;

/// `NativeHttpClient::OPTIONS_DEFAULTS`.
pub fn options_defaults() -> PhpArray {
    let mut defaults = symfony_http_client_contracts::options_defaults();
    defaults.insert(
        "crypto_method",
        Value::Int(STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT),
    );
    defaults
}

/// `NativeHttpClient`.
#[derive(Debug)]
pub struct NativeHttpClient {
    default_options: PhpArray,
    multi: Arc<NativeClientState>,
    trait_: HttpClientTrait,
}

impl NativeHttpClient {
    /// `new NativeHttpClient($defaultOptions, $maxHostConnections)`; PHP's
    /// defaults are `[]` and 6.
    ///
    /// # Errors
    ///
    /// What `prepareRequest()` throws for the default options.
    pub fn new(default_options: PhpArray, max_host_connections: i64) -> Result<Self> {
        let trait_ = HttpClientTrait::new(CLASS).with_empty_defaults(options_defaults());
        let mut defaults = options_defaults();
        if defaults
            .get(&Key::from("buffer"))
            .is_none_or(Value::is_null)
        {
            defaults.insert("buffer", should_buffer_callback());
        }

        if !default_options.is_empty() {
            let (_, prepared) =
                trait_.prepare_request(None, None, default_options, &defaults, false)?;
            defaults = prepared;
        }

        let multi = NativeClientState::new();
        multi.lock().max_host_connections = if 0 < max_host_connections {
            max_host_connections
        } else {
            i64::MAX
        };

        Ok(Self {
            default_options: defaults,
            multi: Arc::new(multi),
            trait_,
        })
    }

    /// `new NativeHttpClient()`.
    pub fn default_client() -> Self {
        Self::new(PhpArray::new(), 6).unwrap_or_else(|_| unreachable!("empty options are valid"))
    }

    /// `request()`, giving the response as a [`NativeResponse`].
    ///
    /// # Errors
    ///
    /// What `prepareRequest()` throws, a `TransportException` for a
    /// `bindto` the wrapper cannot use or a `pin-sha256` fingerprint, or
    /// what the body callback throws.
    #[expect(clippy::too_many_lines, reason = "one PHP method")]
    pub fn request_native(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> Result<Arc<NativeResponse>> {
        let (url, mut options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            options,
            &self.default_options,
            false,
        )?;
        let url = url.unwrap_or_default();

        let pre_connect = pre_connect_option(&options);
        let proxy = string_option(&options, "proxy");
        let https = UrlParts {
            scheme: Some(b"https:".to_vec()),
            ..UrlParts::default()
        };
        if pre_connect.is_some()
            && get_proxy_url(proxy.as_deref().map(str::as_bytes), &https).is_none()
            && let Some(max_redirects) = pre_connect_max_redirects(&options)
        {
            // Without any proxy (the one for "https:" defaults to the one for "http:"), each connection is checked, so redirects can be followed up to the limit that comes with "pre_connect"
            options.insert("max_redirects", Value::Int(max_redirects));
        }

        let mut bindto = string_option(&options, "bindto");
        if let Some(b) = bindto.as_deref().filter(|b| is_truthy_str(b)) {
            if Path::new(b).exists() {
                return Err(Exception::transport(format!(
                    "{CLASS} cannot bind to local Unix sockets, use e.g. CurlHttpClient instead."
                )));
            }
            if b.starts_with("if!") {
                return Err(Exception::transport(format!(
                    "{CLASS} cannot bind to network interfaces, use e.g. CurlHttpClient instead."
                )));
            }
            if let Some(rest) = b.strip_prefix("host!") {
                bindto = Some(rest.to_owned());
            }
        }

        let normalized = array_option(&options, "normalized_headers");
        let has_content_length = normalized.contains_key(&Key::from("content-length"));
        let body = options.get(&Key::from("body")).cloned().unwrap_or_default();
        let has_body = !body.identical(&Value::from("")) || "POST" == method || has_content_length;

        let mut body = get_body_as_string(&body)?;
        let mut headers = header_lines(&options);

        let transfer_encoding = first_header(&normalized, "transfer-encoding");
        if transfer_encoding
            .as_deref()
            .and_then(|h| h.get("Transfer-Encoding: ".len()..))
            == Some(b"chunked".as_slice())
        {
            let mut normalized = normalized;
            normalized.remove(&Key::from("transfer-encoding"));
            headers = normalized
                .values()
                .filter_map(Value::as_array)
                .flat_map(|values| values.values().map(bytes).collect::<Vec<_>>())
                .collect();
            options.insert("normalized_headers", Value::Array(normalized));
            body = http_client_trait::dechunk(&body)?;
        }
        let normalized = array_option(&options, "normalized_headers");
        if body.is_empty() && has_body && !has_content_length {
            headers.push(b"Content-Length: 0".to_vec());
        }
        if has_body && !normalized.contains_key(&Key::from("content-type")) {
            headers.push(b"Content-Type: application/x-www-form-urlencoded".to_vec());
        }

        if !normalized.contains_key(&Key::from("accept-encoding")) {
            // gzip is the most widely available algo, no need to deal with deflate
            headers.push(b"Accept-Encoding: gzip".to_vec());
        }

        let mut peer_fingerprint = array_option(&options, "peer_fingerprint");
        if !peer_fingerprint.is_empty() {
            if peer_fingerprint.contains_key(&Key::from("pin-sha256"))
                && 1 == peer_fingerprint.len()
            {
                return Err(Exception::transport(format!(
                    "{CLASS} cannot verify \"pin-sha256\" fingerprints, please provide a \"sha256\" one."
                )));
            }
            peer_fingerprint.remove(&Key::from("pin-sha256"));
        }

        let mut info = PhpArray::new();
        info.insert("response_headers", Value::Array(PhpArray::new()));
        info.insert("url", Value::Array(url.to_array()));
        info.insert("error", Value::Null);
        info.insert("canceled", Value::Bool(false));
        info.insert("http_method", Value::from(method));
        info.insert("http_code", Value::Int(0));
        info.insert("redirect_count", Value::Int(0));
        for name in [
            "start_time",
            "connect_time",
            "redirect_time",
            "pretransfer_time",
            "starttransfer_time",
            "total_time",
            "namelookup_time",
        ] {
            info.insert(name, Value::Float(0.0));
        }
        info.insert("size_upload", Value::Int(0));
        info.insert("size_download", Value::Int(0));
        info.insert("size_body", Value::Int(len(&body)));
        info.insert("primary_ip", Value::from(""));
        let default_port = if url.scheme.as_deref() == Some(b"http:") {
            80
        } else {
            443
        };
        info.insert("primary_port", Value::Int(default_port));
        // The port has no curl extension, as PHP without it.
        info.insert(
            "debug",
            Value::from("* Enable the curl extension for better performance\n"),
        );

        let max_duration = float_option(&options, "max_duration");
        let user_on_progress = options
            .get(&Key::from("on_progress"))
            .filter(|v| v.is_truthy())
            .cloned();
        let on_progress = if user_on_progress.is_some() || 0.0 < max_duration {
            Some(Arc::new(OnProgress {
                user: user_on_progress,
                max_duration: if 0.0 < max_duration {
                    max_duration
                } else {
                    f64::INFINITY
                },
                last: Mutex::new([0, 0]),
            }))
        } else {
            None
        };

        if let Some(resolve) = options.get(&Key::from("resolve")).and_then(Value::as_array) {
            let mut fields = self.multi.lock();
            for (host, ip) in resolve.iter() {
                fields.dns_cache.insert(
                    key_string(host),
                    String::from_utf8_lossy(&bytes(ip)).into_owned(),
                );
            }
        }

        if !normalized.contains_key(&Key::from("user-agent")) {
            headers.push(b"User-Agent: Symfony HttpClient (Native)".to_vec());
        }

        let mut timeout = float_option(&options, "timeout");
        if 0.0 < max_duration {
            timeout = max_duration.min(timeout);
        }

        let mut crypto_method = int_option(&options, "crypto_method");
        // The switch's fall-through: an older minimum also allows the
        // newer versions.
        let given = crypto_method;
        if given == STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT {
            crypto_method |= STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT;
        }
        if matches!(
            given,
            STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT | STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT
        ) {
            crypto_method |= STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT;
        }
        if matches!(
            given,
            STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT
                | STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT
                | STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT
        ) {
            crypto_method |= STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT;
        }

        let protocol =
            min_version(string_option(&options, "http_version").filter(|v| is_truthy_str(v)));
        let max_connect_duration = float_option(&options, "max_connect_duration");
        let context = HttpContext {
            protocol_version: protocol.clone(),
            method: method.to_owned(),
            content: body,
            header: Vec::new(),
            timeout: if 0.0 < max_connect_duration {
                timeout.min(max_connect_duration)
            } else {
                timeout
            },
            proxy: None,
            request_fulluri: false,
            ssl: SslOptions {
                verify_peer: bool_option(&options, "verify_peer"),
                verify_peer_name: bool_option(&options, "verify_host"),
                cafile: string_option(&options, "cafile").map(PathBuf::from),
                capath: string_option(&options, "capath").map(PathBuf::from),
                local_cert: string_option(&options, "local_cert").map(PathBuf::from),
                local_pk: string_option(&options, "local_pk").map(PathBuf::from),
                peer_name: None,
                allow_self_signed: !peer_fingerprint.is_empty(),
                peer_fingerprint: peer_fingerprint
                    .iter()
                    .map(|(k, v)| {
                        (
                            key_string(k),
                            String::from_utf8_lossy(&bytes(v)).into_owned(),
                        )
                    })
                    .collect(),
                crypto_method,
                capture_peer_cert_chain: bool_option(&options, "capture_peer_cert_chain"),
            },
            bindto: bindto.filter(|b| is_truthy_str(b)),
        };

        options.insert(
            "headers",
            Value::Array(PhpArray::list(
                headers.into_iter().map(|h| Value::String(h.into())),
            )),
        );
        let resolver = Resolver {
            options: options.clone(),
            url: url.clone(),
            on_progress: on_progress.clone(),
            pre_connect,
        };

        Ok(NativeResponse::new(
            Arc::clone(&self.multi),
            context,
            protocol,
            &url,
            &options,
            info,
            resolver,
            on_progress,
        ))
    }

    /// `stream()` over native responses.
    pub fn stream_native(
        responses: Vec<Arc<NativeResponse>>,
        timeout: Option<f64>,
    ) -> ResponseStream {
        Box::new(NativeResponse::stream(responses, timeout))
    }

    /// The state the client shares with its responses (upstream's tests
    /// read it as the private `$multi` by reflection).
    pub const fn client_state(&self) -> &Arc<NativeClientState> {
        &self.multi
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.multi.reset();
    }
}

impl HttpClientInterface for NativeHttpClient {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn default_options(&self) -> Option<&PhpArray> {
        Some(&self.default_options)
    }

    fn reset(&self) {
        Self::reset(self);
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        Ok(self.request_native(method, url, options)?)
    }

    /// Responses of another client make the stream fail, as PHP's
    /// `NativeResponse::schedule()` does with its type check.
    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        let mut natives = Vec::with_capacity(responses.len());
        for response in responses {
            let Ok(native) = response.into_any().downcast::<NativeResponse>() else {
                let error = Exception::other(
                    "TypeError",
                    "Symfony\\Component\\HttpClient\\Response\\NativeResponse::schedule(): Argument #1 ($response) must be of type Symfony\\Component\\HttpClient\\Response\\NativeResponse",
                );
                return Box::new(std::iter::once(Err(error)));
            };
            natives.push(native);
        }
        Self::stream_native(natives, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            default_options: self
                .trait_
                .with_options(options, &self.default_options, false)?,
            multi: Arc::clone(&self.multi),
            trait_: self.trait_.clone(),
        })
    }
}

/// `self::shouldBuffer(...)` as a closure.
fn should_buffer_callback() -> Value {
    Callback::object(|arguments| {
        let headers = match arguments.first() {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        Ok(Value::Bool(http_client_trait::should_buffer(&headers)))
    })
}

/// `min($options['http_version'] ?: '1.1', '1.1')`: PHP compares numeric
/// strings as numbers and keeps the first of two equal values.
fn min_version(version: Option<String>) -> String {
    let version = version.unwrap_or_else(|| "1.1".to_owned());
    let smaller = match version.trim().parse::<f64>() {
        Ok(v) => v <= 1.1,
        Err(_) => version.as_str() <= "1.1",
    };
    if smaller { version } else { "1.1".to_owned() }
}

/// `getBodyAsString($body)`.
fn get_body_as_string(body: &Value) -> Result<Vec<u8>> {
    match body {
        Value::Resource(resource) => {
            let failed = || Exception::transport("Failed to read the request body stream.");
            let size = i64::try_from(CHUNK_SIZE).unwrap_or(i64::MAX);
            let mut result = Vec::new();
            loop {
                let chunk = stream::fread(resource, size)?.ok_or_else(failed)?;
                if chunk.as_bytes().is_empty() {
                    break;
                }
                result.extend_from_slice(chunk.as_bytes());
            }
            if !stream::feof(resource)? {
                return Err(failed());
            }
            Ok(result)
        }
        Value::Object(object) if callback::is_callable(body) => {
            let mut result = Vec::new();
            loop {
                let data = if let Some(callback) = object.downcast_ref::<BodyCallback>() {
                    callback.read(CHUNK_SIZE)?
                } else {
                    let size = i64::try_from(CHUNK_SIZE).unwrap_or(i64::MAX);
                    match callback::call(body, &[Value::Int(size)])? {
                        Value::String(data) => data.as_bytes().to_vec(),
                        other => {
                            return Err(Exception::transport(format!(
                                "Return value of the \"body\" option callback must be string, \"{}\" returned.",
                                other.debug_type()
                            )));
                        }
                    }
                };
                if data.is_empty() {
                    return Ok(result);
                }
                result.extend_from_slice(&data);
            }
        }
        other => Ok(bytes(other)),
    }
}

/// The `on_progress` wrapper: it checks `max_duration`, then calls the
/// user's callback with the last known progress.
pub struct OnProgress {
    user: Option<Value>,
    max_duration: f64,
    /// `static $lastProgress`.
    last: Mutex<[i64; 2]>,
}

impl std::fmt::Debug for OnProgress {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Closure")
    }
}

/// The arguments of `$onProgress(...$progress)`.
#[derive(Debug, Clone, Copy)]
pub enum Progress {
    /// `$onProgress()`: no transfer happened.
    None,
    /// `$onProgress($dlNow, $dlSize)`.
    Values(i64, i64),
    /// `$onProgress(-1)`: the response completed.
    Completed,
}

impl OnProgress {
    /// `$onProgress(...$progress)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` once `max_duration` is reached, or what the
    /// user's callback throws.
    pub fn call(&self, core: &Mutex<Core>, progress: Progress) -> Result<()> {
        let info = core
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .info
            .clone();
        let total_time =
            php2rs_compatibility_tools::value::numeric::float_cast(&info_get(&info, "total_time"));
        if total_time >= self.max_duration {
            return Err(Exception::transport(
                [
                    b"Max duration was reached for \"".as_slice(),
                    &implode_url(&info_get(&info, "url")),
                    b"\".",
                ]
                .concat(),
            ));
        }
        let Some(user) = &self.user else {
            return Ok(());
        };

        let mut progress_info = info;
        let url = implode_url(&info_get(&progress_info, "url"));
        progress_info.insert("url", Value::String(url.into()));
        progress_info.remove(&Key::from("size_body"));

        // Memoize the last progress to ease calling the callback periodically when no network transfer happens
        let [dl_now, dl_size] = {
            let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
            match progress {
                // Response completed
                Progress::Completed => last[0] = last[0].max(last[1]),
                Progress::Values(now, size) => *last = [now, size],
                Progress::None => {}
            }
            *last
        };

        callback::call(
            user,
            &[
                Value::Int(dl_now),
                Value::Int(dl_size),
                Value::Array(progress_info),
            ],
        )
        .map(drop)
    }
}

/// The notification callback: it keeps the live stats of the response.
///
/// # Errors
///
/// What `on_progress` throws.
pub fn notification(
    core: &Mutex<Core>,
    on_progress: Option<&OnProgress>,
    event: Notification,
) -> Result<()> {
    let progress = {
        let mut core = core.lock().unwrap_or_else(PoisonError::into_inner);
        let info = &mut core.info;
        let total_time = clock::microtime()
            - php2rs_compatibility_tools::value::numeric::float_cast(&info_get(info, "start_time"));
        info.insert("total_time", Value::Float(total_time));

        match event {
            Notification::Progress { dl_now, dl_size } => {
                if php2rs_compatibility_tools::value::numeric::float_cast(&info_get(
                    info,
                    "starttransfer_time",
                )) == 0.0
                {
                    info.insert("starttransfer_time", Value::Float(total_time));
                }
                let size_body = php2rs_compatibility_tools::value::numeric::int_cast(&info_get(
                    info,
                    "size_body",
                ));
                let upload = php2rs_compatibility_tools::value::numeric::int_cast(&info_get(
                    info,
                    "size_upload",
                )) + if dl_now == 0 { size_body } else { 0 };
                info.insert("size_upload", Value::Int(upload));
                info.insert("size_download", Value::Int(dl_now));
                Progress::Values(dl_now, dl_size)
            }
            Notification::Connect => {
                info.insert("connect_time", Value::Float(total_time));
                let request_header = bytes(&info_get(info, "request_header"));
                append_debug(info, &request_header);
                info.remove(&Key::from("request_header"));
                Progress::Values(0, 0)
            }
        }
    };

    match on_progress {
        Some(on_progress) => on_progress.call(core, progress),
        None => Ok(()),
    }
}

/// The `$resolver` closure of `request()`: it sets the headers and the
/// proxy of the context, resolves the host, and gives the redirect
/// resolver and the URL to open.
#[derive(Debug)]
pub struct Resolver {
    options: PhpArray,
    url: UrlParts,
    on_progress: Option<Arc<OnProgress>>,
    pre_connect: Option<Value>,
}

impl Resolver {
    /// `$resolver($multi)`.
    ///
    /// # Errors
    ///
    /// A `TransportException` for a bad proxy or a host that does not
    /// resolve, or what `on_progress` throws.
    pub fn resolve(
        self,
        multi: &NativeClientState,
        context: &mut HttpContext,
        core: &Mutex<Core>,
    ) -> Result<(RedirectResolver, String)> {
        let Self {
            mut options,
            mut url,
            on_progress,
            pre_connect,
        } = self;
        let authority = url.authority.clone().unwrap_or_default();
        let (host, port) = parse_host_port(&url, core);

        let mut headers = header_lines(&options);
        if !array_option(&options, "normalized_headers").contains_key(&Key::from("host")) {
            headers.push(format!("Host: {host}{port}").into_bytes());
            options.insert(
                "headers",
                Value::Array(PhpArray::list(
                    headers.iter().map(|h| Value::String(h.clone().into())),
                )),
            );
        }

        let proxy = get_proxy(
            string_option(&options, "proxy")
                .as_deref()
                .map(str::as_bytes),
            &url,
            string_option(&options, "no_proxy")
                .as_deref()
                .map(str::as_bytes),
        )?;

        let is_ssl = url.scheme.as_deref() == Some(b"https:");
        if !configure_headers_and_proxy(context, &host, headers, proxy.as_ref(), is_ssl) {
            let ip = dns_resolve(
                &host,
                multi,
                core,
                on_progress.as_deref(),
                pre_connect.as_ref(),
                None,
            )?;
            url.authority = Some(replace_host(
                url.authority.as_deref().unwrap_or_default(),
                &host,
                &port,
                &ip,
            ));
        } else if let Some(pre_connect) = &pre_connect
            && let Some(proxy) = &proxy
        {
            check_proxied(
                &host,
                proxy,
                multi,
                core,
                on_progress.as_deref(),
                pre_connect,
            )?;
        }

        // the fragment is for the client only, but the full URL is sent to proxies
        url.fragment = None;

        let scheme = url.scheme.clone().unwrap_or_default();
        let redirect =
            RedirectResolver::new(&options, scheme, authority, proxy, on_progress, pre_connect);
        Ok((
            redirect,
            String::from_utf8_lossy(&url.implode()).into_owned(),
        ))
    }
}

/// `$redirectHeaders` of `createRedirectResolver()`.
#[derive(Debug)]
struct RedirectHeaders {
    scheme: Vec<u8>,
    authority: Vec<u8>,
    with_auth: Vec<Vec<u8>>,
    no_auth: Vec<Vec<u8>>,
}

/// The closure `createRedirectResolver()` gives: it follows redirects
/// itself, as the wrapper's own logic is too limited.
#[derive(Debug)]
pub struct RedirectResolver {
    redirect_headers: Option<RedirectHeaders>,
    proxy: Option<Proxy>,
    max_redirects: i64,
    on_progress: Option<Arc<OnProgress>>,
    pre_connect: Option<Value>,
}

/// `0 === stripos($h, $prefix)`.
fn starts_with_ci(h: &[u8], prefix: &str) -> bool {
    h.len() >= prefix.len() && h[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

fn is_content_header(h: &[u8]) -> bool {
    starts_with_ci(h, "Content-Length:")
        || starts_with_ci(h, "Content-Type:")
        || starts_with_ci(h, "Transfer-Encoding:")
}

impl RedirectResolver {
    /// `createRedirectResolver($options, $scheme, $authority, $proxy,
    /// $info, $onProgress)`.
    fn new(
        options: &PhpArray,
        scheme: Vec<u8>,
        authority: Vec<u8>,
        proxy: Option<Proxy>,
        on_progress: Option<Arc<OnProgress>>,
        pre_connect: Option<Value>,
    ) -> Self {
        let max_redirects = int_option(options, "max_redirects");
        let redirect_headers = (0 < max_redirects).then(|| {
            let with_auth: Vec<Vec<u8>> = header_lines(options)
                .into_iter()
                .filter(|h| !starts_with_ci(h, "Host:"))
                .collect();
            let mut no_auth = with_auth.clone();
            let normalized = array_option(options, "normalized_headers");
            if normalized.contains_key(&Key::from("authorization"))
                || normalized.contains_key(&Key::from("cookie"))
            {
                no_auth.retain(|h| {
                    !starts_with_ci(h, "Authorization:") && !starts_with_ci(h, "Cookie:")
                });
            }
            RedirectHeaders {
                scheme,
                authority,
                with_auth,
                no_auth,
            }
        });
        Self {
            redirect_headers,
            proxy,
            max_redirects,
            on_progress,
            pre_connect,
        }
    }

    /// `$redirectResolver($multi, $location, $context)`: the URL to open
    /// next, or `None` when the response is the final one.
    ///
    /// # Errors
    ///
    /// A `TransportException` for a host that does not resolve, or what
    /// `on_progress` throws.
    #[expect(clippy::too_many_lines, reason = "upstream's method")]
    pub fn resolve(
        &mut self,
        multi: &NativeClientState,
        location: Option<&[u8]>,
        context: &mut HttpContext,
        core: &Mutex<Core>,
    ) -> Result<Option<String>> {
        let lock = || core.lock().unwrap_or_else(PoisonError::into_inner);
        let (http_code, base) = {
            let core = lock();
            (
                core.http_code(),
                info_get(&core.info, "url")
                    .as_array()
                    .map_or_else(UrlParts::default, UrlParts::from_array),
            )
        };
        let Some(location) = location.filter(|_| (300..400).contains(&http_code)) else {
            lock().info.insert("redirect_url", Value::Null);
            return Ok(None);
        };

        let parsed =
            http_client_trait::parse_url(location, &PhpArray::new(), None).and_then(|url| {
                let has_host = url.authority.is_some();
                http_client_trait::resolve_url(url, Some(&base), &PhpArray::new())
                    .map(|url| (url, has_host))
            });
        let (mut url, location_has_host) = match parsed {
            Ok(parsed) => parsed,
            Err(e)
                if e.is_a(
                    "Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException",
                ) =>
            {
                lock().info.insert("redirect_url", Value::Null);
                return Ok(None);
            }
            Err(e) => return Err(e),
        };

        {
            let mut core = lock();
            core.info
                .insert("redirect_url", Value::String(url.implode().into()));
            let count =
                php2rs_compatibility_tools::value::numeric::int_cast(&core.info("redirect_count"));
            if count >= self.max_redirects
                || (url.scheme.as_deref() == Some(b"http:")
                    && base.scheme.as_deref() == Some(b"https:"))
            {
                return Ok(None);
            }
            core.info.insert("url", Value::Array(url.to_array()));
            core.info.insert("redirect_count", Value::Int(count + 1));
            let start =
                php2rs_compatibility_tools::value::numeric::float_cast(&core.info("start_time"));
            core.info
                .insert("redirect_time", Value::Float(clock::microtime() - start));

            // Do like curl and browsers: turn POST to GET on 301, 302 and 303
            if matches!(http_code, 301..=303) && ("POST" == context.method || 303 == http_code) {
                let method = if "HEAD" == context.method {
                    "HEAD"
                } else {
                    "GET"
                };
                method.clone_into(&mut context.method);
                core.info
                    .insert("http_method", Value::from(context.method.as_str()));
                context.content = Vec::new();
                context.header.retain(|h| !is_content_header(h));
                if let Some(rh) = &mut self.redirect_headers {
                    rh.no_auth.retain(|h| !is_content_header(h));
                    rh.with_auth.retain(|h| !is_content_header(h));
                }
            }
        }

        let (host, port) = parse_host_port(&url, core);

        let dns = if location_has_host {
            let rh = self.redirect_headers.as_ref();
            let same = rh.is_some_and(|rh| {
                url.scheme.as_deref() == Some(rh.scheme.as_slice())
                    && url.authority.as_deref() == Some(rh.authority.as_slice())
            });
            // Authorization and Cookie headers MUST NOT follow except for the initial scheme and authority
            let mut request_headers = rh.map_or_default(|rh| {
                if same {
                    rh.with_auth.clone()
                } else {
                    rh.no_auth.clone()
                }
            });
            request_headers.push(format!("Host: {host}{port}").into_bytes());
            let is_ssl = url.scheme.as_deref() == Some(b"https:");
            !configure_headers_and_proxy(
                context,
                &host,
                request_headers,
                self.proxy.as_ref(),
                is_ssl,
            )
        } else {
            context.ssl.peer_name.is_some()
        };

        if dns {
            let ip = dns_resolve(
                &host,
                multi,
                core,
                self.on_progress.as_deref(),
                self.pre_connect.as_ref(),
                None,
            )?;
            url.authority = Some(replace_host(
                url.authority.as_deref().unwrap_or_default(),
                &host,
                &port,
                &ip,
            ));
        } else if let Some(pre_connect) = &self.pre_connect
            && let Some(proxy) = &self.proxy
        {
            let on_progress = self.on_progress.as_deref();
            check_proxied(&host, proxy, multi, core, on_progress, pre_connect)?;
        }

        url.fragment = None;

        Ok(Some(String::from_utf8_lossy(&url.implode()).into_owned()))
    }
}

/// `parseHostPort($url, $info)`: the host, and `:port` or nothing; sets
/// `primary_port`.
fn parse_host_port(url: &UrlParts, core: &Mutex<Core>) -> (String, String) {
    let parsed = php2rs_compatibility_tools::value::url::parse_url(
        url.authority.as_deref().unwrap_or_default(),
    );
    let port = parsed.as_ref().and_then(|p| p.port).filter(|p| *p != 0);
    let default_port = if url.scheme.as_deref() == Some(b"http:") {
        80
    } else {
        443
    };
    let primary_port = port.unwrap_or(default_port);
    core.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .info
        .insert("primary_port", Value::Int(primary_port));
    let host = parsed
        .and_then(|p| p.host)
        .map_or_default(|h| String::from_utf8_lossy(&h).into_owned());
    (host, port.map_or_default(|p| format!(":{p}")))
}

/// `substr_replace($authority, $ip, -strlen($host) - strlen($port),
/// strlen($host))`.
fn replace_host(authority: &[u8], host: &str, port: &str, ip: &str) -> Vec<u8> {
    let start = authority.len().saturating_sub(host.len() + port.len());
    let end = (start + host.len()).min(authority.len());
    [&authority[..start], ip.as_bytes(), &authority[end..]].concat()
}

/// Hosts that `with_mocked_hosts()` answers for, as the PHPUnit bridge's
/// `DnsMock` does for `gethostbynamel()` and `dns_get_record()`.
fn mocked_hosts() -> &'static Mutex<HashMap<String, Vec<IpAddr>>> {
    static HOSTS: std::sync::OnceLock<Mutex<HashMap<String, Vec<IpAddr>>>> =
        std::sync::OnceLock::new();
    HOSTS.get_or_init(Mutex::default)
}

/// `DnsMock::withMockedHosts($hosts)`: the addresses the client finds for
/// these hosts; an empty map goes back to the system's resolver.
pub fn with_mocked_hosts<S: std::hash::BuildHasher>(hosts: HashMap<String, Vec<IpAddr>, S>) {
    *mocked_hosts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = hosts.into_iter().collect();
}

/// The host's addresses: the mocked ones, or the system's.
pub(crate) fn lookup(host: &str) -> Vec<IpAddr> {
    let mocked = mocked_hosts()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !mocked.is_empty() {
        return mocked.get(host).cloned().unwrap_or_default();
    }
    drop(mocked);
    (host, 0)
        .to_socket_addrs()
        .map_or_default(|addresses| addresses.map(|a| a.ip()).collect())
}

/// A proxy resolves the host itself, so the IP that is checked is the one
/// that the host has from here; then the host of the proxy is checked.
fn check_proxied(
    host: &str,
    proxy: &Proxy,
    multi: &NativeClientState,
    core: &Mutex<Core>,
    on_progress: Option<&OnProgress>,
    pre_connect: &Value,
) -> Result<()> {
    dns_resolve(host, multi, core, None, Some(pre_connect), None)?;
    let proxy =
        php2rs_compatibility_tools::value::url::parse_url(proxy.url.as_bytes()).unwrap_or_default();
    let host = String::from_utf8_lossy(&proxy.host.unwrap_or_default()).into_owned();
    dns_resolve(
        &host,
        multi,
        core,
        on_progress,
        Some(pre_connect),
        proxy.port,
    )
    .map(drop)
}

/// `dnsResolve($host, $multi, $info, $onProgress, $preConnect,
/// $proxyPort)`: the IP of the host, from the client's DNS cache when
/// possible, in brackets for IPv6. `pre_connect` can refuse an address;
/// `proxy_port` is the port of the proxy, when `host` is the one of a proxy.
fn dns_resolve(
    host: &str,
    multi: &NativeClientState,
    core: &Mutex<Core>,
    on_progress: Option<&OnProgress>,
    pre_connect: Option<&Value>,
    proxy_port: Option<i64>,
) -> Result<String> {
    let v6 = host.starts_with('[') && host.ends_with(']') && host.contains(':');
    let literal = if v6 { &host[1..host.len() - 1] } else { host };
    let now = clock::microtime();

    let is_ip = if v6 {
        literal.parse::<std::net::Ipv6Addr>().is_ok()
    } else {
        literal.parse::<std::net::Ipv4Addr>().is_ok()
    };
    let (port, url) = {
        let core = core.lock().unwrap_or_else(PoisonError::into_inner);
        let port = proxy_port.unwrap_or_else(|| {
            php2rs_compatibility_tools::value::numeric::int_cast(&core.info("primary_port"))
        });
        (port, implode_url(&core.info("url")))
    };
    let accept = |ip: &str| {
        pre_connect.map_or(Ok(()), |pre_connect| {
            call_pre_connect(pre_connect, ip, host, port, &url)
        })
    };
    let ip = if is_ip {
        // The host is already an IP address
        accept(literal)?;
        literal.to_owned()
    } else {
        let cached = multi.lock().dns_cache.get(host).cloned();
        if let Some(ip) = cached {
            append_debug_core(core, b"* Hostname was found in DNS cache\n");
            accept(&ip)?;
            ip
        } else {
            append_debug_core(core, b"* Hostname was NOT found in DNS cache\n");
            let ip = dns_lookup(host, Some(&accept))?;
            multi.lock().dns_cache.insert(host.to_owned(), ip.clone());
            append_debug_core(
                core,
                format!("* Added {host}:0:{ip} to DNS cache\n").as_bytes(),
            );
            ip
        }
    };

    let bracketed = if ip.contains(':') {
        format!("[{ip}]")
    } else {
        ip.clone()
    };
    {
        let mut core = core.lock().unwrap_or_else(PoisonError::into_inner);
        let start =
            php2rs_compatibility_tools::value::numeric::float_cast(&core.info("start_time"));
        let start = if start == 0.0 { now } else { start };
        core.info
            .insert("namelookup_time", Value::Float(clock::microtime() - start));
        core.info.insert("primary_ip", Value::from(ip.as_str()));
    }

    if let Some(on_progress) = on_progress {
        // Notify DNS resolution
        on_progress.call(core, Progress::None)?;
    }

    Ok(bracketed)
}

/// `configureHeadersAndProxy($context, $host, $requestHeaders, $proxy,
/// $isSsl)`: whether the request goes through the proxy.
fn configure_headers_and_proxy(
    context: &mut HttpContext,
    host: &str,
    mut request_headers: Vec<Vec<u8>>,
    proxy: Option<&Proxy>,
    is_ssl: bool,
) -> bool {
    let Some(proxy) = proxy else {
        context.header = request_headers;
        context.ssl.peer_name = Some(host.to_owned());
        return false;
    };

    // Matching "no_proxy" should follow the behavior of curl

    for rule in &proxy.no_proxy {
        let dot_rule = format!(".{}", rule.trim_start_matches('.'));
        if "*" == rule || host == rule || host.ends_with(&dot_rule) {
            context.proxy = None;
            context.request_fulluri = false;
            context.header = request_headers;
            context.ssl.peer_name = Some(host.to_owned());
            return false;
        }
    }

    // PHP removes Proxy-Authorization from requests sent through a tunnel only when no other header contains this name before it
    let given = request_headers
        .extract_if(.., |h| starts_with_ci(h, "Proxy-Authorization:"))
        .collect::<Vec<_>>();
    let configured = || {
        let auth = proxy.auth.as_ref()?;
        Some([b"Proxy-Authorization: ".as_slice(), auth].concat())
    };
    if let Some(proxy_auth) = given.into_iter().next().or_else(configured) {
        request_headers.insert(0, proxy_auth);
    }

    context.proxy = Some(proxy.url.clone());
    context.request_fulluri = !is_ssl;
    context.header = request_headers;
    context.ssl.peer_name = None;
    true
}

// Helpers for the options array.

fn info_get(info: &PhpArray, name: &str) -> Value {
    info.get(&Key::from(name)).cloned().unwrap_or_default()
}

/// `implode('', $info['url'])`.
pub fn implode_url(url: &Value) -> Vec<u8> {
    match url {
        Value::Array(parts) => UrlParts::from_array(parts).implode(),
        other => bytes(other),
    }
}

fn append_debug(info: &mut PhpArray, text: &[u8]) {
    let mut debug = bytes(&info_get(info, "debug"));
    debug.extend_from_slice(text);
    info.insert("debug", Value::String(debug.into()));
}

fn append_debug_core(core: &Mutex<Core>, text: &[u8]) {
    append_debug(
        &mut core.lock().unwrap_or_else(PoisonError::into_inner).info,
        text,
    );
}

fn bytes(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|s| s.as_bytes().to_vec())
}

fn key_string(key: &Key) -> String {
    match key {
        Key::Int(i) => i.to_string(),
        Key::Str(s) => String::from_utf8_lossy(s.as_bytes()).into_owned(),
    }
}

fn len(data: &[u8]) -> i64 {
    i64::try_from(data.len()).unwrap_or(i64::MAX)
}

/// A string is truthy unless empty or `"0"`.
fn is_truthy_str(s: &str) -> bool {
    !s.is_empty() && s != "0"
}

fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    match options.get(&Key::from(name)) {
        None | Some(Value::Null) => None,
        Some(v) => Some(String::from_utf8_lossy(&bytes(v)).into_owned()),
    }
}

fn array_option(options: &PhpArray, name: &str) -> PhpArray {
    match options.get(&Key::from(name)) {
        Some(Value::Array(a)) => a.clone(),
        _ => PhpArray::new(),
    }
}

fn float_option(options: &PhpArray, name: &str) -> f64 {
    options
        .get(&Key::from(name))
        .map_or(0.0, php2rs_compatibility_tools::value::numeric::float_cast)
}

fn int_option(options: &PhpArray, name: &str) -> i64 {
    options
        .get(&Key::from(name))
        .map_or(0, php2rs_compatibility_tools::value::numeric::int_cast)
}

fn bool_option(options: &PhpArray, name: &str) -> bool {
    options.get(&Key::from(name)).is_some_and(Value::is_truthy)
}

/// `$options['headers']` as lines.
fn header_lines(options: &PhpArray) -> Vec<Vec<u8>> {
    array_option(options, "headers")
        .values()
        .map(bytes)
        .collect()
}

/// `$normalizedHeaders[$name][0] ?? null`.
fn first_header(normalized: &PhpArray, name: &str) -> Option<Vec<u8>> {
    normalized
        .get(&Key::from(name))
        .and_then(Value::as_array)
        .and_then(|values| values.values().next().map(bytes))
}

/// `parse_url($url, PHP_URL_HOST)`.
pub(crate) fn url_host(url: &[u8]) -> Option<String> {
    php2rs_compatibility_tools::value::url::parse_url(url)
        .and_then(|p| p.host)
        .map(|h| String::from_utf8_lossy(&h).into_owned())
}
