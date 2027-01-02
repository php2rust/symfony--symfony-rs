//! `Factory\HttpFoundationFactory`: PSR-7 requests and responses to
//! `HttpFoundation` ones.
//!
//! A streamed request's body is the PSR-7 body read into an `HttpFoundation`
//! stream (`HttpFoundation`'s request streams are its own); a streamed
//! response echoes the body in chunks when it is sent, as upstream.
//!
//! Upstream: symfony/psr-http-message-bridge Factory/HttpFoundationFactory.php

use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use php2rs_compatibility_tools::value::url::http_build_query;
use php2rs_compatibility_tools::value::vars::parse_str;
use php2rs_compatibility_tools::value::{Key, PhpArray, PhpString, Value};
use psr_http_message::{
    ResponseInterface, ServerRequestInterface, Stream as PsrStream, UploadedFileEntry,
    UploadedFiles,
};
use symfony_http_foundation::cookie::Cookie;
use symfony_http_foundation::header_bag::{HeaderValues, ResponseHeaderBag};
use symfony_http_foundation::php::Stream;
use symfony_http_foundation::request::{Content, Parameters, Request};
use symfony_http_foundation::response::Response;
use symfony_http_foundation::streamed_response::{self, CallbackOrChunks};

use super::uploaded_file::UploadedFile;
use crate::error::Result;
use crate::http_foundation_factory_interface::HttpFoundationFactoryInterface;

/// `Factory\HttpFoundationFactory`.
#[derive(Clone, Debug)]
pub struct HttpFoundationFactory {
    response_buffer_max_length: i64,
    temporary_path: Option<Arc<PathBuf>>,
}

impl Default for HttpFoundationFactory {
    fn default() -> Self {
        Self::new(16372)
    }
}

impl HttpFoundationFactory {
    /// `new HttpFoundationFactory($responseBufferMaxLength)`.
    pub fn new(response_buffer_max_length: i64) -> Self {
        Self {
            response_buffer_max_length,
            temporary_path: None,
        }
    }

    /// The same factory with `getTemporaryPath()` overridden: files go to
    /// `path`.
    #[must_use]
    pub fn with_temporary_path(mut self, path: PathBuf) -> Self {
        self.temporary_path = Some(Arc::new(path));
        self
    }

