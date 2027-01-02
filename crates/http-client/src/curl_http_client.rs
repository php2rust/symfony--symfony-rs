//! Port of Symfony\Component\HttpClient\CurlHttpClient.php: a client on
//! libcurl, which runs requests concurrently.
//!
//! PHP calls `curl_setopt()` with the options it builds; here they are the
//! setters of the `curl` crate's easy handle, and an option libcurl
//! refuses gives upstream's "Curl option ... is not supported." error. The
//! options of `extra.curl` are checked as upstream does; of the others,
//! only those the safe API can set are supported (see
//! [`apply_extra_option`]).
//!
//! libcurl does not follow redirects itself: [`RedirectResolver`] gives a
//! [`RedirectPlan`] that the response applies (see
//! [`crate::response::curl_response`]).
//!
//! Not ported: HTTP/2 server push (`$maxPendingPushes` is kept but no
//! push is accepted) and the `CURLOPT_PROTOCOLS` limit, which the safe
//! API lacks: `prepareRequest()` and `parseUrl()` already accept only
//! `http:` and `https:` URLs.
//!
//! Upstream: symfony/http-client CurlHttpClient.php

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use curl::easy::{Auth, Easy2, HttpVersion, IpResolve, List, SslVersion};
use php2rs_compatibility_tools::value::net::validate_ip;
use php2rs_compatibility_tools::value::url::parse_url;
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, stream};
use psr_log::LoggerInterface;

use crate::callback::Callback;
use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{
    self, HttpClientTrait, UrlParts, call_pre_connect, dns_lookup, get_proxy_url,
    pre_connect_max_redirects, pre_connect_option, server_var,
};
use crate::internal::curl_client_state::{
    CURL_VERSION_HTTP2, CURL_VERSION_HTTP3, CURL_VERSION_HTTPS_PROXY, CurlClientState, Shared,
    curl_version,
};
use crate::native_http_client::{
    STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT, STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT,
    STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT, STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT,
};
use crate::response::curl_response::{Body, CurlHandler, CurlResponse, HandlerOptions};

const CLASS: &str = "Symfony\\Component\\HttpClient\\CurlHttpClient";

const HTTPS_PROXY_ERROR: &str = "Cannot use an \"https://\" proxy: the installed curl does not support HTTPS proxies and could connect to it in cleartext; curl 7.52 or higher is required.";

/// `CurlHttpClient::OPTIONS_DEFAULTS`.
pub fn options_defaults() -> PhpArray {
    let mut defaults = symfony_http_client_contracts::options_defaults();
    defaults.insert(
        "crypto_method",
        Value::Int(STREAM_CRYPTO_METHOD_TLSV1_2_CLIENT),
    );
    defaults
}

/// `self::$emptyDefaults`.
fn empty_defaults() -> PhpArray {
    let mut defaults = options_defaults();
    defaults.insert("auth_ntlm", Value::Null);
    defaults
}

/// The `CURLOPT_*` and `CURLINFO_*` constants the client names, with the
/// name `findConstantName()` finds first for each value.
const CONSTANTS: &[(&str, i64)] = &[
    ("CURLINFO_REDIRECT_COUNT", 2_097_172),
    ("CURLOPT_AUTOREFERER", 58),
    ("CURLOPT_BUFFERSIZE", 98),
    ("CURLOPT_CAINFO", 10065),
    ("CURLOPT_CAPATH", 10097),
    ("CURLOPT_CERTINFO", 172),
    ("CURLOPT_CONNECTTIMEOUT", 78),
    ("CURLOPT_CONNECTTIMEOUT_MS", 156),
    ("CURLOPT_CONNECT_TO", 10243),
    ("CURLOPT_COOKIE", 10022),
    ("CURLOPT_COOKIEFILE", 10031),
    ("CURLOPT_CUSTOMREQUEST", 10036),
    ("CURLOPT_DNS_CACHE_TIMEOUT", 92),
    ("CURLOPT_DNS_USE_GLOBAL_CACHE", 91),
    ("CURLOPT_ENCODING", 10102),
    ("CURLOPT_EXPECT_100_TIMEOUT_MS", 227),
    ("CURLOPT_FOLLOWLOCATION", 52),
    ("CURLOPT_FORBID_REUSE", 75),
    ("CURLOPT_FRESH_CONNECT", 74),
    ("CURLOPT_HEADER", 42),
    ("CURLOPT_HEADERFUNCTION", 20079),
    ("CURLOPT_HEADEROPT", 229),
    ("CURLOPT_HTTP09_ALLOWED", 285),
    ("CURLOPT_HTTPAUTH", 107),
    ("CURLOPT_HTTPGET", 80),
    ("CURLOPT_HTTPHEADER", 10023),
    ("CURLOPT_HTTPPROXYTUNNEL", 61),
    ("CURLOPT_HTTP_VERSION", 84),
    ("CURLOPT_INFILE", 10009),
    ("CURLOPT_INFILESIZE", 14),
    ("CURLOPT_INFILESIZE_LARGE", 30115),
    ("CURLOPT_INTERFACE", 10062),
    ("CURLOPT_IPRESOLVE", 113),
    ("CURLOPT_LOCALPORT", 139),
    ("CURLOPT_LOW_SPEED_LIMIT", 19),
    ("CURLOPT_LOW_SPEED_TIME", 20),
    ("CURLOPT_MAXCONNECTS", 71),
    ("CURLOPT_MAXFILESIZE", 114),
    ("CURLOPT_MAXREDIRS", 68),
    ("CURLOPT_NOBODY", 44),
    ("CURLOPT_NOPROGRESS", 43),
    ("CURLOPT_NOPROXY", 10177),
    ("CURLOPT_NOSIGNAL", 99),
    ("CURLOPT_PATH_AS_IS", 234),
    ("CURLOPT_PINNEDPUBLICKEY", 10230),
    ("CURLOPT_PORT", 3),
    ("CURLOPT_POST", 47),
    ("CURLOPT_POSTFIELDS", 10015),
    ("CURLOPT_POSTREDIR", 161),
    ("CURLOPT_PRIVATE", 10103),
    ("CURLOPT_PROGRESSFUNCTION", 20056),
    ("CURLOPT_PROTOCOLS", 181),
    ("CURLOPT_PROTOCOLS_STR", 10318),
    ("CURLOPT_PROXY", 10004),
    ("CURLOPT_PROXYTYPE", 101),
    ("CURLOPT_PROXYUSERPWD", 10006),
    ("CURLOPT_PUT", 54),
    ("CURLOPT_READFUNCTION", 20012),
    ("CURLOPT_REDIR_PROTOCOLS", 182),
    ("CURLOPT_REDIR_PROTOCOLS_STR", 10319),
    ("CURLOPT_REFERER", 10016),
    ("CURLOPT_RESOLVE", 10203),
    ("CURLOPT_RETURNTRANSFER", 19913),
    ("CURLOPT_SHARE", 10100),
    ("CURLOPT_SSLCERT", 10025),
    ("CURLOPT_SSLCERTPASSWD", 10026),
    ("CURLOPT_SSLKEY", 10087),
    ("CURLOPT_SSLVERSION", 32),
    ("CURLOPT_SSL_CIPHER_LIST", 10083),
    ("CURLOPT_SSL_VERIFYHOST", 81),
    ("CURLOPT_SSL_VERIFYPEER", 64),
    ("CURLOPT_SSL_VERIFYSTATUS", 232),
    ("CURLOPT_STDERR", 10037),
    ("CURLOPT_TCP_KEEPALIVE", 213),
    ("CURLOPT_TCP_KEEPIDLE", 214),
    ("CURLOPT_TCP_KEEPINTVL", 215),
    ("CURLOPT_TCP_NODELAY", 121),
    ("CURLOPT_TIMEOUT", 13),
    ("CURLOPT_TIMEOUT_MS", 155),
    ("CURLOPT_UNIX_SOCKET_PATH", 10231),
    ("CURLOPT_UNRESTRICTED_AUTH", 105),
    ("CURLOPT_UPLOAD", 46),
    ("CURLOPT_URL", 10002),
    ("CURLOPT_USERAGENT", 10018),
    ("CURLOPT_USERPWD", 10005),
    ("CURLOPT_VERBOSE", 41),
    ("CURLOPT_WRITEFUNCTION", 20011),
];

