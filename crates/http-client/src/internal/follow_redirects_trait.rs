//! Port of Symfony\Component\HttpClient\Internal\FollowRedirectsTrait.php:
//! redirects followed by a decorator, so that it can check each new URL
//! before the request is sent.
//!
//! The decorator sends the request with `max_redirects` 0 and follows the
//! redirects in an `AsyncResponse` passthru. PHP's passthru keeps the
//! method, the options and the redirect headers by reference, and the
//! number of redirects in a `static` variable of the closure: here they
//! are one state per call of [`follow_redirects`], shared by the passthru.
//!
//! Upstream: symfony/http-client Internal/FollowRedirectsTrait.php

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, numeric, php_array, stream};

use crate::callback::Callback;
use crate::contracts::{Chunk, HttpClientInterface};
use crate::exception::{Exception, Result};
use crate::http_client_trait::{HttpClientTrait, flatten, normalize_headers};
use crate::internal::generator::Generator;
use crate::response::{AsyncContext, AsyncResponse, ChunkIter, Passthru};

/// `\Closure(string $host, string $url, array &$options): void`, called
/// before each followed redirect.
pub type OnRedirect = Arc<dyn Fn(&[u8], &[u8], &mut PhpArray) -> Result<()> + Send + Sync>;

/// The `$redirectHeaders` of PHP's passthru.
struct RedirectHeaders {
    scheme: Option<Vec<u8>>,
    host: Vec<u8>,
    port: Option<i64>,
    with_auth: Value,
    no_auth: Value,
}

/// A request of a decorator that follows redirects itself, prepared by
/// [`prepare`].
pub struct Prepared {
    /// `$host`: the host name found in the URL.
    pub host: Vec<u8>,
    /// `$url`: the prepared, absolute URL.
    pub url: Vec<u8>,
    /// `$options`, as the decorated client gets them.
    pub options: PhpArray,
    /// `$useDecoratedMaxRedirects`: whether the default `max_redirects`
    /// option of the decorated client sets the limit.
    pub use_decorated_max_redirects: bool,
}

