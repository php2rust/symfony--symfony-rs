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
//! order. PHP's fallback for Symfony < 8.1 (a `TypeError` from `new
//! Response()`) does not apply.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-kernel HttpClientKernel.php

use std::collections::VecDeque;
use std::sync::Arc;

use php_value::handle::Handle;
use php_value::{Key, PhpArray, PhpString, Value};
use symfony_http_foundation::file_bag;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_stack::RequestHandle;
use symfony_http_foundation::response::Response;
use symfony_http_kernel::controller::ResponseHandle;
use symfony_http_kernel::exception::Throwable;
use symfony_http_kernel::http_kernel::HttpKernelInterface;
use symfony_mime::part::multipart::form_data_part::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart, TextPart};

use crate::contracts::HttpClientInterface;
use crate::http_client::HttpClient;
use crate::http_client_trait::BodyCallback;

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

        let content = response.get_content(!catch).map_err(throwable)?;
        let status = response.get_status_code().map_err(throwable)?;
        let response = Response::new(Some(content), status, headers).map_err(throwable)?;
        Ok(Handle::new(response))
    }
}