/// The value of a constant of [`CONSTANTS`].
const fn constant(name: &str) -> i64 {
    let mut i = 0;
    while i < CONSTANTS.len() {
        if str_eq(CONSTANTS[i].0, name) {
            return CONSTANTS[i].1;
        }
        i += 1;
    }
    panic!("an unknown constant")
}

const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// `findConstantName($opt)`.
fn find_constant_name(opt: i64) -> Option<&'static str> {
    CONSTANTS.iter().find(|(_, v)| *v == opt).map(|(n, _)| *n)
}

/// `$curloptsToConfig` of `validateExtraCurlOptions()`.
const CURLOPTS_TO_CONFIG: &[(&str, &str)] = &[
    // options used in CurlHttpClient
    ("CURLOPT_HTTPAUTH", "auth_ntlm"),
    ("CURLOPT_USERPWD", "auth_ntlm"),
    ("CURLOPT_RESOLVE", "resolve"),
    ("CURLOPT_NOSIGNAL", "timeout"),
    ("CURLOPT_HTTPHEADER", "headers"),
    ("CURLOPT_INFILE", "body"),
    ("CURLOPT_READFUNCTION", "body"),
    ("CURLOPT_INFILESIZE", "body"),
    ("CURLOPT_POSTFIELDS", "body"),
    ("CURLOPT_UPLOAD", "body"),
    ("CURLOPT_INTERFACE", "bindto"),
    ("CURLOPT_TIMEOUT_MS", "max_duration"),
    ("CURLOPT_TIMEOUT", "max_duration"),
    ("CURLOPT_CONNECTTIMEOUT_MS", "max_connect_duration"),
    ("CURLOPT_CONNECTTIMEOUT", "max_connect_duration"),
    ("CURLOPT_MAXREDIRS", "max_redirects"),
    ("CURLOPT_POSTREDIR", "max_redirects"),
    ("CURLOPT_PROXY", "proxy"),
    ("CURLOPT_NOPROXY", "no_proxy"),
    ("CURLOPT_SSL_VERIFYPEER", "verify_peer"),
    ("CURLOPT_SSL_VERIFYHOST", "verify_host"),
    ("CURLOPT_CAINFO", "cafile"),
    ("CURLOPT_CAPATH", "capath"),
    ("CURLOPT_SSL_CIPHER_LIST", "ciphers"),
    ("CURLOPT_SSLCERT", "local_cert"),
    ("CURLOPT_SSLKEY", "local_pk"),
    ("CURLOPT_SSLCERTPASSWD", "passphrase"),
    ("CURLOPT_CERTINFO", "capture_peer_cert_chain"),
    ("CURLOPT_USERAGENT", "normalized_headers"),
    ("CURLOPT_REFERER", "headers"),
    ("CURLOPT_COOKIE", "headers"),
    // options used in CurlResponse
    ("CURLOPT_NOPROGRESS", "on_progress"),
    ("CURLOPT_PROGRESSFUNCTION", "on_progress"),
    ("CURLOPT_UNIX_SOCKET_PATH", "bindto"),
    ("CURLOPT_PINNEDPUBLICKEY", "peer_fingerprint"),
];

/// `$curloptsToCheck` of `validateExtraCurlOptions()`.
const CURLOPTS_TO_CHECK: &[&str] = &[
    "CURLOPT_PRIVATE",
    "CURLOPT_HEADERFUNCTION",
    "CURLOPT_WRITEFUNCTION",
    "CURLOPT_VERBOSE",
    "CURLOPT_STDERR",
    "CURLOPT_RETURNTRANSFER",
    "CURLOPT_URL",
    "CURLOPT_FOLLOWLOCATION",
    "CURLOPT_HEADER",
    "CURLOPT_HTTP_VERSION",
    "CURLOPT_PORT",
    "CURLOPT_DNS_USE_GLOBAL_CACHE",
    "CURLOPT_PROTOCOLS",
    "CURLOPT_REDIR_PROTOCOLS",
    "CURLOPT_COOKIEFILE",
    "CURLOPT_UNRESTRICTED_AUTH",
    "CURLINFO_REDIRECT_COUNT",
    "CURLOPT_PROTOCOLS_STR",
    "CURLOPT_REDIR_PROTOCOLS_STR",
    "CURLOPT_HTTP09_ALLOWED",
    "CURLOPT_HEADEROPT",
];

/// `CurlHttpClient`.
#[derive(Clone)]
pub struct CurlHttpClient {
    default_options: PhpArray,
    multi: Arc<CurlClientState>,
    trait_: HttpClientTrait,
    logger: Option<Arc<dyn LoggerInterface>>,
}

impl std::fmt::Debug for CurlHttpClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CurlHttpClient")
            .field("default_options", &self.default_options)
            .field("multi", &self.multi)
            .finish_non_exhaustive()
    }
}

impl CurlHttpClient {
    /// `new CurlHttpClient($defaultOptions, $maxHostConnections,
    /// $maxPendingPushes)`; PHP's defaults are `[]`, 6 and 0.
    ///
    /// # Errors
    ///
    /// What `prepareRequest()` throws for the default options.
    pub fn new(
        default_options: PhpArray,
        max_host_connections: i64,
        max_pending_pushes: i64,
    ) -> Result<Self> {
        let trait_ = HttpClientTrait::new(CLASS).with_empty_defaults(empty_defaults());
        let mut defaults = empty_defaults();
        let mut extra = PhpArray::new();
        extra.insert("use_persistent_connections", Value::Bool(false));
        // A list of extra curl options indexed by their corresponding CURLOPT_*
        extra.insert("curl", Value::Array(PhpArray::new()));
        defaults.insert("extra", Value::Array(extra));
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

        Ok(Self {
            default_options: defaults,
            multi: Arc::new(CurlClientState::new(
                max_host_connections,
                max_pending_pushes,
            )),
            trait_,
            logger: None,
        })
    }

    /// `new CurlHttpClient()`.
    pub fn default_client() -> Self {
        Self::new(PhpArray::new(), 6, 0).unwrap_or_else(|_| unreachable!("empty options are valid"))
    }

    /// `setLogger($logger)`.
    pub fn set_logger(&mut self, logger: Arc<dyn LoggerInterface>) {
        self.multi.lock().logger = Some(Arc::clone(&logger));
        self.logger = Some(logger);
    }

