//! What the clients of the services share: a request with a token that can
//! be rejected, the errors of the HTTP client as exceptions of the
//! component, and the client that a DSN describes. Upstream has a copy of
//! this code in each bridge.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, clock, numeric};
use symfony_http_client::shared::ConfigurableClient;
use symfony_http_client::{Exception, HttpClient, HttpClientInterface, Response};

use crate::exception::{Result, runtime, runtime_from, text};

const TRANSPORT_EXCEPTION: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\TransportExceptionInterface";
const DECODING_EXCEPTION: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\DecodingExceptionInterface";

/// `$e instanceof TransportExceptionInterface`, for an exception that a
/// token provider throws.
fn is_transport(e: &Thrown) -> bool {
    matches!(
        e.class
            .strip_prefix("Symfony\\Component\\HttpClient\\Exception\\"),
        Some(
            "TransportException"
                | "InvalidArgumentException"
                | "TimeoutException"
                | "ChunkCacheItemNotFoundException"
                | "HarEntryNotFoundException"
        )
    ) || e
        .object
        .as_ref()
        .is_some_and(|object| object.instance_of(TRANSPORT_EXCEPTION))
}

/// The client that a DSN describes.
///
/// `client` is the one of the application: its timeouts, retry policy and
/// certificates stay. Without one, a client with an idle timeout of 5
/// seconds and a maximum duration of 10 seconds is made. The timeouts of
/// the DSN replace those of either client.
///
/// # Errors
///
/// What the HTTP client refuses in the options.
pub fn scoped_client(
    client: Option<&Arc<dyn ConfigurableClient>>,
    base_uri: Option<&[u8]>,
    timeouts: &PhpArray,
) -> Result<Arc<dyn ConfigurableClient>> {
    let client = if let Some(client) = client {
        Arc::clone(client)
    } else {
        let mut options = PhpArray::new();
        options.insert("timeout", Value::Float(5.0));
        options.insert("max_duration", Value::Float(10.0));
        options.insert("max_redirects", Value::Int(0));
        let client = HttpClient::create(options, 6, 50).map_err(Exception::into_thrown)?;
        Arc::new(client) as Arc<dyn ConfigurableClient>
    };
    let mut options = PhpArray::new();
    if let Some(base_uri) = base_uri {
        options.insert("base_uri", Value::string(base_uri));
    }
    options.union(timeouts);
    client
        .with_options_shared(options)
        .map_err(Exception::into_thrown)
}

/// The bearer tokens of a service.
///
/// A provider is expected to cache the token until it expires or is
/// invalidated, and to get a new one by itself.
pub trait TokenProviderInterface: Send + Sync {
    /// `getToken()`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the token cannot be acquired.
    fn get_token(&self) -> Result<PhpString>;

    /// `invalidateToken($token)`: discards the cached token when it is the
    /// one that the service rejected.
    ///
    /// This only drops a cached value: it must not revoke the token at the
    /// service or log it. A provider that caches nothing does nothing.
    fn invalidate_token(&self, token: &[u8]);
}

/// The token that a provider holds until it expires. Its `Debug` output
/// does not show it.
#[derive(Default)]
pub struct CachedToken(Mutex<Option<(PhpString, i64)>>);

impl fmt::Debug for CachedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CachedToken")
    }
}

impl CachedToken {
    fn lock(&self) -> MutexGuard<'_, Option<(PhpString, i64)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The token, unless it is absent or its time is over.
    pub fn get(&self) -> Option<PhpString> {
        self.lock()
            .as_ref()
            .filter(|(_, expires_at)| clock::time() < *expires_at)
            .map(|(token, _)| token.clone())
    }

    /// Keeps `token` until the timestamp `expires_at`.
    pub fn keep(&self, token: PhpString, expires_at: i64) -> PhpString {
        *self.lock() = Some((token.clone(), expires_at));
        token
    }

    /// `invalidateToken($token)`.
    pub fn invalidate(&self, token: &[u8]) {
        let mut cached = self.lock();
        if cached
            .as_ref()
            .is_some_and(|(cached, _)| cached.as_bytes() == token)
        {
            *cached = None;
        }
    }
}

/// `$message (HTTP $status) for "$url".`
pub fn url_error(message: &str, status: i64, response: &Response) -> PhpString {
    let url = response.get_info(Some("url")).to_php_string();
    text(&[
        format!("{message} (HTTP {status}) for \"").as_bytes(),
        url.unwrap_or_default().as_bytes(),
        b"\".",
    ])
}

/// `new RuntimeException('$message (HTTP $status): "$reason".')`, with
/// `unknown error` when the service gave no reason.
pub fn request_failed(message: &str, status: i64, reason: Option<&[u8]>) -> Thrown {
    runtime(text(&[
        format!("{message} (HTTP {status}): \"").as_bytes(),
        reason.unwrap_or(b"unknown error"),
        b"\".",
    ]))
}

/// Sends a request and waits for its status.
///
/// # Errors
///
/// A `RuntimeException` with the message `unreachable` for an error of the
/// transport.
pub fn send(
    client: &dyn HttpClientInterface,
    method: &str,
    url: &[u8],
    mut options: PhpArray,
    unreachable: &str,
) -> Result<(Response, i64)> {
    // a redirect would send the secrets to another host
    options.insert("max_redirects", Value::Int(0));
    client
        .request(method, url, options)
        .and_then(|response| {
            let status = response.get_status_code()?;
            Ok((response, status))
        })
        .map_err(|e| {
            if e.is_a(TRANSPORT_EXCEPTION) {
                runtime_from(unreachable, e.into_thrown())
            } else {
                e.into_thrown()
            }
        })
}

