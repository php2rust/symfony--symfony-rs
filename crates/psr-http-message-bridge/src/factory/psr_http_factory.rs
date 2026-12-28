//! `Factory\PsrHttpFactory`: `HttpFoundation` requests and responses to
//! PSR-7 ones, built with PSR-17 factories.
//!
//! Upstream discovers a PSR-17 factory (php-http/discovery, else
//! nyholm/psr7) for the factories it is not given; here that is nyholm's
//! [`Psr17Factory`]. The server request and response factories are type
//! parameters, as their PSR-17 traits name the type they create.
//!
//! Upstream: symfony/psr-http-message-bridge Factory/PsrHttpFactory.php

use std::fmt;
use std::sync::Arc;

use nyholm_psr7::Psr17Factory;
use php2rs_compatibility_tools::value::json::decode_assoc;
use php2rs_compatibility_tools::value::stream::temp_stream;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use psr_http_factory::{
    ResponseFactoryInterface, ServerRequestFactoryInterface, StreamFactoryInterface,
    UploadedFileFactoryInterface, UriArg,
};
use psr_http_message::{
    HeaderValue, MessageInterface, ServerRequestInterface, Stream as PsrStream, UploadedFileEntry,
    UploadedFiles,
};
use symfony_http_foundation::file_bag::uploaded_file;
use symfony_http_foundation::header_bag::Cookies;
use symfony_http_foundation::php::{OutputCall, UPLOAD_ERR_NO_FILE, with_output};
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::response::{Response, status_text};

use crate::error::Result;
use crate::http_message_factory_interface::HttpMessageFactoryInterface;

/// A shared PSR-17 stream factory.
pub type StreamFactory = Arc<dyn StreamFactoryInterface + Send + Sync>;

/// A shared PSR-17 uploaded file factory.
pub type UploadedFileFactory = Arc<dyn UploadedFileFactoryInterface + Send + Sync>;

/// `Factory\PsrHttpFactory`.
#[derive(Clone)]
#[expect(
    clippy::struct_field_names,
    reason = "the four PSR-17 factories of upstream's constructor"
)]
pub struct PsrHttpFactory<S = Psr17Factory, R = Psr17Factory> {
    server_request_factory: S,
    stream_factory: StreamFactory,
    uploaded_file_factory: UploadedFileFactory,
    response_factory: R,
}

impl fmt::Debug for PsrHttpFactory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PsrHttpFactory").finish_non_exhaustive()
    }
}

impl Default for PsrHttpFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl PsrHttpFactory {
    /// `new PsrHttpFactory()`: every factory is the discovered one.
    pub fn new() -> Self {
        Self::with_factories(
            Psr17Factory,
            Arc::new(Psr17Factory),
            Arc::new(Psr17Factory),
            Psr17Factory,
        )
    }
}

impl<S, R> PsrHttpFactory<S, R>
where
    S: ServerRequestFactoryInterface,
    R: ResponseFactoryInterface,
{
    /// `new PsrHttpFactory($serverRequestFactory, $streamFactory,
    /// $uploadedFileFactory, $responseFactory)`.
    pub fn with_factories(
        server_request_factory: S,
        stream_factory: StreamFactory,
        uploaded_file_factory: UploadedFileFactory,
        response_factory: R,
    ) -> Self {
        Self {
            server_request_factory,
            stream_factory,
            uploaded_file_factory,
            response_factory,
        }
    }

    /// `getFiles($uploadedFiles)`: Symfony uploaded files to PSR-7 ones.
    fn get_files(&self, uploaded_files: &PhpArray) -> Result<UploadedFiles> {
        let mut files = UploadedFiles::new();
        for (key, value) in uploaded_files.iter() {
            let entry = if matches!(value, Value::Null) {
                UploadedFileEntry::File(self.uploaded_file_factory.create_uploaded_file(
                    self.stream_factory.create_stream(b"")?,
                    Some(0),
                    UPLOAD_ERR_NO_FILE,
                    None,
                    None,
                )?)
            } else if let Some(file) = uploaded_file(value) {
                let path = file
                    .get_real_path()
                    .unwrap_or_else(|| file.get_pathname().to_vec());
                let size = file.get_size()?.unwrap_or(0);
                UploadedFileEntry::File(self.uploaded_file_factory.create_uploaded_file(
                    self.stream_factory.create_stream_from_file(&path, b"r")?,
                    Some(size),
                    file.get_error(),
                    Some(file.get_client_original_name().as_bytes()),
                    Some(file.get_client_mime_type().as_bytes()),
                )?)
            } else if let Value::Array(nested) = value {
                UploadedFileEntry::Nested(self.get_files(nested)?)
            } else {
                continue;
            };
            files.push((key.clone(), entry));
        }
        Ok(files)
    }
}