/// The start of `request()` of `NoPrivateNetworkHttpClient` and
/// `DnsResolvingHttpClient`: the request checked with the decorator's
/// default options, and the options to pass to the decorated client: the
/// given ones and `needed_options`.
///
/// # Errors
///
/// What `prepareRequest()` throws.
pub fn prepare(
    trait_: &HttpClientTrait,
    method: &str,
    url: &[u8],
    given_options: &PhpArray,
    default_options: &PhpArray,
    configured_options: &PhpArray,
    needed_options: &[&str],
) -> Result<Prepared> {
    let (url, mut options) = trait_.prepare_request(
        Some(method.as_bytes()),
        Some(url),
        given_options.clone(),
        default_options,
        true,
    )?;
    let url = url.unwrap_or_default();

    // Pass only the options given to this decorator and the ones it needs, so that the decorated client applies its default options to the others
    options = options
        .iter()
        .filter(|(name, _)| {
            given_options.contains_key(name)
                || configured_options.contains_key(name)
                || needed_options
                    .iter()
                    .any(|&needed| *name.bytes() == *needed.as_bytes())
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();

    // Credentials removed by the request must not be added back by the decorated client
    for name in ["auth_basic", "auth_bearer"] {
        if given_options
            .get(&Key::from(name))
            .is_some_and(|value| !value.is_truthy())
        {
            options.insert(name, Value::Null);
        }
    }

    let given_headers = normalize_headers(&get(given_options, "headers"))?;
    if !given_headers.contains_key(&Key::from("accept"))
        && let Value::Array(mut headers) = get(&options, "normalized_headers")
    {
        headers.remove(&Key::from("accept"));
        options.insert("headers", Value::Array(flatten(&headers)));
        options.insert("normalized_headers", Value::Array(headers));
    }

    let authority = url.authority.clone().unwrap_or_default();
    let is_given = |options: &PhpArray| !get(options, "max_redirects").is_null();
    Ok(Prepared {
        host: parse(&authority).host.unwrap_or_default(),
        url: url.implode(),
        options,
        use_decorated_max_redirects: !is_given(given_options) && !is_given(configured_options),
    })
}

/// `$this->noAuthOptions`: the options that remove the default credentials
/// of `client`, cached in `cache`.
fn no_auth_options<C: HttpClientInterface>(client: &C, cache: &OnceLock<PhpArray>) -> PhpArray {
    cache
        .get_or_init(|| {
            let mut options = php_array!["auth_basic" => Value::Null, "auth_bearer" => Value::Null];
            // A client that throws an InvalidArgumentException doesn't support NTLM. A shared client
            // cannot tell (`withOptions()` is a LogicException): the clients of this crate accept null.
            let supports_ntlm = client
                .with_options(php_array!["auth_ntlm" => Value::Null])
                .err()
                .is_none_or(|e| !e.is_a("InvalidArgumentException"));
            if supports_ntlm {
                options.insert("auth_ntlm", Value::Null);
            }
            options
        })
        .clone()
}

/// The seekable stream of the `body` option, with its position.
fn body_offset(options: &PhpArray) -> Result<Option<i64>> {
    let Value::Resource(body) = get(options, "body") else {
        return Ok(None);
    };
    let is_seekable =
        stream::stream_get_meta_data(&body).is_ok_and(|meta| get(&meta, "seekable").is_truthy());
    if is_seekable {
        Ok(stream::ftell(&body)?)
    } else {
        Ok(None)
    }
}

/// The options of a redirect to another origin: the decorated client must
/// not add its default credentials either.
fn without_credentials(options: &PhpArray, no_auth_options: &PhpArray) -> PhpArray {
    let array = |name: &str| match get(options, name) {
        Value::Array(array) => array,
        _ => PhpArray::new(),
    };
    let mut headers = array("headers");
    headers.union(&php_array![
        "Authorization" => Value::Array(PhpArray::new()),
        "Cookie" => Value::Array(PhpArray::new()),
    ]);
    let mut extra = php_array!["skip_default_credentials" => true];
    extra.union(&array("extra"));
    let mut without = php_array![
        "headers" => Value::Array(headers),
        "extra" => Value::Array(extra),
    ];
    without.union(no_auth_options);
    without.union(options);
    without
}

/// What PHP's passthru keeps by reference or in `static` variables.
struct State {
    method: String,
    options: PhpArray,
    redirect_headers: RedirectHeaders,
    redirect_count: i64,
}

fn get(array: &PhpArray, name: &str) -> Value {
    array.get(&Key::from(name)).cloned().unwrap_or(Value::Null)
}

/// Changes `$options['extra']` in place.
pub(crate) fn edit_extra(options: &mut PhpArray, edit: impl FnOnce(&mut PhpArray)) {
    if let Some(Value::Array(extra)) = options.get_mut(&Key::from("extra")) {
        edit(extra);
        return;
    }
    let mut extra = PhpArray::new();
    edit(&mut extra);
    if !extra.is_empty() {
        options.insert("extra", Value::Array(extra));
    }
}

/// `isset($options['normalized_headers'][$name])` for one of `names`.
fn has_normalized_header(options: &PhpArray, names: &[&str]) -> bool {
    match get(options, "normalized_headers") {
        Value::Array(headers) => names
            .iter()
            .any(|name| headers.get(&Key::from(*name)).is_some_and(|v| !v.is_null())),
        _ => false,
    }
}

/// `0 === stripos($h, $prefix)`.
fn starts_with_ci(h: &[u8], prefix: &str) -> bool {
    h.len() >= prefix.len() && h[..prefix.len()].eq_ignore_ascii_case(prefix.as_bytes())
}

/// `array_filter($headers, static fn ($h) => ...)`: the headers that start
/// with none of `prefixes`, keys kept.
fn filter_headers(headers: &Value, prefixes: &[&str]) -> Value {
    let Value::Array(headers) = headers else {
        return headers.clone();
    };
    let mut kept = PhpArray::new();
    for (key, header) in headers.iter() {
        let bytes = header.to_php_string().unwrap_or_default();
        if !prefixes
            .iter()
            .any(|prefix| starts_with_ci(bytes.as_bytes(), prefix))
        {
            kept.insert(key.clone(), header.clone());
        }
    }
    Value::Array(kept)
}

const AUTH_HEADERS: [&str; 3] = ["Host:", "Authorization:", "Cookie:"];
const CONTENT_HEADERS: [&str; 3] = ["Content-Length:", "Content-Type:", "Transfer-Encoding:"];

/// `strtr($url, ['{' => '%7B', '}' => '%7D'])`.
pub(crate) fn escape_braces(url: &[u8]) -> Vec<u8> {
    let mut escaped = Vec::with_capacity(url.len());
    for &b in url {
        match b {
            b'{' => escaped.extend_from_slice(b"%7B"),
            b'}' => escaped.extend_from_slice(b"%7D"),
            other => escaped.push(other),
        }
    }
    escaped
}

/// `parse_url($url)`, or an empty URL when PHP's gives `false`.
fn parse(url: &[u8]) -> php2rs_compatibility_tools::value::url::Url {
    php2rs_compatibility_tools::value::url::parse_url(url).unwrap_or_default()
}

/// `followRedirects($method, $url, $host, $options, $onRedirect,
/// $useDecoratedMaxRedirects)`: the response of `client`, with the
/// redirects followed by the decorator. `no_auth_cache` is its
/// `$noAuthOptions`.
///
/// # Errors
///
/// What the client's `request()` throws.
#[expect(clippy::too_many_lines, reason = "one PHP method")]
pub fn follow_redirects<C: HttpClientInterface + 'static>(
    client: Arc<C>,
    method: &str,
    prepared: Prepared,
    on_redirect: OnRedirect,
    no_auth_cache: &OnceLock<PhpArray>,
) -> Result<Arc<AsyncResponse>> {
    let Prepared {
        host,
        url,
        mut options,
        use_decorated_max_redirects,
    } = prepared;
    let no_auth_options = no_auth_options(client.as_ref(), no_auth_cache);
    let client = client as Arc<dyn HttpClientInterface>;
    let max_redirects = numeric::int_cast(&get(&options, "max_redirects"));
    if 0 >= max_redirects {
        return AsyncResponse::new(client, method, &url, options, None);
    }

    // the URL already contains the query: it must not be added again to redirect targets
    options.remove(&Key::from("query"));
    options.insert("max_redirects", Value::Int(0));
    let body_offset = body_offset(&options)?;
    if body_offset.is_some() {
        // Some transports can't rewind a stream, so the redirects of requests with a stream body are followed here
        edit_extra(&mut options, |extra| {
            extra.remove(&Key::from("pre_connect_max_redirects"));
        });
    }
    let parsed = parse(&url);
    let headers = get(&options, "headers");
    let mut redirect_headers = RedirectHeaders {
        scheme: parsed.scheme,
        host,
        port: parsed.port,
        with_auth: headers.clone(),
        no_auth: headers,
    };

    if has_normalized_header(&options, &["host", "authorization", "cookie"]) {
        redirect_headers.no_auth = filter_headers(&redirect_headers.no_auth, &AUTH_HEADERS);
    }

    let default_max_redirects: Arc<OnceLock<i64>> = Arc::default();
    if use_decorated_max_redirects {
        // The decorated client tells which limit it sets by default, since it gets "max_redirects: 0"
        let limit = Arc::clone(&default_max_redirects);
        let on_default = Callback::object(move |arguments: &[Value]| {
            let max_redirects = arguments.first().map_or(0, numeric::int_cast);
            limit.get_or_init(|| max_redirects);
            Ok(Value::Null)
        });
        edit_extra(&mut options, |extra| {
            extra.insert("on_default_max_redirects", on_default);
        });
    }

    let state = Arc::new(Mutex::new(State {
        method: method.to_owned(),
        options: options.clone(),
        redirect_headers,
        redirect_count: 0,
    }));

    let passthru: Passthru = Arc::new(move |chunk: Chunk, context: AsyncContext| {
        let state = Arc::clone(&state);
        let on_redirect = Arc::clone(&on_redirect);
        let no_auth_options = no_auth_options.clone();
        let max_redirects = default_max_redirects
            .get()
            .copied()
            .unwrap_or(max_redirects);
        let body: ChunkIter = Box::new(Generator::new(move |co| async move {
            if chunk.get_error().is_some() || chunk.is_timeout()? || !chunk.is_first()? {
                co.yield_(chunk).await;

                return Ok(());
            }

            let status_code = context.get_status_code();
            // Redirects followed by the decorated client are returned as is
            let is_followed =
                0 < numeric::int_cast(&context.get_response().get_info(Some("redirect_count")));
            let redirect_url = match context.get_info(Some("redirect_url")) {
                Value::Null => None,
                url => Some(url.to_php_string().unwrap_or_default().as_bytes().to_vec()),
            };

            let Some(url) = redirect_url.filter(|url| {
                (300..400).contains(&status_code)
                    && 0 < max_redirects
                    && !is_followed
                    && !(url.starts_with(b"http:")
                        && context
                            .get_info(Some("url"))
                            .to_php_string()
                            .is_some_and(|url| url.as_bytes().starts_with(b"https:")))
            }) else {
                context.passthru(None);

                co.yield_(chunk).await;

                return Ok(());
            };

            // Redirect targets are not URI templates
            let url = escape_braces(&url);
            let parsed = parse(&url);
            let host = parsed.host.clone().unwrap_or_default();
            let mut options = state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .options
                .clone();
            on_redirect(&host, &url, &mut options)?;

            let mut guard = state.lock().unwrap_or_else(PoisonError::into_inner);
            let st = &mut *guard;
            st.options = options;

            // Do like curl and browsers: turn POST to GET on 301, 302 and 303
            if 303 == status_code || "POST" == st.method && [301, 302].contains(&status_code) {
                let method = if "HEAD" == st.method { "HEAD" } else { "GET" };
                method.clone_into(&mut st.method);
                st.options.remove(&Key::from("body"));
                st.options.remove(&Key::from("json"));

                if has_normalized_header(
                    &st.options,
                    &["content-length", "content-type", "transfer-encoding"],
                ) {
                    let headers = filter_headers(&get(&st.options, "headers"), &CONTENT_HEADERS);
                    st.options.insert("headers", headers);
                    let headers = &mut st.redirect_headers;
                    headers.no_auth = filter_headers(&headers.no_auth, &CONTENT_HEADERS);
                    headers.with_auth = filter_headers(&headers.with_auth, &CONTENT_HEADERS);
                }
            } else if let Some(offset) = body_offset
                && let Value::Resource(body) = get(&st.options, "body")
            {
                stream::fseek(&body, offset, 0)?;
            } else if !matches!(get(&st.options, "body"), Value::Null | Value::String(_)) {
                return Err(Exception::transport(
                    [
                        b"Cannot follow the redirect to \"".as_slice(),
                        &url,
                        b"\": the request body cannot be read again.",
                    ]
                    .concat(),
                ));
            }

            // Authorization and Cookie headers MUST NOT follow except for the initial scheme, host and port
            let headers = &st.redirect_headers;
            let same_origin = parsed.scheme == headers.scheme
                && headers.host == host
                && headers.port == parsed.port;
            let headers = if same_origin {
                headers.with_auth.clone()
            } else {
                headers.no_auth.clone()
            };
            st.options.insert("headers", headers);

            // Once a redirect is followed here, the next ones are followed here too
            edit_extra(&mut st.options, |extra| {
                extra.insert("pre_connect_max_redirects", Value::Int(0));
                extra.remove(&Key::from("on_default_max_redirects"));
            });

            st.redirect_count += 1;
            let redirect_count = st.redirect_count;
            let method = st.method.clone();
            let options = if same_origin {
                st.options.clone()
            } else {
                without_credentials(&st.options, &no_auth_options)
            };
            drop(guard);

            context.set_info("redirect_count", Value::Int(redirect_count))?;

            context.replace_request(&method, &url, options)?;

            if redirect_count >= max_redirects {
                context.passthru(None);
            }

            Ok(())
        }));
        Ok(Some(body))
    });

    AsyncResponse::new(client, method, &url, options, Some(passthru))
}
