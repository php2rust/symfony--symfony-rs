//! The PSR-7 fixtures of the tests: plain messages, streams, URIs and
//! uploaded files. A `with*()` method that upstream does not implement
//! throws `BadMethodCallException`; one that cannot return an error in the
//! Rust traits panics with the same message.
//!
//! Upstream: symfony/psr-http-message-bridge Tests/Fixtures/Message.php Tests/Fixtures/Response.php Tests/Fixtures/ServerRequest.php Tests/Fixtures/Stream.php Tests/Fixtures/UploadedFile.php Tests/Fixtures/Uri.php

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php_value::stream::{Resource, temp_stream};
use php_value::url::parse_url;
use php_value::{PhpArray, PhpString, Thrown, Value};
use psr_http_message::{
    HeaderValue, Headers, MessageInterface, RequestInterface, ResponseInterface,
    ServerRequestInterface, Stream as PsrStream, StreamInterface, UploadedFileInterface,
    UploadedFiles, Uri as PsrUri, UriInterface, Whence,
};

const NOT_IMPLEMENTED: &str = "Not implemented.";

fn not_implemented() -> Thrown {
    Thrown::new("BadMethodCallException", NOT_IMPLEMENTED, 0)
}

/// `Fixtures\Message`.
#[derive(Clone)]
pub struct Message {
    version: PhpString,
    headers: Headers,
    body: PsrStream,
}

impl Message {
    pub fn new(version: &str, headers: Vec<(&str, Vec<&str>)>, body: Stream) -> Self {
        Self {
            version: version.into(),
            headers: headers
                .into_iter()
                .map(|(name, values)| {
                    (
                        PhpString::from(name),
                        values.into_iter().map(PhpString::from).collect(),
                    )
                })
                .collect(),
            body: Arc::new(body),
        }
    }

    fn position(&self, name: &[u8]) -> Option<usize> {
        self.headers
            .iter()
            .position(|(key, _)| key.as_bytes() == name)
    }
}

impl MessageInterface for Message {
    fn get_protocol_version(&self) -> PhpString {
        self.version.clone()
    }

    fn with_protocol_version(&self, _version: &[u8]) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_headers(&self) -> Headers {
        self.headers.clone()
    }

    fn has_header(&self, name: &[u8]) -> bool {
        self.position(name).is_some()
    }

    fn get_header(&self, name: &[u8]) -> Vec<PhpString> {
        self.position(name)
            .map_or_else(Vec::new, |i| self.headers[i].1.clone())
    }

    fn get_header_line(&self, name: &[u8]) -> PhpString {
        let values: Vec<_> = self
            .get_header(name)
            .iter()
            .map(|value| value.as_bytes().to_vec())
            .collect();
        PhpString::from(values.join(&b","[..]))
    }

    fn with_header(&self, name: &[u8], value: HeaderValue) -> Result<Self, Thrown> {
        let mut message = self.clone();
        let values = value.into_values();
        match message.position(name) {
            Some(i) => message.headers[i].1 = values,
            None => message.headers.push((PhpString::from(name), values)),
        }
        Ok(message)
    }

    fn with_added_header(&self, _name: &[u8], _value: HeaderValue) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn without_header(&self, name: &[u8]) -> Self {
        let mut message = self.clone();
        message.headers.retain(|(key, _)| key.as_bytes() != name);
        message
    }

    fn get_body(&self) -> PsrStream {
        Arc::clone(&self.body)
    }

    fn with_body(&self, _body: PsrStream) -> Result<Self, Thrown> {
        Err(not_implemented())
    }
}

