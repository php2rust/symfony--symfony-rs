//! Port of Symfony\Component\BrowserKit\HttpBrowser.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit HttpBrowser.php
//!
//! `HttpBrowser` is the [`Client`] of an [`AbstractBrowser`]:
//! [`HttpBrowser::browser()`] is `new HttpBrowser($client, $history,
//! $cookieJar)`. The checks for missing components (`class_exists()`) have
//! no counterpart: the HTTP client and the Mime component are always
//! linked. A multipart body, a PHP generator upstream, is a
//! [`BodyCallback`] that gives the parts' pieces one by one, the way
//! symfony-http-client takes a streamed body.

use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Thrown, Value, php_array};
use symfony_browser_kit::php::array_merge;
use symfony_browser_kit::{AbstractBrowser, Client, CookieJar, Error, History, Request, Response};
use symfony_http_client::http_client_trait::BodyCallback;
use symfony_http_client::{HttpClient, HttpClientInterface, NativeHttpClient};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_mime::part::multipart::{FormKey, FormValue};
use symfony_mime::part::{DataPart, MultipartPart, TextPart};

/// `HttpBrowser`: sends each request through an HTTP client.
#[derive(Debug)]
pub struct HttpBrowser<H> {
    client: H,
    is_cross_origin_redirect: bool,
}

impl<H: HttpClientInterface> HttpBrowser<H> {
    /// `new HttpBrowser($client)`, as a client.
    pub const fn new(client: H) -> Self {
        Self {
            client,
            is_cross_origin_redirect: false,
        }
    }