    /// The state the client shares with its responses (upstream's tests
    /// read it as the private `$multi` by reflection).
    pub const fn client_state(&self) -> &Arc<CurlClientState> {
        &self.multi
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.multi.reset(false);
    }

    /// `reset(true)`: also closes the idle connections.
    pub fn shutdown(&self) {
        self.multi.reset(true);
    }

    /// `request()`, giving the response as a [`CurlResponse`].
    ///
    /// # Errors
    ///
    /// What `prepareRequest()` throws, an `InvalidArgumentException` for a
    /// bad `auth_ntlm` or `extra.curl` option, or a `TransportException`
    /// for an HTTPS proxy curl cannot use, a fingerprint that is not
    /// `pin-sha256`, or an option libcurl refuses.
    #[expect(clippy::too_many_lines, reason = "one PHP method")]
    pub fn request_curl(
        &self,
        method: &str,
        url: &[u8],
        options: PhpArray,
    ) -> Result<Arc<CurlResponse>> {
        let (url, mut options) = self.trait_.prepare_request(
            Some(method.as_bytes()),
            Some(url),
            options,
            &self.default_options,
            false,
        )?;
        let url = url.unwrap_or_default();
        let scheme = url.scheme.clone().unwrap_or_default();
        let authority = url.authority.clone().unwrap_or_default();
        let parsed = php2rs_compatibility_tools::value::url::parse_url(&authority);
        let host = parsed
            .as_ref()
            .and_then(|p| p.host.clone())
            .map_or_else(String::new, |h| String::from_utf8_lossy(&h).into_owned());
        let port = parsed
            .as_ref()
            .and_then(|p| p.port)
            .filter(|p| *p != 0)
            .unwrap_or_else(|| {
                if b"http:" == scheme.as_slice() {
                    80
                } else {
                    443
                }
            });
        let mut proxy = get_proxy_url(bytes_option(&options, "proxy").as_deref(), &url);
        let no_proxy = bytes_option(&options, "no_proxy")
            .map(|n| String::from_utf8_lossy(&n).into_owned())
            .or_else(|| server_var("no_proxy"))
            .or_else(|| server_var("NO_PROXY"))
            .unwrap_or_default();
        check_https_proxy_support(proxy.as_deref(), &url, &no_proxy)?;

        // CURLOPT_CONNECT_TO, added in curl 7.49, pins each connection to the IP that "resolve" gives or that "pre_connect" accepted
        let has_connect_to = 0x0007_3100 <= curl_version().version_number;
        let pre_connect_option = pre_connect_option(&options);
        // The value of CURLOPT_NOPROXY
        let curl_no_proxy = if pre_connect_option.is_some() {
            let https = UrlParts {
                scheme: Some(b"https:".to_vec()),
                ..UrlParts::default()
            };
            if !has_connect_to {
                // The IPs of redirect targets cannot be pinned, so redirects are returned instead of being followed
                options.insert("max_redirects", Value::Int(0));
            } else if get_proxy_url(bytes_option(&options, "proxy").as_deref(), &https).is_none()
                && let Some(max_redirects) = pre_connect_max_redirects(&options)
            {
                // Without any proxy (the one for "https:" defaults to the one for "http:"), each connection is checked, so redirects can be followed up to the limit that comes with "pre_connect"
                options.insert("max_redirects", Value::Int(max_redirects));
            }

            // The proxy has to be known before connecting, so "no_proxy" and empty proxies are handled here instead of by curl
            proxy = used_proxy(proxy, &no_proxy, &host);
            ""
        } else {
            no_proxy.as_str()
        };
        let url_string = url.implode();

        let normalized = array_option(&options, "normalized_headers");
        let mut headers = header_lines(&options);
        if !normalized.contains_key(&Key::from("user-agent")) {
            headers.push(b"User-Agent: Symfony HttpClient (Curl)".to_vec());
        }

        let http_version = float_option(&options, "http_version");
        let features = curl_version().features;
        #[expect(clippy::float_cmp, reason = "PHP's === on the float cast")]
        let mut version = if 1.0 == http_version {
            Some(HttpVersion::V10)
        } else if 1.1 == http_version {
            Some(HttpVersion::V11)
        } else if 3.0 == http_version
            && b"https:" == scheme.as_slice()
            && 0 != CURL_VERSION_HTTP3 & features
            && !will_use_proxy(proxy.as_deref(), curl_no_proxy, &host)
        {
            // CURL_HTTP_VERSION_3 falls back to older versions since curl 7.88, which added CURL_HTTP_VERSION_3ONLY
            Some(HttpVersion::V3)
        } else if 0 != CURL_VERSION_HTTP2 & features
            && (b"https:" == scheme.as_slice() || 2.0 == http_version)
        {
            // `CURL_HTTP_VERSION_2_PRIOR_KNOWLEDGE` or `CURL_HTTP_VERSION_2_0`
            Some(if 2.0 == http_version {
                HttpVersion::V2PriorKnowledge
            } else {
                HttpVersion::V2
            })
        } else {
            None
        };

        let mut ntlm_origin_key = None;
        let mut auth_ntlm = None;
        let mut fresh_connect = false;
        if let Some(ntlm) = options
            .get(&Key::from("auth_ntlm"))
            .filter(|v| !v.is_null())
            .cloned()
        {
            version = Some(HttpVersion::V11);
            let ntlm = match ntlm {
                Value::Array(parts) => {
                    let count = parts.len();
                    if count == 0 || count > 2 {
                        return Err(Exception::invalid_argument(format!(
                            "Option \"auth_ntlm\" must contain 1 or 2 elements, {count} given."
                        )));
                    }
                    let parts: Vec<Vec<u8>> = parts.values().map(bytes).collect();
                    Value::String(parts.join(b":".as_slice()).into())
                }
                other => other,
            };
            let Value::String(ntlm) = ntlm else {
                return Err(Exception::invalid_argument(format!(
                    "Option \"auth_ntlm\" must be a string or an array, \"{}\" given.",
                    ntlm.debug_type()
                )));
            };
            auth_ntlm = Some(ntlm.as_bytes().to_vec());

            let key =
                CurlClientState::origin_key(&String::from_utf8_lossy(&scheme), &host, Some(port));
            if self
                .multi
                .lock()
                .ntlm_requires_fresh_connection
                .contains(&key)
            {
                fresh_connect = true;
            }
            ntlm_origin_key = Some(key);
        }

        let mut connect_to = None;
        let mut resolve = array_option(&options, "resolve");
        if let Some(callback) = &pre_connect_option {
            let pin = pre_connect(
                callback,
                &url,
                proxy.as_deref(),
                &resolve,
                self.multi.shared(),
            )?;

            if has_connect_to {
                connect_to = Some(pin);
            } else if let Some(ip) = {
                let fields = self.multi.lock();
                fields
                    .dns_cache
                    .hostnames
                    .get(&Key::from(host.as_str()))
                    .cloned()
            } && !ip.is_null()
                && resolve
                    .get(&Key::from(host.as_str()))
                    .is_none_or(Value::is_null)
            {
                // Without CURLOPT_CONNECT_TO, CURLOPT_RESOLVE pins the accepted IP, also when "resolve" maps the host to null
                resolve.insert(host.as_str(), ip);
            }
        }

        // curl's resolve feature varies by host:port but ours varies by host only, let's handle this with our own DNS map
        let mut resolve_list = None;
        let mut resolved_connect_to = Vec::new();
        {
            let mut fields = self.multi.lock();
            let host_key = Key::from(host.as_str());
            if let Some(ip) = fields.dns_cache.hostnames.get(&host_key).cloned()
                && !ip.is_null()
                && !resolve.contains_key(&host_key)
            {
                resolve.insert(host_key, ip);
            }

            if !resolve.is_empty() || !fields.dns_cache.evictions.is_empty() {
                // First reset any old DNS cache entries then add the new ones
                let mut list = std::mem::take(&mut fields.dns_cache.evictions);
                for (resolve_host, ip) in resolve.iter() {
                    let resolve_host = key_string(resolve_host);
                    if !ip.is_null() && resolve_host.starts_with('-') {
                        return Err(Exception::invalid_argument(format!(
                            "Cannot resolve host \"{resolve_host}\": curl would read it as the removal of an entry."
                        )));
                    }

                    list.push(if ip.is_null() {
                        format!("-{resolve_host}:{port}")
                    } else {
                        format!(
                            "{resolve_host}:{port}:{}",
                            String::from_utf8_lossy(&bytes(ip))
                        )
                    });
                    fields
                        .dns_cache
                        .hostnames
                        .insert(resolve_host.as_str(), ip.clone());
                    // curl reuses connections by host name, whatever their IP, unless CURLOPT_CONNECT_TO is set; with a proxy, that option would force a CONNECT tunnel
                    let ip = String::from_utf8_lossy(&bytes(ip)).into_owned();
                    if has_connect_to
                        && validate_ip(ip.as_bytes(), true, true)
                        && (proxy.as_deref().is_some_and(<[u8]>::is_empty)
                            || !will_use_proxy(proxy.as_deref(), &no_proxy, &resolve_host))
                    {
                        resolved_connect_to.push(connect_to_entry(
                            &format!("{resolve_host}:{port}"),
                            &ip,
                            port,
                        ));
                    }
                    let removal = format!("-{resolve_host}:{port}");
                    if !fields.dns_cache.removals.contains(&removal) {
                        fields.dns_cache.removals.push(removal);
                    }
                }
                resolve_list = Some(list);
            }
        }

        if !normalized.contains_key(&Key::from("accept-encoding")) {
            // Expose only one encoding, some servers mess up when more are provided
            headers.push(b"Accept-Encoding: gzip".to_vec());
        }
        let body = options.get(&Key::from("body")).cloned().unwrap_or_default();
        let string_body = match &body {
            Value::String(s) => Some(s.as_bytes().to_vec()),
            _ => None,
        };

        let mut http_header = Vec::new();
        headers.retain(|header| {
            if string_body.as_ref().is_some_and(|b| !b.is_empty())
                && starts_with_ci(header, "Content-Length: ")
            {
                // Let curl handle Content-Length headers
                return false;
            }
            if header.len() >= 2
                && b':' == header[header.len() - 2]
                && find(header, b": ") == Some(header.len() - 2)
            {
                // curl requires a special syntax to send empty headers
                let mut h = header[..header.len() - 2].to_vec();
                h.push(b';');
                http_header.push(h);
            } else {
                http_header.push(header.clone());
            }
            true
        });
        options.insert(
            "headers",
            Value::Array(PhpArray::list(
                headers.iter().map(|h| Value::String(h.clone().into())),
            )),
        );

        // Prevent curl from sending its default Accept and Expect headers
        for header in ["accept", "expect"] {
            if first_header(&normalized, header).is_none() {
                http_header.push(format!("{header}:").into_bytes());
            }
        }

        let mut forbid_reuse = fresh_connect;
        let mut in_file_size = None;
        let mut upload = false;
        let mut post_fields = None;
        let request_body = if let Some(string_body) = &string_body {
            if !string_body.is_empty() || "POST" == method {
                post_fields = Some(string_body.clone());
            }
            Body::None
        } else {
            if auth_ntlm.is_some() {
                // Reusing NTLM connections requires seeking capability, which only string bodies support
                forbid_reuse = true;
            }

            let request_body = match &body {
                Value::Resource(resource) => {
                    let is_seekable = stream::stream_get_meta_data(resource)
                        .ok()
                        .and_then(|meta| meta.get(&Key::from("seekable")).map(Value::is_truthy))
                        .unwrap_or(false);
                    let start = if is_seekable {
                        stream::ftell(resource)?
                    } else {
                        None
                    };
                    Body::Resource(resource.clone(), start)
                }
                other => Body::Callback {
                    body: other.clone(),
                    buffer: Vec::new(),
                    eof: false,
                },
            };

            if let Some(length) = first_header(&normalized, "content-length") {
                let size = length.get("Content-Length: ".len()..).unwrap_or_default();
                in_file_size = Some(php2rs_compatibility_tools::value::numeric::int_cast(
                    &Value::String(size.into()),
                ));
            }
            if !normalized.contains_key(&Key::from("transfer-encoding")) {
                http_header.push(if in_file_size.is_some() {
                    b"Transfer-Encoding:".to_vec()
                } else {
                    b"Transfer-Encoding: chunked".to_vec()
                });
            }

            if "POST" != method {
                upload = true;
                if !normalized.contains_key(&Key::from("content-type")) && Some(0) != in_file_size {
                    http_header.push(b"Content-Type: application/x-www-form-urlencoded".to_vec());
                }
            }
            request_body
        };

        let peer_fingerprint = array_option(&options, "peer_fingerprint");
        let pinned = if peer_fingerprint.is_empty() {
            None
        } else {
            let Some(Value::Array(pins)) = peer_fingerprint.get(&Key::from("pin-sha256")) else {
                return Err(Exception::transport(format!(
                    "{CLASS} supports only \"pin-sha256\" fingerprints."
                )));
            };
            let pins: Vec<String> = pins
                .values()
                .map(|p| String::from_utf8_lossy(&bytes(p)).into_owned())
                .collect();
            Some(format!("sha256//{}", pins.join(";sha256//")))
        };

        let extra = array_option(&options, "extra");
        let extra_curl = match extra.get(&Key::from("curl")) {
            Some(Value::Array(curl)) if !curl.is_empty() => {
                validate_extra_curl_options(curl)?;
                curl.clone()
            }
            _ => PhpArray::new(),
        };

        if let Some(logger) = &self.logger {
            logger.info(
                &format!(
                    "Request: \"{method} {}\"",
                    String::from_utf8_lossy(&url_string)
                ),
                psr_log::Context::default(),
            );
        }
        if extra
            .get(&Key::from("use_persistent_connections"))
            .is_some_and(Value::is_truthy)
        {
            self.multi.persistent_share();
        } else {
            self.multi.share();
        }

        let max_redirects = int_option(&options, "max_redirects").max(0);
        let redirect = RedirectResolver::new(
            &options,
            &http_header,
            scheme,
            authority,
            no_proxy.clone(),
            pre_connect_option,
            Arc::clone(self.multi.shared()),
        );
        let on_progress = options
            .get(&Key::from("on_progress"))
            .filter(|v| v.is_truthy())
            .cloned();
        let upload_length = match (&string_body, in_file_size) {
            (Some(b), _) if post_fields.is_some() => {
                #[expect(clippy::cast_precision_loss, reason = "a body size")]
                let n = b.len() as f64;
                n
            }
            #[expect(clippy::cast_precision_loss, reason = "a body size")]
            (_, Some(n)) => n as f64,
            _ => -1.0,
        };
        let handler = CurlHandler::new(HandlerOptions {
            shared: Arc::clone(self.multi.shared()),
            logger: self.logger.clone(),
            max_redirects,
            auth_ntlm: auth_ntlm.is_some(),
            resolve_redirect: redirect,
            on_progress,
            body: request_body,
            url: url_string.clone(),
            method: method.to_owned(),
            upload_length,
            cainfo: bytes_option(&options, "cafile"),
            capath: bytes_option(&options, "capath"),
            ntlm_origin_key,
        });
        let mut easy = Easy2::new(handler);

        // curl_setopt(), in PHP's order
        let url_str = String::from_utf8_lossy(&url_string).into_owned();
        set("CURLOPT_URL", easy.url(&url_str))?;
        set("CURLOPT_TCP_NODELAY", easy.tcp_nodelay(true))?;
        set("CURLOPT_FOLLOWLOCATION", easy.follow_location(false))?;
        // Keep track of cookies during redirects
        set("CURLOPT_COOKIEFILE", easy.cookie_file(""))?;
        // Always set, so that curl doesn't resolve the proxy from its own environment
        let proxy_str = proxy
            .as_deref()
            .map_or_else(String::new, |p| String::from_utf8_lossy(p).into_owned());
        set("CURLOPT_PROXY", easy.proxy(&proxy_str))?;
        set("CURLOPT_NOPROXY", easy.noproxy(curl_no_proxy))?;
        set(
            "CURLOPT_SSL_VERIFYPEER",
            easy.ssl_verify_peer(bool_option(&options, "verify_peer")),
        )?;
        set(
            "CURLOPT_SSL_VERIFYHOST",
            easy.ssl_verify_host(bool_option(&options, "verify_host")),
        )?;
        if let Some(cafile) = string_option(&options, "cafile") {
            set("CURLOPT_CAINFO", easy.cainfo(cafile))?;
        }
        if let Some(capath) = string_option(&options, "capath") {
            set("CURLOPT_CAPATH", easy.capath(capath))?;
        }
        if let Some(ciphers) = string_option(&options, "ciphers") {
            set("CURLOPT_SSL_CIPHER_LIST", easy.ssl_cipher_list(&ciphers))?;
        }
        if let Some(local_cert) = string_option(&options, "local_cert") {
            set("CURLOPT_SSLCERT", easy.ssl_cert(local_cert))?;
        }
        if let Some(local_pk) = string_option(&options, "local_pk") {
            set("CURLOPT_SSLKEY", easy.ssl_key(local_pk))?;
        }
        if let Some(passphrase) = string_option(&options, "passphrase") {
            set("CURLOPT_SSLCERTPASSWD", easy.key_password(&passphrase))?;
        }
        // A curl that cannot capture the chain is not an error.
        let _ = easy.certinfo(bool_option(&options, "capture_peer_cert_chain"));
        let ssl_version = match int_option(&options, "crypto_method") {
            STREAM_CRYPTO_METHOD_TLSV1_3_CLIENT => SslVersion::Tlsv13,
            STREAM_CRYPTO_METHOD_TLSV1_1_CLIENT => SslVersion::Tlsv11,
            STREAM_CRYPTO_METHOD_TLSV1_0_CLIENT => SslVersion::Tlsv10,
            _ => SslVersion::Tlsv12,
        };
        set("CURLOPT_SSLVERSION", easy.ssl_version(ssl_version))?;
        if let Some(version) = version {
            set("CURLOPT_HTTP_VERSION", easy.http_version(version))?;
        }
        if let Some(ntlm) = &auth_ntlm {
            let mut auth = Auth::new();
            auth.ntlm(true);
            set("CURLOPT_HTTPAUTH", easy.http_auth(&auth))?;
            let ntlm = String::from_utf8_lossy(ntlm);
            let (user, pass) = ntlm.split_once(':').unwrap_or((&ntlm, ""));
            set("CURLOPT_USERPWD", easy.username(user))?;
            set("CURLOPT_USERPWD", easy.password(pass))?;
            if fresh_connect {
                set("CURLOPT_FRESH_CONNECT", easy.fresh_connect(true))?;
            }
        }
        if forbid_reuse {
            set("CURLOPT_FORBID_REUSE", easy.forbid_reuse(true))?;
        }
        if let Some(list) = resolve_list {
            set(
                "CURLOPT_RESOLVE",
                easy.resolve(to_list(list.iter().map(String::as_bytes))?),
            )?;
        }
        set("CURLOPT_CUSTOMREQUEST", easy.custom_request(method))?;
        if "POST" == method {
            // Use CURLOPT_POST to have browser-like POST-to-GET redirects for 301, 302 and 303
            set("CURLOPT_POST", easy.post(true))?;
        } else if "HEAD" == method {
            set("CURLOPT_NOBODY", easy.nobody(true))?;
        }
        if float_option(&options, "timeout") < 1.0 {
            set("CURLOPT_NOSIGNAL", easy.signal(false))?;
        }
        set(
            "CURLOPT_HTTPHEADER",
            easy.http_headers(to_list(http_header.iter().map(Vec::as_slice))?),
        )?;
        if let Some(size) = in_file_size {
            let name = if size >= 1 << 31 {
                "CURLOPT_INFILESIZE_LARGE"
            } else {
                "CURLOPT_INFILESIZE"
            };
            set(name, easy.in_filesize(u64::try_from(size).unwrap_or(0)))?;
        }
        if upload {
            set("CURLOPT_UPLOAD", easy.upload(true))?;
        }
        if let Some(fields) = &post_fields {
            set("CURLOPT_POSTFIELDS", easy.post_fields_copy(fields))?;
        }
        if let Some(pinned) = &pinned {
            set("CURLOPT_PINNEDPUBLICKEY", easy.pinned_public_key(pinned))?;
        }
        if let Some(bindto) =
            string_option(&options, "bindto").filter(|b| !b.is_empty() && "0" != b)
        {
            if Path::new(&bindto).exists() {
                set("CURLOPT_UNIX_SOCKET_PATH", easy.unix_socket(&bindto))?;
            } else if let Some((interface, port)) = bind_host_port(&bindto) {
                set(
                    "CURLOPT_INTERFACE",
                    easy.interface(interface.trim_matches(['[', ']'])),
                )?;
                set(
                    "CURLOPT_LOCALPORT",
                    easy.set_local_port(port.parse().unwrap_or(0)),
                )?;
            } else {
                set("CURLOPT_INTERFACE", easy.interface(&bindto))?;
            }
        }
        let max_duration = float_option(&options, "max_duration");
        if 0.0 < max_duration {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "PHP's int cast of a positive float"
            )]
            let ms = (1000.0 * max_duration) as u64;
            set(
                "CURLOPT_TIMEOUT_MS",
                easy.timeout(Duration::from_millis(ms)),
            )?;
        }
        let max_connect_duration = float_option(&options, "max_connect_duration");
        if 0.0 < max_connect_duration {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "PHP's ceil() of a positive float"
            )]
            let ms = (1000.0 * max_connect_duration).ceil() as u64;
            set(
                "CURLOPT_CONNECTTIMEOUT_MS",
                easy.connect_timeout(Duration::from_millis(ms)),
            )?;
        }
        for (opt, value) in extra_curl.iter() {
            let Key::Int(opt) = opt else {
                continue;
            };
            if constant("CURLOPT_CONNECT_TO") == *opt && connect_to.is_some() {
                continue;
            }
            apply_extra_option(&mut easy, *opt, value)?;
        }
        if connect_to.is_none()
            && !resolved_connect_to.is_empty()
            && !extra_curl.contains_key(&Key::from(constant("CURLOPT_CONNECT_TO")))
        {
            connect_to = Some(resolved_connect_to);
        }
        if let Some(list) = connect_to {
            set(
                "CURLOPT_CONNECT_TO",
                easy.connect_to(to_list(list.iter().map(String::as_bytes))?),
            )?;
        }

        Ok(CurlResponse::new(
            Arc::clone(&self.multi),
            easy,
            &options,
            method,
            &url_string,
        ))
    }

    /// `stream()` over curl responses.
    pub fn stream_curl(
        &self,
        responses: Vec<Arc<CurlResponse>>,
        timeout: Option<f64>,
    ) -> ResponseStream {
        if self.multi.has_handle() && !self.multi.lock().performing {
            // curl forbids removing handles from its callbacks, which closing a response would do otherwise
            self.multi.lock().performing = true;
            self.multi.run(|worker| {
                let _ = worker.multi.perform();
            });
            self.multi.lock().performing = false;
        }
        Box::new(CurlResponse::stream(responses, timeout))
    }
}