/// Implements `MessageInterface` for a fixture by its `message` field.
macro_rules! message_of {
    ($fixture:ty) => {
        impl MessageInterface for $fixture {
            fn get_protocol_version(&self) -> PhpString {
                self.message.get_protocol_version()
            }

            fn with_protocol_version(&self, version: &[u8]) -> Result<Self, Thrown> {
                Ok(Self {
                    message: self.message.with_protocol_version(version)?,
                    ..self.clone()
                })
            }

            fn get_headers(&self) -> Headers {
                self.message.get_headers()
            }

            fn has_header(&self, name: &[u8]) -> bool {
                self.message.has_header(name)
            }

            fn get_header(&self, name: &[u8]) -> Vec<PhpString> {
                self.message.get_header(name)
            }

            fn get_header_line(&self, name: &[u8]) -> PhpString {
                self.message.get_header_line(name)
            }

            fn with_header(&self, name: &[u8], value: HeaderValue) -> Result<Self, Thrown> {
                Ok(Self {
                    message: self.message.with_header(name, value)?,
                    ..self.clone()
                })
            }

            fn with_added_header(&self, name: &[u8], value: HeaderValue) -> Result<Self, Thrown> {
                Ok(Self {
                    message: self.message.with_added_header(name, value)?,
                    ..self.clone()
                })
            }

            fn without_header(&self, name: &[u8]) -> Self {
                Self {
                    message: self.message.without_header(name),
                    ..self.clone()
                }
            }

            fn get_body(&self) -> PsrStream {
                self.message.get_body()
            }

            fn with_body(&self, body: PsrStream) -> Result<Self, Thrown> {
                Ok(Self {
                    message: self.message.with_body(body)?,
                    ..self.clone()
                })
            }
        }
    };
}

/// `Fixtures\Response`.
#[derive(Clone)]
pub struct Response {
    message: Message,
    status_code: i64,
}

impl Response {
    pub fn new(
        version: &str,
        headers: Vec<(&str, Vec<&str>)>,
        body: Stream,
        status_code: i64,
    ) -> Self {
        Self {
            message: Message::new(version, headers, body),
            status_code,
        }
    }
}

message_of!(Response);

impl Default for Response {
    fn default() -> Self {
        Self::new("1.1", vec![], Stream::default(), 200)
    }
}

impl ResponseInterface for Response {
    fn get_status_code(&self) -> i64 {
        self.status_code
    }

    fn with_status(&self, _code: i64, _reason_phrase: &[u8]) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_reason_phrase(&self) -> PhpString {
        panic!("{NOT_IMPLEMENTED}")
    }
}

/// `Fixtures\ServerRequest`, built field by field from
/// [`ServerRequest::new`].
#[derive(Clone)]
pub struct ServerRequest {
    message: Message,
    pub request_target: PhpString,
    pub method: PhpString,
    pub uri: PsrUri,
    pub server: PhpArray,
    pub cookies: PhpArray,
    pub query: PhpArray,
    pub uploaded_files: UploadedFiles,
    pub data: Value,
    pub attributes: PhpArray,
}

impl ServerRequest {
    /// `new ServerRequest($version, $headers, $body, $requestTarget,
    /// $method, $uri)` with the other arguments at their defaults; set
    /// them on the result.
    pub fn new(
        version: &str,
        headers: Vec<(&str, Vec<&str>)>,
        body: Stream,
        request_target: &str,
        method: &str,
        uri: PsrUri,
    ) -> Self {
        Self {
            message: Message::new(version, headers, body),
            request_target: request_target.into(),
            method: method.into(),
            uri,
            server: PhpArray::new(),
            cookies: PhpArray::new(),
            query: PhpArray::new(),
            uploaded_files: UploadedFiles::new(),
            data: Value::Null,
            attributes: PhpArray::new(),
        }
    }
}

message_of!(ServerRequest);

impl RequestInterface for ServerRequest {
    fn get_request_target(&self) -> PhpString {
        self.request_target.clone()
    }

    fn with_request_target(&self, _request_target: &[u8]) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_method(&self) -> PhpString {
        self.method.clone()
    }

    fn with_method(&self, _method: &[u8]) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_uri(&self) -> PsrUri {
        Arc::clone(&self.uri)
    }

    fn with_uri(&self, _uri: PsrUri, _preserve_host: bool) -> Result<Self, Thrown> {
        Err(not_implemented())
    }
}

impl ServerRequestInterface for ServerRequest {
    fn get_server_params(&self) -> PhpArray {
        self.server.clone()
    }

    fn get_cookie_params(&self) -> PhpArray {
        self.cookies.clone()
    }

    fn with_cookie_params(&self, _cookies: PhpArray) -> Self {
        panic!("{NOT_IMPLEMENTED}")
    }