    /// `new HttpBrowser($client, $history, $cookieJar)`.
    pub fn browser(
        client: H,
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> AbstractBrowser<Self> {
        AbstractBrowser::new(Self::new(client), &PhpArray::new(), history, cookie_jar)
    }

    /// The HTTP client.
    pub const fn http_client(&self) -> &H {
        &self.client
    }

    /// `getHeaders($request)`: the `HTTP_*` and `CONTENT_*` server
    /// parameters as header names, and the cookies of the jar for the URI.
    /// A redirect to another origin drops the credentials.
    pub fn get_headers(&self, request: &Request, cookie_jar: &mut CookieJar) -> PhpArray {
        let mut headers = PhpArray::new();
        for (key, value) in request.get_server().iter() {
            let key = key.bytes().to_ascii_lowercase();
            let key: Vec<u8> = key
                .iter()
                .map(|&b| if b == b'_' { b'-' } else { b })
                .collect();
            if let Some(name) = key.strip_prefix(b"http-") {
                headers.insert(Key::from_bytes(name), value.clone());
            } else if matches!(
                key.as_slice(),
                b"content-length" | b"content-md5" | b"content-type"
            ) {
                // CONTENT_* are not prefixed with HTTP_
                headers.insert(Key::from_bytes(&key), value.clone());
            }
        }
        if self.is_cross_origin_redirect {
            headers.remove(&Key::from("authorization"));
            headers.remove(&Key::from("cookie"));
        }
        let mut cookies: Vec<Vec<u8>> = Vec::new();
        for (name, value) in cookie_jar.all_raw_values(request.get_uri()).iter() {
            let mut cookie = name.bytes().to_vec();
            cookie.push(b'=');
            cookie.extend_from_slice(&string_of(value));
            cookies.push(cookie);
        }
        if !cookies.is_empty() {
            headers.insert("cookie", Value::String(cookies.join(&b"; "[..]).into()));
        }
        headers
    }

    /// `getBodyAndExtraHeaders($request, $headers)`: `[$body, $headers]`.
    fn get_body_and_extra_headers(
        request: &Request,
        headers: &PhpArray,
    ) -> Result<(Value, PhpArray), Error> {
        let has_content_type = headers.contains_key(&Key::from("content-type"))
            && !matches!(headers.get(&Key::from("content-type")), Some(Value::Null));
        if matches!(request.get_method(), "GET" | "HEAD") && !has_content_type {
            return Ok((Value::from(""), PhpArray::new()));
        }

        if let Some(content) = request.get_content() {
            if has_content_type {
                return Ok((Value::String(content.clone()), PhpArray::new()));
            }

            let part = TextPart::new(
                content.as_bytes().to_vec(),
                Some("utf-8"),
                "plain",
                Some("8bit"),
            )
            .map_err(|e| mime_error(&e))?;

            return Ok((
                Value::String(part.body_to_string().map_err(|e| mime_error(&e))?.into()),
                header_list(
                    part.get_prepared_headers()
                        .map_err(|e| mime_error(&e))?
                        .to_array()
                        .map_err(|e| mime_error(&e))?,
                ),
            ));
        }

        let fields = request.get_parameters();

        let uploaded_files = get_uploaded_files(request.get_files())?;
        if !uploaded_files.is_empty() {
            let fields = array_replace_recursive(form_fields(fields), uploaded_files);
            let part = MultipartPart::form_data(fields);
            let pieces = part.body_to_iterable().map_err(|e| mime_error(&e))?;
            let mut lines = part
                .get_prepared_headers()
                .map_err(|e| mime_error(&e))?
                .to_array()
                .map_err(|e| mime_error(&e))?;
            let length: usize = pieces.iter().map(Vec::len).sum();
            lines.push(format!("Content-Length: {length}").into_bytes());
            let headers = header_list(lines);
            // The client reads until an empty piece: the empty ones go.
            let mut pieces = pieces.into_iter().filter(|piece| !piece.is_empty());
            let body = BodyCallback::object(move |_| Ok(pieces.next().unwrap_or_default()));

            return Ok((body, headers));
        }

        if fields.is_empty() {
            return Ok((Value::from(""), PhpArray::new()));
        }

        let fields = cast_objects(fields);
        let body = php2rs_compatibility_tools::value::url::http_build_query(&fields, b"&")
            .unwrap_or_default();

        Ok((
            Value::String(body.into()),
            PhpArray::from_iter([(
                Key::from("Content-Type"),
                Value::from("application/x-www-form-urlencoded"),
            )]),
        ))
    }

    /// `doRequest($request)` with the browser's cookie jar.
    fn send(&self, request: &Request, cookie_jar: &mut CookieJar) -> Result<Response, Error> {
        let headers = self.get_headers(request, cookie_jar);
        let (body, extra_headers) = Self::get_body_and_extra_headers(request, &headers)?;

        let mut options = PhpArray::new();
        options.insert(
            "headers",
            Value::Array(array_merge(&headers, &extra_headers)),
        );
        options.insert("body", body);
        options.insert("max_redirects", Value::Int(0));

        if self.is_cross_origin_redirect {
            // The client drops its default credentials on such redirects when it follows them itself
            options.insert(
                "extra",
                Value::from(php_array!["skip_default_credentials" => true]),
            );
        }

        // The URLs of links, forms and redirects are not URI templates
        let uri = request.get_uri().replace('{', "%7B").replace('}', "%7D");
        let response = self
            .client
            .request(request.get_method(), uri.as_bytes(), options)
            .map_err(|e| http_error(&e))?;

        Ok(Response::new(
            response.get_content(false).map_err(|e| http_error(&e))?,
            response.get_status_code().map_err(|e| http_error(&e))?,
            response.get_headers(false).map_err(|e| http_error(&e))?,
        ))
    }
}

impl HttpBrowser<NativeHttpClient> {
    /// `new HttpBrowser(null, $history, $cookieJar)`: requests go through
    /// `HttpClient::create()`.
    ///
    /// # Errors
    ///
    /// What the client's constructor throws.
    pub fn with_default_client(
        history: Option<History>,
        cookie_jar: Option<CookieJar>,
    ) -> Result<AbstractBrowser<Self>, Error> {
        let client = HttpClient::create(PhpArray::new(), 6, 50).map_err(|e| http_error(&e))?;
        Ok(Self::browser(client, history, cookie_jar))
    }
}

impl<H: HttpClientInterface> Client for HttpBrowser<H> {
    type Request = Request;
    type Response = Response;

    /// `doRequest($request)` outside a browser: no cookies are sent.
    fn do_request(&mut self, request: &Request) -> Result<Response, Error> {
        self.send(request, &mut CookieJar::new())
    }

    fn do_request_with_cookie_jar(
        &mut self,
        request: &Request,
        cookie_jar: &mut CookieJar,
    ) -> Result<Response, Error> {
        self.send(request, cookie_jar)
    }

    fn set_cross_origin_redirect(&mut self, is_cross_origin_redirect: bool) {
        self.is_cross_origin_redirect = is_cross_origin_redirect;
    }

    fn filter_request(&mut self, request: &Request) -> Result<Request, Error> {
        Ok(request.clone())
    }

