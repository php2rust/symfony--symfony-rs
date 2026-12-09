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

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, Value, numeric};

use crate::contracts::{Chunk, HttpClientInterface};
use crate::exception::Result;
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

/// `parse_url($url)`, or an empty URL when PHP's gives `false`.
fn parse(url: &[u8]) -> php_value::url::Url {
    php_value::url::parse_url(url).unwrap_or_default()
}

/// `followRedirects($method, $url, $host, $options, $onRedirect)`: the
/// response of `client`, with the redirects followed by the decorator.
/// `url` is an already prepared, absolute URL and `host` the host name in
/// it.
///
/// # Errors
///
/// What the client's `request()` throws.
pub fn follow_redirects(
    client: Arc<dyn HttpClientInterface>,
    method: &str,
    url: &[u8],
    host: &[u8],
    mut options: PhpArray,
    on_redirect: OnRedirect,
) -> Result<Arc<AsyncResponse>> {
    let max_redirects = numeric::int_cast(&get(&options, "max_redirects"));
    if 0 >= max_redirects {
        return AsyncResponse::new(client, method, url, options, None);
    }

    options.insert("max_redirects", Value::Int(0));
    let parsed = parse(url);
    let headers = get(&options, "headers");
    let mut redirect_headers = RedirectHeaders {
        scheme: parsed.scheme,
        host: host.to_vec(),
        port: parsed.port,
        with_auth: headers.clone(),
        no_auth: headers,
    };

    if has_normalized_header(&options, &["host", "authorization", "cookie"]) {
        redirect_headers.no_auth = filter_headers(&redirect_headers.no_auth, &AUTH_HEADERS);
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
        let body: ChunkIter = Box::new(Generator::new(move |co| async move {
            if chunk.get_error().is_some() || chunk.is_timeout()? || !chunk.is_first()? {
                co.yield_(chunk).await;

                return Ok(());
            }

            let status_code = context.get_status_code();
            let redirect_url = match context.get_info(Some("redirect_url")) {
                Value::Null => None,
                url => Some(url.to_php_string().unwrap_or_default().as_bytes().to_vec()),
            };

            let Some(url) = redirect_url.filter(|_| (300..400).contains(&status_code)) else {
                context.passthru(None);

                co.yield_(chunk).await;

                return Ok(());
            };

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

            st.redirect_count += 1;
            let redirect_count = st.redirect_count;
            let method = st.method.clone();
            let options = st.options.clone();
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

    AsyncResponse::new(client, method, url, options, Some(passthru))
}