    fn get_query_params(&self) -> PhpArray {
        self.query.clone()
    }

    fn with_query_params(&self, _query: PhpArray) -> Self {
        panic!("{NOT_IMPLEMENTED}")
    }

    fn get_uploaded_files(&self) -> UploadedFiles {
        self.uploaded_files.clone()
    }

    fn with_uploaded_files(&self, _uploaded_files: UploadedFiles) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_parsed_body(&self) -> Value {
        self.data.clone()
    }

    fn with_parsed_body(&self, _data: Value) -> Result<Self, Thrown> {
        Err(not_implemented())
    }

    fn get_attributes(&self) -> PhpArray {
        self.attributes.clone()
    }

    fn get_attribute(&self, name: &[u8], default: Value) -> Value {
        self.attributes
            .get(&php_value::Key::from(PhpString::from(name)))
            .cloned()
            .unwrap_or(default)
    }

    fn with_attribute(&self, _name: &[u8], _value: Value) -> Self {
        panic!("{NOT_IMPLEMENTED}")
    }

    fn without_attribute(&self, _name: &[u8]) -> Self {
        panic!("{NOT_IMPLEMENTED}")
    }
}

/// `Fixtures\Stream`.
pub struct Stream {
    string_content: PhpString,
    eof: AtomicBool,
    /// What `__toString()` and `rewind()` throw, if they do.
    error: Option<Thrown>,
}

impl Stream {
    pub fn new(string_content: &str) -> Self {
        Self {
            string_content: string_content.into(),
            eof: AtomicBool::new(true),
            error: None,
        }
    }

    /// A stream whose `__toString()` and `rewind()` throw `error`.
    pub fn failing(error: Thrown) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }
}

impl Default for Stream {
    fn default() -> Self {
        Self::new("")
    }
}

impl StreamInterface for Stream {
    fn to_php_string(&self) -> Result<PhpString, Thrown> {
        self.error
            .clone()
            .map_or_else(|| Ok(self.string_content.clone()), Err)
    }

    fn close(&self) -> Result<(), Thrown> {
        Ok(())
    }

    /// `fopen('data://text/plain,'.$content, 'r')`.
    fn detach(&self) -> Option<Resource> {
        Some(temp_stream(self.string_content.as_bytes()))
    }

    fn get_size(&self) -> Result<Option<i64>, Thrown> {
        Ok(None)
    }

    fn tell(&self) -> Result<i64, Thrown> {
        Ok(0)
    }

    fn eof(&self) -> bool {
        self.eof.load(Ordering::Relaxed)
    }

    fn is_seekable(&self) -> bool {
        true
    }

    fn seek(&self, _offset: i64, _whence: Whence) -> Result<(), Thrown> {
        Ok(())
    }

    fn rewind(&self) -> Result<(), Thrown> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        self.eof.store(false, Ordering::Relaxed);
        Ok(())
    }

    fn is_writable(&self) -> bool {
        false
    }

    fn write(&self, string: &[u8]) -> Result<i64, Thrown> {
        Ok(i64::try_from(string.len()).unwrap_or(i64::MAX))
    }

    fn is_readable(&self) -> bool {
        true
    }

    fn read(&self, _length: i64) -> Result<PhpString, Thrown> {
        self.eof.store(true, Ordering::Relaxed);
        Ok(self.string_content.clone())
    }

    fn get_contents(&self) -> Result<PhpString, Thrown> {
        Ok(self.string_content.clone())
    }

    fn get_metadata(&self, _key: Option<&[u8]>) -> Value {
        Value::Null
    }
}

/// `Fixtures\UploadedFile`.
pub struct UploadedFile {
    file_path: Vec<u8>,
    size: Option<i64>,
    error: i64,
    client_file_name: Option<PhpString>,
    client_media_type: Option<PhpString>,
}

impl UploadedFile {
    pub fn new(
        file_path: Vec<u8>,
        size: Option<i64>,
        error: i64,
        client_file_name: &str,
        client_media_type: &str,
    ) -> Self {
        Self {
            file_path,
            size,
            error,
            client_file_name: Some(client_file_name.into()),
            client_media_type: Some(client_media_type.into()),
        }
    }

