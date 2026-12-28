//! Port of Symfony\Component\HttpKernel\HttpClientKernel.php: an HTTP
//! kernel that sends each request with an HTTP client.
//!
//! The class is symfony/http-kernel's, but symfony-http-client depends on
//! symfony-http-kernel (its data collector), so it lives here, behind the
//! feature `http-kernel`. PHP's anonymous `ResponseHeaderBag` subclass
//! that keeps the original `Cache-Control` value is
//! [`ResponseHeaderBag::keeping_cache_control`]. Without a client, the
//! kernel makes one with [`HttpClient::create`]; the `LogicException`s for
//! missing components cannot happen here. A generator body
//! (`bodyToIterable()`) is a [`BodyCallback`] that gives its pieces in
//! order. An
//! incremental response (RFC 10036) is a streamed response whose callback
//! reads the client's stream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpClientKernel.php

use std::collections::VecDeque;
use std::sync::{Arc, LazyLock};

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::handle::Handle;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::file_bag;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks, echo};
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::{
    Throwable, ThrowableConversion, register_throwable_conversion,
};
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart, TextPart};

use crate::callback::Callback;
use crate::contracts::{HttpClientInterface, Response as ClientResponse};
use crate::exception::Exception;
use crate::http_client::HttpClient;
use crate::http_client_trait::BodyCallback;

/// `SF_BARE_ITEM`: RFC 9651 bare items (decimal, integer, string, token,
/// byte sequence, boolean, date and display string).
const SF_BARE_ITEM: &str = r#"-?\d{1,12}\.\d{1,3}|-?\d{1,15}|"(?:[\x20\x21\x23-\x5B\x5D-\x7E]|\\["\\])*"|[A-Za-z*][-!#$%&'*+.^_`|~0-9A-Za-z:/]*|:[A-Za-z0-9+/=]*:|\?[01]|@-?\d{1,15}|%"(?:[\x20\x21\x23\x24\x26-\x7E]|%[0-9a-f]{2})*""#;

static INCREMENTAL: LazyLock<Option<Pcre>> = LazyLock::new(|| {
    Pcre::new(
        format!(r"{{^ *\?1(?:; *[a-z*][-a-z0-9_.*]*(?:=(?:{SF_BARE_ITEM}))?)* *$}}D").as_bytes(),
    )
    .ok()
});

/// `isIncremental($values)`: RFC 10036 makes the field a Boolean Item; true
/// is `?1` with optional parameters, and any other value is ignored.
fn is_incremental(values: &[PhpString]) -> bool {
    match values {
        [value] => INCREMENTAL
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(value.as_bytes()).unwrap_or(false)),
        _ => false,
    }
}

/// The `buffer` option's default: buffers all but incremental responses.
fn buffer_unless_incremental() -> Value {
    Callback::object(|arguments| {
        let values = match arguments.first() {
            Some(Value::Array(headers)) => match headers.get(&Key::from("incremental")) {
                Some(Value::Array(values)) => {
                    values.values().filter_map(Value::to_php_string).collect()
                }
                _ => Vec::new(),
            },
            _ => Vec::new(),
        };
        Ok(Value::Bool(!is_incremental(&values)))
    })
}

/// `streamContent($response)`: writes each chunk as it arrives.
fn stream_content(
    client: &dyn HttpClientInterface,
    response: &ClientResponse,
) -> Result<(), Throwable> {
    'stream: loop {
        for item in client.stream(vec![Arc::clone(response)], None) {
            let (_, chunk) = item.map_err(throwable)?;
            if chunk.is_timeout().map_err(throwable)? {
                // stream() stops watching a response after its timeout chunk.
                continue 'stream;
            }
            echo(chunk.get_content().map_err(throwable)?);
        }
        return Ok(());
    }
}

/// `HttpClientKernel`.
pub struct HttpClientKernel {
    client: Arc<dyn HttpClientInterface>,
}

