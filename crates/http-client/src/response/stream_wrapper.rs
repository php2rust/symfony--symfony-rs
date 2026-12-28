//! Port of Symfony\Component\HttpClient\Response\StreamWrapper.php: a PHP
//! stream on a response's body.
//!
//! PHP registers the class as a user stream wrapper and `fopen()`s it;
//! php-value has no user wrappers, so [`StreamWrapper::create_resource`]
//! gives a [`UserStream`], which reads the wrapper as PHP's stream layer
//! does (see [`crate::internal::user_stream`]).
//! `stream_get_meta_data($stream)['wrapper_data']` is
//! [`UserStream::wrapper_data`].
//!
//! `bindHandles()` binds the response's `$handle` and `$content` by
//! reference; here the wrapper reads the response's content buffer
//! through a function each time. `$handle` is only for `stream_cast()`
//! (`stream_select()`), which php-value does not have. PHP's
//! `trigger_error(..., E_USER_WARNING)` is kept in [`StreamWrapper::
//! take_warnings`].
//!
//! Upstream: symfony/http-client Response/StreamWrapper.php

use std::fmt;

use php2rs_compatibility_tools::value::stream::{self, Resource};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
use crate::internal::http_date_trait::parse_http_date;
use crate::internal::user_stream::{
    STREAM_OPTION_BLOCKING, STREAM_OPTION_READ_TIMEOUT, UserStream, UserWrapper,
};

/// The stream `toStream()` and `createResource()` give.
pub type ResponseResource = UserStream<StreamWrapper>;

/// `$this->client->stream([$this->response], $timeout)`.
pub type StreamFn = Box<dyn Fn(Option<f64>) -> ResponseStream + Send>;

/// The response's `$content`, read through the binding.
pub type ContentFn = Box<dyn Fn() -> Option<Resource> + Send>;

/// `StreamWrapper`.
#[expect(
    clippy::struct_excessive_bools,
    reason = "upstream's $blocking and $eof properties"
)]
pub struct StreamWrapper {
    stream: StreamFn,
    response: Response,
    /// The bound `$content`, when `bindHandles()` was called.
    bound: Option<ContentFn>,
    /// `$content` as a string: the rest of a chunk longer than a read.
    rest: Option<Vec<u8>>,
    blocking: bool,
    timeout: Option<f64>,
    eof: bool,
    offset: Option<i64>,
    warnings: Vec<String>,
}

impl fmt::Debug for StreamWrapper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Symfony\\Component\\HttpClient\\Response\\StreamWrapper")
    }
}

fn len_i64(len: usize) -> i64 {
    i64::try_from(len).unwrap_or(i64::MAX)
}

impl StreamWrapper {
    /// `StreamWrapper::createResource($response, $client)`.
    ///
    /// # Errors
    ///
    /// PHP's `\InvalidArgumentException` when the response is not
    /// streamable and no client is given; what `toStream()` throws.
    pub fn create_resource(
        response: Response,
        client: Option<std::sync::Arc<dyn HttpClientInterface>>,
    ) -> Result<ResponseResource> {
        if let Some(stream) = std::sync::Arc::clone(&response).to_stream(false) {
            return stream;
        }

        let Some(client) = client else {
            return Err(Exception::other(
                "InvalidArgumentException",
                "Providing a client to \"Symfony\\Component\\HttpClient\\Response\\StreamWrapper()\" is required when the response doesn't have any \"stream()\" method.",
            ));
        };

        let streamed = std::sync::Arc::clone(&response);
        Ok(Self::open(
            response,
            Box::new(move |timeout| client.stream(vec![std::sync::Arc::clone(&streamed)], timeout)),
        ))
    }

    /// `fopen()` with the `symfony` context: `stream_open()` with mode
    /// `r`, `$client` being `stream`.
    pub fn open(response: Response, stream: StreamFn) -> ResponseResource {
        UserStream::new(Self {
            stream,
            response,
            bound: None,
            rest: None,
            blocking: true,
            timeout: None,
            eof: false,
            offset: Some(0),
            warnings: Vec::new(),
        })
    }

    /// `getResponse()`.
    pub fn get_response(&self) -> &Response {
        &self.response
    }

    /// `bindHandles($handle, $content)`.
    pub fn bind_handles(&mut self, content: ContentFn) {
        self.bound = Some(content);
        self.offset = None;
    }