impl HttpClientInterface for CurlHttpClient {
    fn class_name(&self) -> &str {
        CLASS
    }

    fn reset(&self) {
        Self::reset(self);
    }

    fn shutdown(&self) {
        Self::shutdown(self);
    }

    fn request(&self, method: &str, url: &[u8], options: PhpArray) -> Result<Response> {
        Ok(self.request_curl(method, url, options)?)
    }

    /// Responses of another client make the stream fail, as PHP's
    /// `CurlResponse::schedule()` does with its type check.
    fn stream(&self, responses: Vec<Response>, timeout: Option<f64>) -> ResponseStream {
        let mut curls = Vec::with_capacity(responses.len());
        for response in responses {
            let Ok(curl) = response.into_any().downcast::<CurlResponse>() else {
                let error = Exception::other(
                    "TypeError",
                    "Symfony\\Component\\HttpClient\\Response\\CurlResponse::schedule(): Argument #1 ($response) must be of type Symfony\\Component\\HttpClient\\Response\\CurlResponse",
                );
                return Box::new(std::iter::once(Err(error)));
            };
            curls.push(curl);
        }
        self.stream_curl(curls, timeout)
    }

    fn with_options(&self, options: PhpArray) -> Result<Self> {
        Ok(Self {
            default_options: self
                .trait_
                .with_options(options, &self.default_options, false)?,
            multi: Arc::clone(&self.multi),
            trait_: self.trait_.clone(),
            logger: self.logger.clone(),
        })
    }
}