    fn path(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }
}

impl UploadedFileInterface for UploadedFile {
    fn get_stream(&self) -> Result<PsrStream, Thrown> {
        let content = fs::read(Self::path(&self.file_path)).unwrap_or_default();
        Ok(Arc::new(Stream::new(&String::from_utf8_lossy(&content))))
    }

    fn move_to(&self, target_path: &[u8]) -> Result<(), Thrown> {
        // rename() only warns when it fails
        let _ = fs::rename(Self::path(&self.file_path), Self::path(target_path));
        Ok(())
    }

    fn get_size(&self) -> Option<i64> {
        self.size
    }

    fn get_error(&self) -> i64 {
        self.error
    }

    fn get_client_filename(&self) -> Option<PhpString> {
        self.client_file_name.clone()
    }

    fn get_client_media_type(&self) -> Option<PhpString> {
        self.client_media_type.clone()
    }
}

/// `Fixtures\Uri`: the parts of `parse_url($uriString)`.
pub struct Uri {
    string: PhpString,
    scheme: PhpString,
    user_info: PhpString,
    host: PhpString,
    port: Option<i64>,
    path: PhpString,
    query: PhpString,
    fragment: PhpString,
}

impl Uri {
    pub fn new(string: &str) -> Self {
        let parts = parse_url(string.as_bytes()).unwrap_or_default();
        let part = |part: Option<Vec<u8>>| PhpString::from(part.unwrap_or_default());
        Self {
            string: string.into(),
            scheme: part(parts.scheme),
            user_info: part(parts.user),
            host: part(parts.host),
            port: parts.port,
            path: part(parts.path),
            query: part(parts.query),
            fragment: part(parts.fragment),
        }
    }

    /// The URI as the `UriInterface` object of a request.
    pub fn shared(string: &str) -> PsrUri {
        Arc::new(Self::new(string))
    }
}

impl UriInterface for Uri {
    fn get_scheme(&self) -> PhpString {
        self.scheme.clone()
    }

    fn get_authority(&self) -> PhpString {
        if self.host.as_bytes().is_empty() {
            return PhpString::from("");
        }
        let mut authority = Vec::new();
        if !self.user_info.as_bytes().is_empty() {
            authority.extend_from_slice(self.user_info.as_bytes());
            authority.push(b'@');
        }
        authority.extend_from_slice(self.host.as_bytes());
        authority.push(b':');
        if let Some(port) = self.port {
            authority.extend_from_slice(port.to_string().as_bytes());
        }
        PhpString::from(authority)
    }

    fn get_user_info(&self) -> PhpString {
        self.user_info.clone()
    }

    fn get_host(&self) -> PhpString {
        self.host.clone()
    }

    fn get_port(&self) -> Option<i64> {
        self.port
    }

    fn get_path(&self) -> PhpString {
        self.path.clone()
    }

    fn get_query(&self) -> PhpString {
        self.query.clone()
    }

    fn get_fragment(&self) -> PhpString {
        self.fragment.clone()
    }

    fn with_scheme(&self, _scheme: &[u8]) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_user_info(&self, _user: &[u8], _password: Option<&[u8]>) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_host(&self, _host: &[u8]) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_port(&self, _port: Option<i64>) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_path(&self, _path: &[u8]) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_query(&self, _query: &[u8]) -> Result<PsrUri, Thrown> {
        Err(not_implemented())
    }

    fn with_fragment(&self, _fragment: &[u8]) -> PsrUri {
        panic!("{NOT_IMPLEMENTED}")
    }

    fn to_php_string(&self) -> PhpString {
        self.string.clone()
    }
}

impl symfony_psr_http_message_bridge::MessageClass for ServerRequest {
    const CLASS: &'static str = "Symfony\\Bridge\\PsrHttpMessage\\Tests\\Fixtures\\ServerRequest";
}

impl symfony_psr_http_message_bridge::MessageClass for Response {
    const CLASS: &'static str = "Symfony\\Bridge\\PsrHttpMessage\\Tests\\Fixtures\\Response";
}