/// `$response->toArray($throw)`: `not_json` starts the message for a body
/// that is not JSON, `unread` the one for a body that did not arrive.
///
/// # Errors
///
/// A `RuntimeException` with one of these messages.
pub fn read(
    (response, status): (&Response, i64),
    throw: bool,
    not_json: &str,
    unread: &str,
) -> Result<PhpArray> {
    response.to_array(throw).map_err(|e| {
        let message = if e.is_a(DECODING_EXCEPTION) {
            not_json
        } else if e.is_a(TRANSPORT_EXCEPTION) {
            unread
        } else {
            return e.into_thrown();
        };
        runtime_from(url_error(message, status, response), e.into_thrown())
    })
}

/// Sends a request with the token of `tokens`. When the service rejects
/// the token, it is invalidated and the request is sent once more with a
/// new one.
///
/// # Errors
///
/// What the provider, `send` and `is_rejected` throw; a `RuntimeException` with the
/// message `unreachable` when the provider has an error of the transport.
pub fn send_with_token(
    tokens: &dyn TokenProviderInterface,
    unreachable: &str,
    send: impl Fn(&[u8]) -> Result<(Response, i64)>,
    is_rejected: impl Fn(&Response, i64) -> Result<bool>,
) -> Result<(Response, i64)> {
    let get_token = || {
        tokens.get_token().map_err(|e| {
            if is_transport(&e) {
                runtime_from(unreachable, e)
            } else {
                e
            }
        })
    };

    let token = get_token()?;
    let (response, status) = send(token.as_bytes())?;
    if !is_rejected(&response, status)? {
        return Ok((response, status));
    }
    tokens.invalidate_token(token.as_bytes());

    let new_token = get_token().inspect_err(|_| response.cancel())?;
    if new_token == token {
        // sending the same token again cannot succeed, and it must not
        // stay cached for the next call
        tokens.invalidate_token(new_token.as_bytes());
        return Ok((response, status));
    }
    response.cancel();
    let (response, status) = send(new_token.as_bytes())?;
    if is_rejected(&response, status)? {
        tokens.invalidate_token(new_token.as_bytes());
    }
    Ok((response, status))
}

/// `$array[$path[0]][$path[1]]… ?? null`.
pub fn at<'a>(array: &'a PhpArray, path: &[&str]) -> Option<&'a Value> {
    let (last, parents) = path.split_last()?;
    let mut array = array;
    for key in parents {
        array = array.get(&Key::from(*key))?.as_array()?;
    }
    array
        .get(&Key::from(*last))
        .filter(|value| !value.is_null())
}

/// `isset($array[$key]) && \is_string($array[$key]) ? $array[$key] : null`.
pub fn string_at<'a>(array: &'a PhpArray, key: &str) -> Option<&'a PhpString> {
    at(array, &[key])?.as_string()
}

/// A token request of `OAuth2`: a form is sent to `url`, and the answer has
/// the token and the seconds until it expires.
#[derive(Debug, Clone, Copy)]
pub struct TokenRequest<'a> {
    /// `Azure AD`, `Google`: the name in the messages.
    pub service: &'a str,
    /// The endpoint.
    pub url: &'a [u8],
}

impl TokenRequest<'_> {
    /// Sends the form and keeps the token of the answer in `cache` until
    /// 60 seconds before it expires, counted from `now`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the endpoint cannot be reached, refuses
    /// the request or gives another answer.
    pub fn send(
        &self,
        client: &dyn HttpClientInterface,
        form: &[(&str, &[u8])],
        cache: &CachedToken,
        now: impl FnOnce() -> i64,
    ) -> Result<PhpString> {
        let service = self.service;
        let body: Vec<Vec<u8>> = form
            .iter()
            .map(|(name, value)| {
                [
                    name.as_bytes(),
                    b"=",
                    &php2rs_compatibility_tools::value::url::urlencode(value),
                ]
                .concat()
            })
            .collect();
        let mut headers = PhpArray::new();
        headers.insert(
            "Content-Type",
            Value::from("application/x-www-form-urlencoded"),
        );
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", Value::string(body.join(&b'&')));

        let (response, status) = send(
            client,
            "POST",
            self.url,
            options,
            &format!("Failed to reach the {service} token endpoint."),
        )?;
        let payload = read(
            (&response, status),
            false,
            &format!("The {service} token endpoint returned a non-JSON response"),
            &format!("Failed to read the {service} token endpoint response"),
        )?;

        let failed = format!("{service} token request failed");
        if status >= 400 {
            let reason = at(&payload, &["error_description"]).or_else(|| at(&payload, &["error"]));
            let reason = reason.and_then(Value::as_string);
            return Err(request_failed(
                &failed,
                status,
                reason.map(PhpString::as_bytes),
            ));
        }
        if status >= 300 {
            return Err(runtime(url_error(&failed, status, &response)));
        }

        let expires_in = match at(&payload, &["expires_in"]) {
            Some(value @ (Value::Int(_) | Value::Float(_))) => Some(numeric::int_cast(value)),
            Some(value @ Value::String(string)) if numeric::is_numeric(string.as_bytes()) => {
                Some(numeric::int_cast(value))
            }
            _ => None,
        };
        let (Some(token), Some(expires_in)) = (string_at(&payload, "access_token"), expires_in)
        else {
            return Err(runtime(format!(
                "{service} returned a malformed token response."
            )));
        };
        let expires_at = now().saturating_add(expires_in).saturating_sub(60);
        Ok(cache.keep(token.clone(), expires_at))
    }
}