/// `curl_setopt()`: libcurl's refusal is upstream's error.
fn set(name: &str, result: std::result::Result<(), curl::Error>) -> Result<()> {
    result.map_err(|_| Exception::transport(format!("Curl option \"{name}\" is not supported.")))
}

/// A curl string list.
fn to_list<'a>(items: impl Iterator<Item = &'a [u8]>) -> Result<List> {
    let mut list = List::new();
    for item in items {
        list.append(&String::from_utf8_lossy(item))
            .map_err(|e| Exception::transport(e.description().to_owned()))?;
    }
    Ok(list)
}

/// `preg_match('/^(.*):(\d+)$/', $bindto)` unless it starts with `if!`.
fn bind_host_port(bindto: &str) -> Option<(&str, &str)> {
    if bindto.starts_with("if!") {
        return None;
    }
    let (host, port) = bindto.rsplit_once(':')?;
    (!port.is_empty() && port.bytes().all(|b| b.is_ascii_digit())).then_some((host, port))
}

/// An `extra.curl` option that passed `validateExtraCurlOptions()`: the
/// options the safe curl API can set.
///
/// # Errors
///
/// "Curl option ... is not supported." for the others.
fn apply_extra_option(easy: &mut Easy2<CurlHandler>, opt: i64, value: &Value) -> Result<()> {
    let name = find_constant_name(opt).map_or_else(|| opt.to_string(), str::to_owned);
    let int = php2rs_compatibility_tools::value::numeric::int_cast(value);
    let uint = u64::try_from(int).unwrap_or(0);
    let flag = value.is_truthy();
    let text = String::from_utf8_lossy(&bytes(value)).into_owned();
    let result = match opt {
        o if o == constant("CURLOPT_BUFFERSIZE") => {
            easy.buffer_size(usize::try_from(uint).unwrap_or(0))
        }
        o if o == constant("CURLOPT_IPRESOLVE") => easy.ip_resolve(match int {
            1 => IpResolve::V4,
            2 => IpResolve::V6,
            _ => IpResolve::Any,
        }),
        o if o == constant("CURLOPT_TCP_KEEPALIVE") => easy.tcp_keepalive(flag),
        o if o == constant("CURLOPT_TCP_KEEPIDLE") => easy.tcp_keepidle(Duration::from_secs(uint)),
        o if o == constant("CURLOPT_TCP_KEEPINTVL") => {
            easy.tcp_keepintvl(Duration::from_secs(uint))
        }
        o if o == constant("CURLOPT_LOW_SPEED_LIMIT") => {
            easy.low_speed_limit(u32::try_from(uint).unwrap_or(u32::MAX))
        }
        o if o == constant("CURLOPT_LOW_SPEED_TIME") => {
            easy.low_speed_time(Duration::from_secs(uint))
        }
        o if o == constant("CURLOPT_MAXFILESIZE") => easy.max_filesize(uint),
        o if o == constant("CURLOPT_DNS_CACHE_TIMEOUT") => {
            easy.dns_cache_timeout(Duration::from_secs(uint))
        }
        o if o == constant("CURLOPT_FRESH_CONNECT") => easy.fresh_connect(flag),
        o if o == constant("CURLOPT_FORBID_REUSE") => easy.forbid_reuse(flag),
        o if o == constant("CURLOPT_AUTOREFERER") => easy.autoreferer(flag),
        o if o == constant("CURLOPT_PATH_AS_IS") => easy.path_as_is(flag),
        o if o == constant("CURLOPT_EXPECT_100_TIMEOUT_MS") => {
            easy.expect_100_timeout(Duration::from_millis(uint))
        }
        o if o == constant("CURLOPT_MAXCONNECTS") => {
            easy.max_connects(u32::try_from(uint).unwrap_or(u32::MAX))
        }
        o if o == constant("CURLOPT_CONNECT_TO") => {
            let entries: Vec<Vec<u8>> = value
                .as_array()
                .map_or_default(|entries| entries.values().map(bytes).collect());
            easy.connect_to(to_list(entries.iter().map(Vec::as_slice))?)
        }
        o if o == constant("CURLOPT_ENCODING") => easy.accept_encoding(&text),
        _ => {
            return Err(Exception::transport(format!(
                "Curl option \"{name}\" is not supported."
            )));
        }
    };
    set(&name, result)
}