    /// `getTemporaryPath()`: `tempnam(sys_get_temp_dir(), 'symfony')`.
    fn get_temporary_path(&self) -> Vec<u8> {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        if let Some(path) = &self.temporary_path {
            return path.to_string_lossy().into_owned().into_bytes();
        }
        let path = env::temp_dir().join(format!(
            "symfony{}{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        // tempnam() creates the file
        let _ = std::fs::write(&path, b"");
        path.to_string_lossy().into_owned().into_bytes()
    }

    /// `createUploadedFile($psrUploadedFile)` (protected upstream, where
    /// the tests call it by reflection).
    ///
    /// # Errors
    ///
    /// What reading and moving the PSR-7 file throw.
    pub fn create_uploaded_file(
        &self,
        psr_uploaded_file: psr_http_message::UploadedFile,
    ) -> Result<symfony_http_foundation::uploaded_file::UploadedFile> {
        UploadedFile::new(psr_uploaded_file, || self.get_temporary_path())
    }

    fn get_files(&self, uploaded_files: UploadedFiles) -> Result<PhpArray> {
        let mut files = PhpArray::new();
        for (key, value) in uploaded_files {
            let value = match value {
                UploadedFileEntry::File(file) => {
                    Value::Object(Arc::new(self.create_uploaded_file(file)?))
                }
                UploadedFileEntry::Nested(nested) => Value::Array(self.get_files(nested)?),
            };
            files.insert(key, value);
        }
        Ok(files)
    }

    /// `createStreamedResponseCallback($body)`.
    fn create_streamed_response_callback(&self, body: PsrStream) -> streamed_response::Callback {
        let length = self.response_buffer_max_length;
        Arc::new(move || {
            if body.is_seekable() {
                let _ = body.rewind();
            }

            if !body.is_readable() {
                match body.to_php_string() {
                    Ok(content) => streamed_response::echo(content),
                    Err(e) => return Err(Arc::new(e)),
                }
                return Ok(());
            }

            while !body.eof() {
                match body.read(length) {
                    Ok(chunk) => streamed_response::echo(chunk),
                    Err(e) => return Err(Arc::new(e)),
                }
            }
            Ok(())
        })
    }
}

/// `(string) $value` of a header value or a URI part.
fn text(bytes: &PhpString) -> Value {
    Value::String(bytes.clone())
}

impl HttpFoundationFactoryInterface for HttpFoundationFactory {
    fn create_request(
        &self,
        psr_request: &dyn ServerRequestInterface,
        streamed: bool,
    ) -> Result<Request> {
        let mut server = PhpArray::new();
        let uri = psr_request.get_uri();

        server.insert("SERVER_NAME", text(&uri.get_host()));
        let port = uri.get_port().filter(|port| *port != 0).unwrap_or_else(|| {
            if uri.get_scheme().as_bytes() == b"https" {
                443
            } else {
                80
            }
        });
        server.insert("SERVER_PORT", Value::Int(port));
        let mut request_uri = uri.get_path().as_bytes().to_vec();
        let mut query_string = uri.get_query().as_bytes().to_vec();

        // PSR-7 doesn't keep the query params in sync with the URI, but the query string must match the query bag;
        // some implementations leave the query params empty, keep the query string of the URI for them
        let query_params = psr_request.get_query_params();
        if !query_params.is_empty() {
            let query = parse_str(&query_string);
            if !identical(&query, &query_params) {
                query_string = http_build_query(&query_params, b"&").unwrap_or_default();
            }
        }

        if !query_string.is_empty() {
            request_uri.push(b'?');
            request_uri.extend_from_slice(&query_string);
        }
        server.insert("REQUEST_URI", Value::String(request_uri.into()));
        server.insert("QUERY_STRING", Value::String(query_string.into()));

        if uri.get_scheme().as_bytes() == b"https" {
            server.insert("HTTPS", Value::from("on"));
        }

        server.insert("REQUEST_METHOD", text(&psr_request.get_method()));
        let mut protocol = b"HTTP/".to_vec();
        protocol.extend_from_slice(psr_request.get_protocol_version().as_bytes());
        server.insert("SERVER_PROTOCOL", Value::String(protocol.into()));

        // array_replace($psrRequest->getServerParams(), $server)
        let mut replaced = psr_request.get_server_params();
        for (key, value) in server.iter() {
            replaced.insert(key.clone(), value.clone());
        }
        let mut server = replaced;

        let mut headers = Vec::new();
        for (name, values) in psr_request.get_headers() {
            // HeaderBag reads "_" as "-": like web servers, ignore these names so that they can't stand in for others,
            // also when the server copied them to the HTTP_* parameters, or to CONTENT_TYPE and CONTENT_LENGTH
            if name.as_bytes().contains(&b'_') {
                let key: Vec<u8> = name
                    .as_bytes()
                    .iter()
                    .map(|&c| {
                        if c == b'-' {
                            b'_'
                        } else {
                            c.to_ascii_uppercase()
                        }
                    })
                    .collect();
                server.remove(&Key::from(PhpString::from(
                    [&b"HTTP_"[..], &key[..]].concat(),
                )));

                if matches!(&key[..], b"CONTENT_TYPE" | b"CONTENT_LENGTH") {
                    server.remove(&Key::from(PhpString::from(key)));
                }
                continue;
            }
            headers.push((name, values));
        }

        let parsed_body = match psr_request.get_parsed_body() {
            Value::Array(body) => body,
            _ => PhpArray::new(),
        };

        let body = psr_request.get_body();
        let content = if streamed {
            let bytes = match body.detach() {
                Some(resource) => php2rs_compatibility_tools::value::stream::stream_get_contents(
                    &resource, None, -1,
                )?
                .map_or_else(Vec::new, |contents| contents.as_bytes().to_vec()),
                None => Vec::new(),
            };
            Content::Resource(Stream::new(bytes))
        } else {
            Content::String(body.to_php_string()?)
        };

        let mut request = Request::new(Parameters {
            query: psr_request.get_query_params(),
            request: parsed_body,
            attributes: psr_request.get_attributes(),
            cookies: psr_request.get_cookie_params(),
            files: self.get_files(psr_request.get_uploaded_files())?,
            server,
            content,
        })?;
        request.headers_mut().add(
            headers
                .into_iter()
                .map(|(name, values)| (name, header_values(values))),
        )?;

        Ok(request)
    }

    fn create_response(
        &self,
        psr_response: &dyn ResponseInterface,
        streamed: bool,
    ) -> Result<Response> {
        let cookies = psr_response.get_header(b"Set-Cookie");
        let headers: Vec<_> = psr_response
            .get_headers()
            .into_iter()
            .filter(|(name, _)| !name.as_bytes().eq_ignore_ascii_case(b"Set-Cookie"))
            .map(|(name, values)| (name, header_values(values)))
            .collect();

        let mut response = if streamed {
            streamed_response::new(
                CallbackOrChunks::Callback(
                    self.create_streamed_response_callback(psr_response.get_body()),
                ),
                psr_response.get_status_code(),
                ResponseHeaderBag::new(headers)?,
            )?
        } else {
            Response::new(
                Some(psr_response.get_body().to_php_string()?),
                psr_response.get_status_code(),
                ResponseHeaderBag::new(headers)?,
            )?
        };

        response.set_protocol_version(psr_response.get_protocol_version());

        for cookie in cookies {
            response
                .headers_mut()
                .set_cookie(Cookie::from_string(cookie.as_bytes(), false)?);
        }

        Ok(response)
    }
}

/// A PSR-7 header's values as `HttpFoundation` takes them.
fn header_values(values: Vec<PhpString>) -> HeaderValues {
    HeaderValues::from(
        values
            .into_iter()
            .map(Some)
            .collect::<symfony_http_foundation::header_bag::Values>(),
    )
}

/// `$a === $b` for arrays: the same pairs, in the same order, with
/// identical values.
fn identical(a: &PhpArray, b: &PhpArray) -> bool {
    a.len() == b.len()
        && a.iter().zip(b.iter()).all(|((ka, va), (kb, vb))| {
            ka == kb
                && match (va, vb) {
                    (Value::Array(x), Value::Array(y)) => identical(x, y),
                    (x, y) => x == y,
                }
        })
}