/// The request body as a MIME part: `TextPart` or `FormDataPart`.
enum BodyPart {
    Text(TextPart),
    FormData(MultipartPart),
}

fn throwable(e: impl std::error::Error + Send + Sync + 'static) -> Throwable {
    Arc::new(e)
}

impl HttpClientKernel {
    /// `new HttpClientKernel($client)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws when no client is given.
    pub fn new(client: Option<Arc<dyn HttpClientInterface>>) -> crate::exception::Result<Self> {
        let client = match client {
            Some(client) => client,
            None => Arc::new(HttpClient::create(PhpArray::new(), 6, 50)?),
        };
        register_throwable_conversion(ThrowableConversion {
            to_thrown: |e| {
                e.downcast_ref::<Exception>()
                    .map(|e| e.clone().into_thrown())
            },
            instance_of: |e, class| e.downcast_ref::<Exception>().is_some_and(|e| e.is_a(class)),
            http_status: |_| None,
        });
        Ok(Self { client })
    }

    /// `getBody($request)`.
    fn get_body(request: &mut Request) -> Result<Option<BodyPart>, Throwable> {
        let method = request.get_method().map_err(throwable)?;
        if matches!(method.as_bytes(), b"GET" | b"HEAD") {
            return Ok(None);
        }

        if let ContentValue::String(content) = request.get_content(false).map_err(throwable)?
            && !content.is_empty()
            && content.as_bytes() != b"0"
        {
            let part = TextPart::new(
                content.as_bytes().to_vec(),
                Some("utf-8"),
                "plain",
                Some("8bit"),
            )
            .map_err(throwable)?;
            return Ok(Some(BodyPart::Text(part)));
        }

        let mut fields: Vec<(FormKey, FormValue)> = request
            .request()
            .all()
            .iter()
            .map(|(key, value)| (form_key(key), form_value(value)))
            .collect();
        for (name, file) in request.files().all().iter() {
            let Some(file) = file_bag::uploaded_file(file) else {
                continue;
            };
            let part = DataPart::from_path(
                file.file().get_pathname(),
                Some(file.get_client_original_name().as_bytes()),
                std::str::from_utf8(file.get_client_mime_type().as_bytes()).ok(),
            )
            .map_err(throwable)?;
            let key = form_key(name);
            fields.retain(|(k, _)| *k != key);
            fields.push((key, FormValue::from(part)));
        }

        Ok(Some(BodyPart::FormData(MultipartPart::form_data(fields))))
    }

    /// `getHeaders($request)`.
    fn get_headers(request: &Request) -> PhpArray {
        let mut headers = PhpArray::new();
        for (key, values) in request.headers().all().iter() {
            let list = values
                .iter()
                .map(|value| value.clone().map_or(Value::Null, Value::String));
            headers.insert(key.clone(), Value::Array(PhpArray::list(list)));
        }
        let cookies: Vec<Vec<u8>> = request
            .cookies()
            .all()
            .iter()
            .map(|(name, value)| {
                let mut cookie = name
                    .to_value()
                    .to_php_string()
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec();
                cookie.push(b'=');
                cookie.extend_from_slice(value.to_php_string().unwrap_or_default().as_bytes());
                cookie
            })
            .collect();
        if !cookies.is_empty() {
            headers.insert(
                "cookie",
                Value::String(PhpString::from(cookies.join(&b"; "[..]))),
            );
        }
        headers
    }
}

/// A form field's key.
fn form_key(key: &Key) -> FormKey {
    match key {
        Key::Int(i) => FormKey::from(*i),
        Key::Str(s) => FormKey::from(String::from_utf8_lossy(s.as_bytes()).as_ref()),
    }
}