/// `validateExtraCurlOptions($options)`: options set internally cannot be
/// overridden.
///
/// # Errors
///
/// An `InvalidArgumentException` naming the option.
fn validate_extra_curl_options(options: &PhpArray) -> Result<()> {
    for (opt, _) in options.iter() {
        let Key::Int(opt) = opt else {
            continue;
        };
        let opt = *opt;
        let name = find_constant_name(opt);
        if let Some(name) = name
            && let Some((_, config)) = CURLOPTS_TO_CONFIG.iter().find(|(n, _)| *n == name)
        {
            return Err(Exception::invalid_argument(format!(
                "Cannot set \"{name}\" with \"extra.curl\", use option \"{config}\" instead."
            )));
        }

        if [
            constant("CURLOPT_POST"),
            constant("CURLOPT_PUT"),
            constant("CURLOPT_CUSTOMREQUEST"),
            constant("CURLOPT_HTTPGET"),
            constant("CURLOPT_NOBODY"),
        ]
        .contains(&opt)
        {
            return Err(Exception::invalid_argument(
                "The HTTP method cannot be overridden using \"extra.curl\".",
            ));
        }

        if let Some(name) = name
            && CURLOPTS_TO_CHECK.contains(&name)
        {
            return Err(Exception::invalid_argument(format!(
                "Cannot set \"{name}\" with \"extra.curl\"."
            )));
        }
    }
    Ok(())
}