    /// The warnings the wrapper raised since the last call.
    pub fn take_warnings(&mut self) -> Vec<String> {
        std::mem::take(&mut self.warnings)
    }

    /// `is_resource($this->content)`.
    fn content(&self) -> Option<Resource> {
        if self.rest.is_some() {
            return None;
        }
        self.bound
            .as_ref()
            .and_then(|content| content())
            .filter(Resource::is_open)
    }

    /// `catch (ExceptionInterface $e) { trigger_error(...) }`: a PHP
    /// `\Error` goes on.
    fn warn<T>(&mut self, e: Exception, value: T) -> Result<T> {
        if !e.is_a("Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface") {
            return Err(e);
        }
        self.warnings
            .push(String::from_utf8_lossy(e.message().as_bytes()).into_owned());
        Ok(value)
    }

    /// The body of the `foreach` in `stream_read()` for one chunk:
    /// `Some(data)` to return.
    fn read_chunk(
        &mut self,
        chunk: &crate::contracts::Chunk,
        count: usize,
    ) -> Result<Option<Vec<u8>>> {
        self.eof = true;
        self.eof = !chunk.is_timeout()?;

        if !self.eof && !self.blocking {
            return Ok(Some(Vec::new()));
        }

        self.eof = chunk.is_last()?;

        if chunk.is_first()? {
            self.response.get_status_code()?; // ignore 3/4/5xx
        }

        let mut data = chunk.get_content()?.as_bytes().to_vec();
        if data.is_empty() {
            return Ok(None);
        }
        if data.len() > count {
            if self.rest.is_none() {
                self.rest = Some(data[count..].to_vec());
            }
            data.truncate(count);
        }
        self.offset = Some(self.offset.unwrap_or(0) + len_i64(data.len()));
        Ok(Some(data))
    }
}

impl UserWrapper for StreamWrapper {
    fn stream_read(&mut self, count: usize) -> Result<Option<Vec<u8>>> {
        if let Some(content) = self.content() {
            // Empty the internal activity list
            for item in (self.stream)(Some(0.0)) {
                let (_, chunk) = item?;
                let first = chunk
                    .is_timeout()
                    .and_then(|timeout| if timeout { Ok(false) } else { chunk.is_first() })
                    .and_then(|first| {
                        if first {
                            self.response.get_status_code()?; // ignore 3/4/5xx
                        }
                        Ok(())
                    });
                if let Err(e) = first {
                    return self.warn(e, None);
                }
            }

            if 0 != stream::fseek(&content, self.offset.unwrap_or(0), 0)? {
                return Ok(None);
            }

            let data = stream::fread(&content, len_i64(count))?.unwrap_or_default();
            if !data.is_empty() {
                stream::fseek(&content, 0, 2)?;
                self.offset = Some(self.offset.unwrap_or(0) + len_i64(data.len()));

                return Ok(Some(data.as_bytes().to_vec()));
            }
        }

        if let Some(rest) = self.rest.take() {
            let data = if rest.len() <= count {
                rest
            } else {
                self.rest = Some(rest[count..].to_vec());
                rest[..count].to_vec()
            };
            self.offset = Some(self.offset.unwrap_or(0) + len_i64(data.len()));

            return Ok(Some(data));
        }

        let timeout = if self.blocking {
            self.timeout
        } else {
            Some(0.0)
        };
        for item in (self.stream)(timeout) {
            let (_, chunk) = item?;
            match self.read_chunk(&chunk, count) {
                Ok(Some(data)) => return Ok(Some(data)),
                Ok(None) => {}
                Err(e) => return self.warn(e, None),
            }
        }

        Ok(Some(Vec::new()))
    }

    fn stream_eof(&mut self) -> bool {
        self.eof && self.rest.is_none()
    }

    fn stream_tell(&mut self) -> i64 {
        self.offset.unwrap_or(0)
    }