/// A form field's value: a string, or a nested array of them.
fn form_value(value: &Value) -> FormValue {
    match value {
        Value::Array(array) => FormValue::array(
            array
                .iter()
                .map(|(key, item)| (form_key(key), form_value(item))),
        ),
        other => FormValue::from(
            String::from_utf8_lossy(other.to_php_string().unwrap_or_default().as_bytes())
                .into_owned(),
        ),
    }
}

impl HttpKernelInterface for HttpClientKernel {
    fn handle(
        &self,
        request: &RequestHandle,
        _request_type: i64,
        catch: bool,
    ) -> Result<ResponseHandle, Throwable> {
        let (method, uri, mut headers, part, client_options) = request.with_mut(|request| {
            let headers = Self::get_headers(request);
            let part = Self::get_body(request)?;
            let method = request.get_method().map_err(throwable)?;
            let uri = request.get_uri().map_err(throwable)?;
            let options = request
                .attributes()
                .get("http_client_options", Value::Array(PhpArray::new()));
            Ok::<_, Throwable>((method, uri, headers, part, options))
        })?;

        let body = if let Some(part) = part {
            let (prepared, pieces) = match &part {
                BodyPart::Text(part) => (part.get_prepared_headers(), part.body_to_iterable()),
                BodyPart::FormData(part) => (part.get_prepared_headers(), part.body_to_iterable()),
            };
            for line in prepared.and_then(|h| h.to_array()).map_err(throwable)? {
                let _ = headers.push(Value::String(PhpString::from(line)));
            }
            let mut pieces: VecDeque<Vec<u8>> = pieces.map_err(throwable)?.into();
            BodyCallback::object(move |_| Ok(pieces.pop_front().unwrap_or_default()))
        } else {
            Value::from("")
        };

        // `['headers' => ..., 'body' => ...] + $request->attributes->get('http_client_options', [])`
        let mut options = PhpArray::new();
        options.insert("headers", Value::Array(headers));
        options.insert("body", body);
        if let Value::Array(extra) = client_options {
            for (key, value) in extra.iter() {
                if options.get(key).is_none() {
                    options.insert(key.clone(), value.clone());
                }
            }
        }
        if options.get(&Key::from("buffer")).is_none() {
            options.insert("buffer", buffer_unless_incremental());
        }

        let method = String::from_utf8_lossy(method.as_bytes()).into_owned();
        let response = self
            .client
            .request(&method, uri.as_bytes(), options)
            .map_err(throwable)?;

        let response_headers: Vec<(Vec<u8>, HeaderValues)> = response
            .get_headers(!catch)
            .map_err(throwable)?
            .iter()
            .map(|(name, values)| {
                let name = name
                    .to_value()
                    .to_php_string()
                    .unwrap_or_default()
                    .as_bytes()
                    .to_vec();
                let values = match values {
                    Value::Array(list) => {
                        HeaderValues::Many(list.values().map(Value::to_php_string).collect())
                    }
                    other => HeaderValues::One(other.to_php_string()),
                };
                (name, values)
            })
            .collect();
        let mut headers =
            ResponseHeaderBag::keeping_cache_control(response_headers).map_err(throwable)?;
        headers.remove("X-Body-File");
        headers.remove("X-Body-Eval");
        headers.remove("X-Content-Digest");

        let incremental: Vec<PhpString> = headers
            .all_of("incremental")
            .into_iter()
            .flatten()
            .collect();
        if is_incremental(&incremental) {
            let status = response.get_status_code().map_err(throwable)?;
            let client = Arc::clone(&self.client);
            let callback = Arc::new(move || stream_content(client.as_ref(), &response));
            let response =
                streamed_response::new(CallbackOrChunks::Callback(callback), status, headers)
                    .map_err(throwable)?;
            return Ok(Handle::new(response));
        }

        let content = response.get_content(!catch).map_err(throwable)?;
        let status = response.get_status_code().map_err(throwable)?;
        let response = Response::new(Some(content), status, headers).map_err(throwable)?;
        Ok(Handle::new(response))
    }
}