/// `preg_split('/[\s,]+/', $noProxy, -1, $flags)`.
fn split_no_proxy(no_proxy: &str, no_empty: bool) -> Vec<&str> {
    let parts = no_proxy.split(|c: char| c.is_ascii_whitespace() || ',' == c || '\x0B' == c);
    let mut rules = Vec::new();
    let mut last_empty = false;
    for (i, part) in parts.enumerate() {
        if part.is_empty() {
            // Consecutive separators are one: only the first and the
            // last piece can be empty.
            if 0 == i {
                rules.push(part);
            }
            last_empty = true;
            continue;
        }
        last_empty = false;
        rules.push(part);
    }
    if last_empty && !no_proxy.is_empty() && rules.last().is_some_and(|r| !r.is_empty()) {
        rules.push("");
    }
    if no_empty {
        rules.retain(|r| !r.is_empty());
    }
    rules
}

/// `checkHttpsProxySupport($proxy, $url, $noProxy)`: rejects `https://`
/// proxies that curl cannot connect to over TLS.
///
/// # Errors
///
/// A `TransportException` when curl lacks HTTPS proxy support.
fn check_https_proxy_support(proxy: Option<&[u8]>, url: &UrlParts, no_proxy: &str) -> Result<()> {
    let Some(proxy) = proxy else {
        return Ok(());
    };
    if !starts_with_ci(proxy, "https://") {
        return Ok(());
    }
    if 0 != curl_version().features & CURL_VERSION_HTTPS_PROXY {
        return Ok(());
    }

    let host = php2rs_compatibility_tools::value::url::parse_url(
        url.authority.as_deref().unwrap_or_default(),
    )
    .and_then(|p| p.host)
    .map_or_else(String::new, |h| String::from_utf8_lossy(&h).into_owned());

    // Matching "no_proxy" should follow the behavior of curl
    for rule in split_no_proxy(no_proxy, true) {
        if "*" == rule
            || host == rule
            || host.ends_with(&format!(".{}", rule.trim_start_matches('.')))
        {
            return Ok(());
        }
    }

    Err(Exception::transport(HTTPS_PROXY_ERROR))
}

/// `willUseProxy($proxy, $noProxy, $host)`.
fn will_use_proxy(proxy: Option<&[u8]>, no_proxy: &str, host: &str) -> bool {
    if proxy.is_none() {
        return false;
    }
    if no_proxy.is_empty() {
        return true;
    }
    for rule in split_no_proxy(no_proxy, false) {
        let dot_rule = format!(".{}", rule.trim_start_matches('.'));
        if "*" == rule || host == rule || host.ends_with(&dot_rule) {
            return false;
        }
    }
    true
}

/// `'' !== $proxy && self::willUseProxy($proxy, $noProxy, $host) ? $proxy
/// : null`.
fn used_proxy(proxy: Option<Vec<u8>>, no_proxy: &str, host: &str) -> Option<Vec<u8>> {
    proxy.filter(|proxy| !proxy.is_empty() && will_use_proxy(Some(proxy), no_proxy, host))
}

/// An entry of `CURLOPT_CONNECT_TO` that connects to `ip` and `port`.
fn connect_to_entry(host_and_port: &str, ip: &str, port: i64) -> String {
    if ip.contains(':') {
        format!("{host_and_port}:[{ip}]:{port}")
    } else {
        format!("{host_and_port}:{ip}:{port}")
    }
}

/// `preConnect($preConnect, $url, $proxy, $resolve, $multi)`: resolves the
/// host of the URL, and the proxy when one is used, and lets `callback`
/// check their IPs. Gives the value of `CURLOPT_CONNECT_TO` that pins the
/// checked IP.
///
/// # Errors
///
/// What the callback throws, or a `TransportException` for a host that
/// does not resolve or a proxy without host.
fn pre_connect(
    callback: &Value,
    url: &UrlParts,
    proxy: Option<&[u8]>,
    resolve: &PhpArray,
    shared: &Shared,
) -> Result<Vec<String>> {
    let parsed = parse_url(url.authority.as_deref().unwrap_or_default()).unwrap_or_default();
    let host = String::from_utf8_lossy(&parsed.host.unwrap_or_default()).into_owned();
    let port = parsed.port.filter(|&port| 0 != port).unwrap_or_else(|| {
        if url.scheme.as_deref() == Some(b"http:") {
            80
        } else {
            443
        }
    });
    let url = url.implode();

    let check = |host: &str, port: i64| -> Result<String> {
        let accept = |ip: &str| call_pre_connect(callback, ip, host, port, &url);
        let literal = host.trim_matches(['[', ']']);
        let ip = if validate_ip(literal.as_bytes(), true, true) {
            Some(literal.to_owned())
        } else {
            let key = Key::from(host);
            let resolved = resolve
                .get(&key)
                .cloned()
                .or_else(|| shared.lock().dns_cache.hostnames.get(&key).cloned());
            resolved
                .filter(|ip| !ip.is_null())
                .map(|ip| String::from_utf8_lossy(&bytes(&ip)).into_owned())
        };
        let Some(ip) = ip else {
            let ip = dns_lookup(host, Some(&accept))?;
            let mut fields = shared.lock();
            fields
                .dns_cache
                .hostnames
                .insert(host, Value::from(ip.as_str()));
            return Ok(ip);
        };
        accept(&ip)?;
        Ok(ip)
    };

    // A proxy resolves the host itself, so the IP that is checked is the one that the host has from here
    let ip = check(&host, port)?;

    let Some(proxy) = proxy else {
        return Ok(vec![connect_to_entry(":", &ip, port)]);
    };

    let proxy = if find(proxy, b"://").is_some() {
        proxy.to_vec()
    } else {
        [b"http://", proxy].concat()
    };
    let proxy = parse_url(&proxy).unwrap_or_default();
    let Some(host) = proxy.host else {
        return Err(Exception::transport("Invalid HTTP proxy: host is missing."));
    };
    let default_port = if proxy.scheme.as_deref() == Some(b"https") {
        443
    } else {
        1080
    };
    check(
        &String::from_utf8_lossy(&host),
        proxy.port.unwrap_or(default_port),
    )?;

    // The proxy is configuration, so its IP isn't pinned, and CURLOPT_CONNECT_TO would change the target of the CONNECT request
    Ok(Vec::new())
}