    fn stream_seek(&mut self, offset: i64, whence: i64) -> Result<bool> {
        let mut offset = offset;
        if self
            .bound
            .as_ref()
            .is_none_or(|content| content().is_none())
            && self.rest.is_none()
            && self.offset.is_none()
        {
            self.response.get_status_code()?;
            self.offset = Some(0);
        }

        let Some(content) = self.content() else {
            return Ok(false);
        };
        if 0 != stream::fseek(&content, 0, 2)? {
            return Ok(false);
        }

        let mut size = stream::ftell(&content)?.unwrap_or(0);

        if 1 == whence {
            offset += self.offset.unwrap_or(0);
        }

        if 2 == whence || size < offset {
            for item in (self.stream)(None) {
                let (_, chunk) = item?;
                let step = (|| -> Result<bool> {
                    if chunk.is_first()? {
                        self.response.get_status_code()?; // ignore 3/4/5xx
                    }

                    // Chunks are buffered in $this->content already
                    size += len_i64(chunk.get_content()?.as_bytes().len());

                    Ok(2 != whence && offset <= size)
                })();
                match step {
                    Ok(true) => break,
                    Ok(false) => {}
                    Err(e) => return self.warn(e, false),
                }
            }

            if 2 == whence {
                offset += size;
            }
        }

        if 0 <= offset && offset <= size {
            self.eof = false;
            self.offset = Some(offset);

            return Ok(true);
        }

        Ok(false)
    }

    fn stream_set_option(&mut self, option: i64, arg1: i64, arg2: Option<i64>) -> bool {
        if STREAM_OPTION_BLOCKING == option {
            self.blocking = arg1 != 0;
        } else if STREAM_OPTION_READ_TIMEOUT == option {
            #[expect(
                clippy::cast_precision_loss,
                reason = "PHP's int to float arithmetic: $arg1 + $arg2 / 1e6"
            )]
            let timeout = arg1 as f64 + arg2.unwrap_or(0) as f64 / 1e6;
            self.timeout = Some(timeout);
        } else {
            return false;
        }

        true
    }

    fn stream_stat(&mut self) -> Result<Option<PhpArray>> {
        let headers = match self.response.get_headers(false) {
            Ok(headers) => headers,
            Err(e) => self.warn(e, PhpArray::new())?,
        };
        let first = |name: &str| {
            headers
                .get(&Key::from(name))
                .and_then(Value::as_array)
                .and_then(|values| values.values().next().cloned())
        };
        let isset = |name: &str| headers.get(&Key::from(name)).is_some_and(|v| !v.is_null());
        if isset("content-encoding") || isset("transfer-encoding") {
            return Ok(None);
        }
        let Some(size) = first("content-length") else {
            return Ok(None);
        };
        let size = php2rs_compatibility_tools::value::numeric::int_cast(&size);
        let modified = first("last-modified")
            .and_then(|v| v.to_php_string())
            .unwrap_or_default();
        let mtime = parse_http_date(modified.as_bytes()).unwrap_or(0);

        let mut stat = PhpArray::new();
        for (name, value) in [
            ("dev", 0),
            ("ino", 0),
            ("mode", 33060),
            ("nlink", 0),
            ("uid", 0),
            ("gid", 0),
            ("rdev", 0),
            ("size", size),
            ("atime", 0),
            ("mtime", mtime),
            ("ctime", 0),
            ("blksize", 0),
            ("blocks", 0),
        ] {
            stat.insert(name, Value::Int(value));
        }
        Ok(Some(stat))
    }
}

/// `stream_get_meta_data($stream)['wrapper_data']` of a resource
/// [`StreamWrapper::into_resource`] gives: the wrapper as a PHP object,
/// for `getResponse()`.
#[derive(Clone)]
pub struct StreamWrapperObject(Response);

impl fmt::Debug for StreamWrapperObject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(CLASS)
    }
}

/// `StreamWrapper::class`.
const CLASS: &str = "Symfony\\Component\\HttpClient\\Response\\StreamWrapper";

impl StreamWrapperObject {
    /// `getResponse()`.
    pub fn get_response(&self) -> &Response {
        &self.0
    }
}