/// `catch (\InvalidArgumentException)`.
fn is_invalid_argument(e: &php2rs_compatibility_tools::value::Thrown) -> bool {
    const CLASS: &str = "InvalidArgumentException";
    e.class == CLASS
        || e.object
            .as_ref()
            .is_some_and(|object| object.instance_of(CLASS))
}

/// The protocol version of `HTTP/<version>`
/// (`{^HTTP/(\d++(?:\.\d++)?)$}D`).
fn http_version(protocol: &[u8]) -> Option<&[u8]> {
    let version = protocol.strip_prefix(b"HTTP/")?;
    let (major, minor) = match version.iter().position(|&c| c == b'.') {
        Some(dot) => (&version[..dot], Some(&version[dot + 1..])),
        None => (version, None),
    };
    let digits = |part: &[u8]| !part.is_empty() && part.iter().all(u8::is_ascii_digit);
    (digits(major) && minor.is_none_or(digits)).then_some(version)
}

/// What `sendContent()` echoes: the output it adds, taken back as an
/// output buffer does.
fn captured_content(response: &mut Response) -> Result<Vec<u8>> {
    let start = with_output(|o| o.calls.len());
    let sent = response.send_content().map(|_| ());
    let calls = with_output(|o| o.calls.split_off(start.min(o.calls.len())));
    if let Err(e) = sent {
        return Err(crate::error::Error::Php(
            php2rs_compatibility_tools::value::Thrown::new("Exception", e.to_string(), 0),
        ));
    }
    let mut content = Vec::new();
    for call in calls {
        if let OutputCall::Echo(bytes) = call {
            content.extend_from_slice(bytes.as_bytes());
        }
    }
    Ok(content)
}

