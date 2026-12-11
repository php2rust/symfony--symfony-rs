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

use php_value::stream::{self, Resource};
use php_value::{Key, PhpArray, Value};

use crate::contracts::{HttpClientInterface, Response, ResponseStream};
use crate::exception::{Exception, Result};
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

    fn stream_stat(&mut self) -> Result<PhpArray> {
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
        let size = first("content-length").map_or(-1, |v| php_value::numeric::int_cast(&v));
        let modified = first("last-modified")
            .and_then(|v| v.to_php_string())
            .unwrap_or_default();
        let now = php_value::clock::time();
        let mtime = php_value::dateparse::strtotime(modified.as_bytes(), now)
            .ok()
            .flatten()
            .unwrap_or(0);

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
        Ok(stat)
    }
}