impl php2rs_compatibility_tools::value::PhpObject for StreamWrapperObject {
    fn class(&self) -> &str {
        CLASS
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

impl StreamWrapper {
    /// The stream as PHP's resource: `fopen()` of the wrapper's URL
    /// (`Symfony-Component-HttpClient-Response-StreamWrapper://<url>`),
    /// with PHP's meta data for a user wrapper (`tests/data/
    /// plain_fopen.json`, `user_space`). The wrapper's warnings are
    /// raised as the stream functions' own.
    pub fn into_resource(stream: ResponseResource) -> Resource {
        let url = stream
            .wrapper_data()
            .response
            .get_info(Some("url"))
            .to_php_string()
            .map_or_else(Vec::new, |url| url.as_bytes().to_vec());
        let mut uri = CLASS.replace('\\', "-").into_bytes();
        uri.extend_from_slice(b"://");
        uri.extend_from_slice(&url);
        Resource::custom(ResourceStream {
            stream,
            uri: String::from_utf8_lossy(&uri).into_owned(),
        })
    }
}

/// [`StreamWrapper::into_resource`]'s stream.
struct ResourceStream {
    stream: ResponseResource,
    uri: String,
}

impl ResourceStream {
    /// Raises the wrapper's warnings, then gives `result`.
    fn warned<T>(
        &mut self,
        result: Result<T>,
    ) -> std::result::Result<T, php2rs_compatibility_tools::value::Thrown> {
        for warning in self.stream.wrapper_mut().take_warnings() {
            stream::warn_custom(warning);
        }
        result.map_err(Exception::into_thrown)
    }
}

impl stream::CustomStream for ResourceStream {
    fn read(
        &mut self,
        length: usize,
    ) -> std::result::Result<Option<Vec<u8>>, php2rs_compatibility_tools::value::Thrown> {
        let result = self
            .stream
            .fread(length)
            .map(|data| data.map(|d| d.as_bytes().to_vec()));
        self.warned(result)
    }

    fn write(
        &mut self,
        _data: &[u8],
    ) -> std::result::Result<Option<i64>, php2rs_compatibility_tools::value::Thrown> {
        // The wrapper has no stream_write(): PHP's fwrite() fails.
        Ok(Some(0))
    }

    fn eof(&mut self) -> std::result::Result<bool, php2rs_compatibility_tools::value::Thrown> {
        let eof = self.stream.feof();
        self.warned(Ok(eof))
    }

    fn tell(&mut self) -> Option<i64> {
        Some(self.stream.ftell())
    }

    fn seek(
        &mut self,
        offset: i64,
        whence: i64,
    ) -> std::result::Result<i64, php2rs_compatibility_tools::value::Thrown> {
        let result = self.stream.fseek(offset, whence);
        self.warned(result)
    }

    fn contents(
        &mut self,
        length: Option<usize>,
    ) -> std::result::Result<Option<Vec<u8>>, php2rs_compatibility_tools::value::Thrown> {
        let result = match length {
            None => self
                .stream
                .stream_get_contents()
                .map(|data| Some(data.as_bytes().to_vec())),
            Some(length) => {
                let mut out = Vec::new();
                let mut result = Ok(());
                while out.len() < length {
                    match self.stream.fread((length - out.len()).min(8192)) {
                        Ok(Some(data)) if !data.as_bytes().is_empty() => {
                            out.extend_from_slice(data.as_bytes());
                        }
                        Ok(_) => break,
                        Err(e) => {
                            result = Err(e);
                            break;
                        }
                    }
                }
                result.map(|()| Some(out))
            }
        };
        self.warned(result)
    }

    fn meta_data(&mut self) -> PhpArray {
        let mut meta = PhpArray::new();
        meta.insert("timed_out", false.into());
        meta.insert("blocked", true.into());
        meta.insert("eof", false.into());
        meta.insert(
            "wrapper_data",
            Value::new_object(StreamWrapperObject(Response::clone(
                &self.stream.wrapper_data().response,
            ))),
        );
        meta.insert("wrapper_type", "user-space".into());
        meta.insert("stream_type", "user-space".into());
        meta.insert("mode", "r".into());
        meta.insert("unread_bytes", self.stream.unread_bytes().into());
        meta.insert("seekable", true.into());
        meta.insert("uri", self.uri.as_str().into());
        meta
    }

    fn flush(&mut self) -> std::result::Result<bool, php2rs_compatibility_tools::value::Thrown> {
        // The wrapper has no stream_flush(): PHP's fflush() fails.
        Ok(false)
    }

    fn stat(
        &mut self,
    ) -> std::result::Result<Option<PhpArray>, php2rs_compatibility_tools::value::Thrown> {
        let result = self.stream.wrapper_mut().stream_stat();
        let Some(named) = self.warned(result)? else {
            return Ok(None);
        };
        // `fstat()` gives each value by position, then by name.
        let mut stat = PhpArray::new();
        for (i, value) in (0_i64..).zip(named.values()) {
            stat.insert(i, value.clone());
        }
        for (name, value) in named.iter() {
            stat.insert(name.clone(), value.clone());
        }
        Ok(Some(stat))
    }
}