impl<S, R> HttpMessageFactoryInterface for PsrHttpFactory<S, R>
where
    S: ServerRequestFactoryInterface,
    R: ResponseFactoryInterface,
{
    type ServerRequest = S::ServerRequest;
    type Response = R::Response;

    fn create_request(&self, symfony_request: &mut Request) -> Result<S::ServerRequest> {
        // a "#" is part of the query string for PHP, not the start of a fragment
        let query = match symfony_request.server().get("QUERY_STRING", Value::Null) {
            Value::String(query) => query.as_bytes().to_vec(),
            _ => Vec::new(),
        };
        let mut query_string = Vec::with_capacity(query.len());
        for &c in &query {
            if c == b'#' {
                query_string.extend_from_slice(b"%23");
            } else {
                query_string.push(c);
            }
        }
        let mut uri = symfony_request
            .get_scheme_and_http_host()?
            .as_bytes()
            .to_vec();
        uri.extend_from_slice(symfony_request.get_base_url()?.as_bytes());
        uri.extend_from_slice(symfony_request.get_path_info()?.as_bytes());
        if !query_string.is_empty() {
            uri.push(b'?');
            uri.extend_from_slice(&query_string);
        }

        let method = symfony_request.get_method()?;
        let mut request = self.server_request_factory.create_server_request(
            method.as_bytes(),
            UriArg::String(PhpString::from(uri)),
            symfony_request.server().all().clone(),
        )?;

        if let Some(protocol) = symfony_request.get_protocol_version()?
            && let Some(version) = http_version(protocol.as_bytes())
        {
            request = match request.with_protocol_version(version) {
                Ok(with) => with,
                // keep the default version of implementations that reject this one
                Err(e) if is_invalid_argument(&e) => request,
                Err(e) => return Err(e.into()),
            };
        }

        for (name, values) in symfony_request.headers().all().iter() {
            let values: Vec<PhpString> = values
                .iter()
                .cloned()
                .map(Option::unwrap_or_default)
                .collect();
            if let Ok(with) = request.with_header(&name.bytes(), HeaderValue::from(values)) {
                request = with;
            }
            // an invalid header is ignored
        }

        let content = match symfony_request.get_content(false)? {
            ContentValue::String(content) => content,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let body = self
            .stream_factory
            .create_stream_from_resource(temp_stream(content.as_bytes()))?;
        let format = symfony_request.get_content_type_format();

        let parsed_body = if format.as_ref().is_some_and(|f| f.as_bytes() == b"json") {
            match decode_assoc(content.as_bytes(), 512, true) {
                Ok(Value::Array(body)) => Value::Array(body),
                _ => Value::Null,
            }
        } else {
            Value::Array(symfony_request.request().all().clone())
        };

        let mut request = request
            .with_body(body)?
            .with_uploaded_files(self.get_files(symfony_request.files().all())?)?
            .with_cookie_params(symfony_request.cookies().all().clone())
            .with_query_params(symfony_request.query().all().clone())
            .with_parsed_body(parsed_body)?;

        for (key, value) in symfony_request.attributes().all().iter() {
            request = request.with_attribute(&key.bytes(), value.clone());
        }

        Ok(request)
    }

    fn create_response(&self, symfony_response: &mut Response) -> Result<R::Response> {
        let status = symfony_response.get_status_code();
        let response = self
            .response_factory
            .create_response(status, Some(status_text(status).unwrap_or("").as_bytes()))?;

        let binary_path = symfony_response
            .binary_file()
            .map(|binary| binary.get_file().get_pathname().to_vec());
        let stream: PsrStream = match binary_path {
            Some(path) if !symfony_response.headers().has("Content-Range") => {
                self.stream_factory.create_stream_from_file(&path, b"r")?
            }
            binary => {
                let stream = self
                    .stream_factory
                    .create_stream_from_file(b"php://temp", b"wb+")?;
                if symfony_response.stream().is_some() || binary.is_some() {
                    stream.write(&captured_content(symfony_response)?)?;
                } else {
                    let content = symfony_response.get_content().cloned().unwrap_or_default();
                    stream.write(content.as_bytes())?;
                }
                stream
            }
        };

        let mut response = response.with_body(stream)?;

        let mut headers: Vec<(PhpString, Vec<PhpString>)> = symfony_response
            .headers()
            .all()
            .iter()
            .map(|(name, values)| {
                (
                    PhpString::from(name.bytes().to_vec()),
                    values
                        .iter()
                        .cloned()
                        .map(Option::unwrap_or_default)
                        .collect(),
                )
            })
            .collect();
        let cookies = match symfony_response.headers().get_cookies("flat")? {
            Cookies::Flat(cookies) => cookies,
            Cookies::Array(_) => Vec::new(),
        };
        if !cookies.is_empty() {
            headers.push((
                PhpString::from("Set-Cookie"),
                cookies
                    .iter()
                    .map(|cookie| PhpString::from(cookie.to_string()))
                    .collect(),
            ));
        }

        for (name, values) in headers {
            if let Ok(with) = response.with_header(name.as_bytes(), HeaderValue::from(values)) {
                response = with;
            }
            // an invalid header is ignored
        }

        let protocol_version = symfony_response.get_protocol_version().clone();
        Ok(response.with_protocol_version(protocol_version.as_bytes())?)
    }
}