    fn filter_response(&mut self, response: &Response) -> Result<Response, Error> {
        Ok(response.clone())
    }
}

/// `getUploadedFiles($files)`: each `UploadedFile` or file with a
/// `tmp_name` as a `DataPart`, in the same hierarchy.
fn get_uploaded_files(files: &PhpArray) -> Result<Vec<(FormKey, FormValue)>, Error> {
    let mut uploaded_files = Vec::new();
    for (name, file) in files.iter() {
        let key = form_key(name);
        if let Some(file) = uploaded_file(file) {
            let path = file.file().get_pathname();
            let part = if path.is_empty() {
                DataPart::new("", Some(b""), None, None)
            } else {
                DataPart::from_path(
                    path,
                    Some(file.get_client_original_name().as_bytes()),
                    Some(&String::from_utf8_lossy(
                        file.get_client_mime_type().as_bytes(),
                    )),
                )
            }
            .map_err(|e| mime_error(&e))?;
            uploaded_files.push((key, part.into()));
            continue;
        }
        let Value::Array(file) = file else {
            continue;
        };
        let tmp_name = file
            .get(&Key::from("tmp_name"))
            .filter(|v| !matches!(v, Value::Null));
        let Some(tmp_name) = tmp_name else {
            uploaded_files.push((key, FormValue::Array(get_uploaded_files(file)?)));
            continue;
        };

        let tmp_name = string_of(tmp_name);
        if tmp_name.is_empty() {
            let part = DataPart::new("", Some(b""), None, None).map_err(|e| mime_error(&e))?;
            uploaded_files.push((key, part.into()));
            continue;
        }

        let file_name = file
            .get(&Key::from("name"))
            .filter(|v| !matches!(v, Value::Null))
            .map(string_of);
        let part = DataPart::from_path(&tmp_name, file_name.as_deref(), None)
            .map_err(|e| mime_error(&e))?;
        uploaded_files.push((key, part.into()));
    }
    Ok(uploaded_files)
}

/// `array_replace_recursive($fields, $uploadedFiles)`.
fn array_replace_recursive(
    mut entries: Vec<(FormKey, FormValue)>,
    replacements: Vec<(FormKey, FormValue)>,
) -> Vec<(FormKey, FormValue)> {
    for (key, replacement) in replacements {
        match entries.iter_mut().find(|(k, _)| *k == key) {
            Some((_, current)) => {
                let merged = match (
                    std::mem::replace(current, FormValue::Array(Vec::new())),
                    replacement,
                ) {
                    (FormValue::Array(current), FormValue::Array(replacement)) => {
                        FormValue::Array(array_replace_recursive(current, replacement))
                    }
                    (_, replacement) => replacement,
                };
                *current = merged;
            }
            None => entries.push((key, replacement)),
        }
    }
    entries
}

/// The request parameters as form fields.
fn form_fields(fields: &PhpArray) -> Vec<(FormKey, FormValue)> {
    fields
        .iter()
        .map(|(k, v)| (form_key(k), form_value(v)))
        .collect()
}

/// A request parameter as a form field.
fn form_value(value: &Value) -> FormValue {
    match value {
        Value::Array(array) => FormValue::Array(form_fields(array)),
        other => FormValue::String(string_of(other)),
    }
}

fn form_key(key: &Key) -> FormKey {
    match key {
        Key::Int(i) => FormKey::Int(*i),
        Key::Str(s) => FormKey::String(s.as_bytes().to_vec()),
    }
}

/// The `array_walk_recursive()` caster: an object becomes its properties
/// (cast in turn), its string form when it has none and is `Stringable`,
/// else an empty array.
fn cast_objects(fields: &PhpArray) -> PhpArray {
    fields
        .iter()
        .map(|(key, value)| (key.clone(), cast_object(value)))
        .collect()
}

fn cast_object(value: &Value) -> Value {
    match value {
        Value::Array(array) => Value::Array(cast_objects(array)),
        Value::Object(object) => {
            let vars = object.properties();
            if !vars.is_empty() {
                Value::Array(cast_objects(&vars))
            } else if let Some(string) = object.to_php_string() {
                Value::String(string)
            } else {
                Value::Array(PhpArray::new())
            }
        }
        other => other.clone(),
    }
}

/// `$headers->toArray()` as a PHP list.
fn header_list(lines: Vec<Vec<u8>>) -> PhpArray {
    (0..)
        .zip(lines)
        .map(|(i, line): (i64, _)| (Key::Int(i), Value::String(line.into())))
        .collect()
}

/// `(string) $value` for the scalars a request holds.
fn string_of(value: &Value) -> Vec<u8> {
    value
        .to_php_string()
        .map_or_default(|s: PhpString| s.as_bytes().to_vec())
}

fn http_error(e: &symfony_http_client::Exception) -> Error {
    Error::Thrown(Thrown::new(e.class(), e.message().clone(), e.code()))
}

fn mime_error(e: &symfony_mime::Error) -> Error {
    Error::Thrown(Thrown::new(e.class_name(), e.message(), 0))
}