/// `$redirectHeaders` of `createRedirectResolver()`.
#[derive(Debug, Clone)]
struct RedirectHeaders {
    scheme: Vec<u8>,
    authority: Vec<u8>,
    with_auth: Vec<Vec<u8>>,
    no_auth: Vec<Vec<u8>>,
    /// Whether `no_auth` is the current one of both.
    is_no_auth: bool,
}

/// What the response changes on its easy handle to follow a redirect.
#[derive(Debug, Clone)]
pub struct RedirectPlan {
    /// The URL to request.
    pub url: Vec<u8>,
    /// `CURLOPT_CUSTOMREQUEST`, when the method changes.
    pub method: Option<String>,
    /// `CURLOPT_HTTPHEADER`, when the headers change.
    pub headers: Option<Vec<Vec<u8>>>,
    /// `CURLOPT_PROXY`.
    pub proxy: String,
    /// `CURLOPT_CONNECT_TO`, when it changes.
    pub connect_to: Option<Vec<String>>,
    /// The origin of `url`: libcurl sends the credentials of `auth_ntlm` to
    /// the origin of the first request only.
    pub origin: String,
}

/// The closure `createRedirectResolver()` gives: it resolves relative URLs
/// on redirects and deals with authentication headers.
///
/// Work around CVE-2018-1000007: Authorization and Cookie headers should not follow redirects - fixed in Curl 7.64
#[derive(Debug)]
pub struct RedirectResolver {
    redirect_headers: Option<RedirectHeaders>,
    proxy: Option<Vec<u8>>,
    no_proxy: String,
    max_redirects: i64,
    pre_connect: Option<Value>,
    resolve: PhpArray,
    shared: Arc<Shared>,
}

/// `0 === stripos($h, $prefix)`.
fn starts_with_ci(h: &[u8], prefix: &str) -> bool {
    h.len() >= prefix.len() && h[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

impl RedirectResolver {
    /// `createRedirectResolver($options, $headers, $scheme, $authority,
    /// $noProxy, $preConnect, $multi)`.
    fn new(
        options: &PhpArray,
        headers: &[Vec<u8>],
        scheme: Vec<u8>,
        authority: Vec<u8>,
        no_proxy: String,
        pre_connect: Option<Value>,
        shared: Arc<Shared>,
    ) -> Self {
        let redirect_headers = (0 < int_option(options, "max_redirects")).then(|| {
            let with_auth: Vec<Vec<u8>> = headers
                .iter()
                .filter(|h| !starts_with_ci(h, "Host:"))
                .cloned()
                .collect();
            let mut no_auth = with_auth.clone();
            let normalized = array_option(options, "normalized_headers");
            if first_header(&normalized, "authorization").is_some()
                || first_header(&normalized, "cookie").is_some()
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
                is_no_auth: false,
            }
        });
        Self {
            redirect_headers,
            proxy: bytes_option(options, "proxy"),
            no_proxy,
            max_redirects: int_option(options, "max_redirects"),
            pre_connect,
            resolve: array_option(options, "resolve"),
            shared,
        }
    }

    /// `$resolveRedirect($ch, $location, $noContent)`: the redirect to
    /// follow, or `None` for a location that does not parse.
    ///
    /// # Errors
    ///
    /// The `TransportException` of `checkHttpsProxySupport()`, or what
    /// `pre_connect` throws.
    pub fn resolve(
        &mut self,
        effective_url: &[u8],
        location: &[u8],
        no_content: bool,
        redirect_count: i64,
    ) -> Result<Option<RedirectPlan>> {
        let invalid = |e: &Exception| {
            e.is_a("Symfony\\Component\\HttpClient\\Exception\\InvalidArgumentException")
        };
        let parsed =
            http_client_trait::parse_url(location, &PhpArray::new(), None).and_then(|location| {
                let base = http_client_trait::parse_url(effective_url, &PhpArray::new(), None)?;
                let url = http_client_trait::resolve_url(
                    location.clone(),
                    Some(&base),
                    &PhpArray::new(),
                )?;
                Ok((location, url))
            });
        let (location, url) = match parsed {
            Ok(parsed) => parsed,
            Err(e) if invalid(&e) => return Ok(None),
            Err(e) => return Err(e),
        };

        if no_content && let Some(rh) = &mut self.redirect_headers {
            let filter = |h: &Vec<u8>| {
                !starts_with_ci(h, "Content-Length:")
                    && !starts_with_ci(h, "Content-Type:")
                    && !starts_with_ci(h, "Transfer-Encoding:")
            };
            rh.no_auth.retain(filter);
            rh.with_auth.retain(filter);
        }

        let headers = self.redirect_headers.as_mut().and_then(|rh| {
            if location.authority.is_some() {
                // Authorization and Cookie headers MUST NOT follow except for the initial scheme and authority
                rh.is_no_auth = url.scheme.as_deref() != Some(rh.scheme.as_slice())
                    || location.authority.as_deref() != Some(rh.authority.as_slice());
            } else if !no_content {
                return None;
            }
            // A relative redirect stays on the origin of the previous request
            Some(if rh.is_no_auth {
                rh.no_auth.clone()
            } else {
                rh.with_auth.clone()
            })
        });

        let mut proxy = get_proxy_url(self.proxy.as_deref(), &url);
        check_https_proxy_support(proxy.as_deref(), &url, &self.no_proxy)?;

        let (host, port) = parse_url(url.authority.as_deref().unwrap_or_default())
            .map_or_default(|parsed| (parsed.host, parsed.port));
        let host = String::from_utf8_lossy(&host.unwrap_or_default()).into_owned();
        let scheme = String::from_utf8_lossy(url.scheme.as_deref().unwrap_or_default());
        let origin = CurlClientState::origin_key(&scheme, &host, port);

        let connect_to = if let Some(callback) = &self.pre_connect
            && redirect_count < self.max_redirects
        {
            proxy = used_proxy(proxy, &self.no_proxy, &host);
            let proxy = proxy.as_deref();
            let pin = pre_connect(callback, &url, proxy, &self.resolve, &self.shared)?;
            Some(pin)
        } else {
            None
        };

        Ok(Some(RedirectPlan {
            url: url.implode(),
            method: None,
            headers,
            proxy: proxy.map_or_else(String::new, |p| String::from_utf8_lossy(&p).into_owned()),
            connect_to,
            origin,
        }))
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

// Helpers for the options array.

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

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn bytes_option(options: &PhpArray, name: &str) -> Option<Vec<u8>> {
    match options.get(&Key::from(name)) {
        None | Some(Value::Null) => None,
        Some(v) => Some(bytes(v)),
    }
}

fn string_option(options: &PhpArray, name: &str) -> Option<String> {
    bytes_option(options, name).map(|b| String::from_utf8_lossy(&b).into_owned())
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
