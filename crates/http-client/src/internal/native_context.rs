//! The stream context of a `NativeHttpClient` request and the stream that
//! `fopen()` opens with it, on compatibility-tools' `http://` wrapper
//! (`php2rust-http-stream`).
//!
//! PHP reads and changes the options with `stream_context_get_options()`
//! and `stream_context_set_option()`; here they are the fields of
//! [`NativeContext`], which makes the context when it opens the URL.
//!
//! Upstream: none

use std::sync::{Arc, Mutex, PoisonError};

use php_value::error_handler::{self, E_ALL, ErrorLevel};
use php_value::stream::{self, Resource, StreamError};
use php_value::{Key, PhpArray, Thrown, Value};
use php2rust_http_stream::{Notifier, NotifyCode, fopen};

use crate::exception::{Exception, Result};

/// The events `NativeHttpClient` listens to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notification {
    /// `STREAM_NOTIFY_CONNECT`.
    Connect,
    /// `STREAM_NOTIFY_PROGRESS`.
    Progress {
        /// `$dlNow`.
        dl_now: i64,
        /// `$dlSize`.
        dl_size: i64,
    },
}

/// `$context`: the options that differ between requests.
#[derive(Debug, Clone, Default)]
pub struct NativeContext {
    /// `http.protocol_version`.
    pub protocol_version: String,
    /// `http.method`.
    pub method: String,
    /// `http.content`.
    pub content: Vec<u8>,
    /// `http.header`.
    pub header: Vec<Vec<u8>>,
    /// `http.timeout`, in seconds.
    pub timeout: f64,
    /// `http.proxy`.
    pub proxy: Option<String>,
    /// `http.request_fulluri`.
    pub request_fulluri: bool,
    /// The `ssl` options.
    pub ssl: PhpArray,
    /// `socket.bindto`.
    pub bindto: Option<String>,
}

impl NativeContext {
    /// Sets `ssl.peer_name`, or removes it (PHP sets it to null, and takes
    /// it out before `fopen()`).
    pub fn set_peer_name(&mut self, name: Option<&str>) {
        match name {
            Some(name) => {
                self.ssl.insert("peer_name", Value::from(name));
            }
            None => {
                self.ssl.remove(&Key::from("peer_name"));
            }
        }
    }

    /// `isset($context['ssl'][$name])`.
    pub fn has_ssl(&self, name: &str) -> bool {
        self.ssl_option(name).is_some()
    }

    /// `$context['ssl'][$name] ?? null`.
    pub fn ssl_option(&self, name: &str) -> Option<&Value> {
        self.ssl.get(&Key::from(name)).filter(|v| !v.is_null())
    }

    fn options(&self) -> PhpArray {
        let bytes = |bytes: &[u8]| Value::String(bytes.into());
        let mut http = PhpArray::new();
        http.insert(
            "protocol_version",
            Value::from(self.protocol_version.as_str()),
        );
        http.insert("method", Value::from(self.method.as_str()));
        http.insert("content", bytes(&self.content));
        http.insert("ignore_errors", Value::Bool(true));
        // Disable dechunk filter, it's incompatible with stream_select()
        http.insert("auto_decode", Value::Bool(false));
        http.insert("timeout", Value::Float(self.timeout));
        // We follow redirects ourselves - the native logic is too limited
        http.insert("follow_location", Value::Bool(false));
        http.insert(
            "header",
            Value::Array(PhpArray::list(self.header.iter().map(|line| bytes(line)))),
        );
        if let Some(proxy) = &self.proxy {
            http.insert("proxy", Value::from(proxy.as_str()));
        }
        http.insert("request_fulluri", Value::Bool(self.request_fulluri));

        let mut socket = PhpArray::new();
        if let Some(bindto) = &self.bindto {
            socket.insert("bindto", Value::from(bindto.as_str()));
        }
        socket.insert("tcp_nodelay", Value::Bool(true));

        let mut options = PhpArray::new();
        options.insert("http", Value::Array(http));
        options.insert("ssl", Value::Array(self.ssl.clone()));
        options.insert("socket", Value::Array(socket));
        options
    }

    /// `fopen($url, 'r', false, $context)` under `NativeResponse`'s error
    /// handler. The captured certificates join the `ssl` options.
    ///
    /// # Errors
    ///
    /// A `TransportException` with PHP's first warning, or what `notify`
    /// returns.
    pub fn open(
        &mut self,
        url: &str,
        notify: impl Fn(Notification) -> Result<()> + Send + Sync + 'static,
    ) -> Result<NativeHandle> {
        let context = stream::stream_context_create(&self.options())?;
        let caught = Caught::default();
        let notifier = {
            let caught = caught.clone();
            Notifier::new(move |event| {
                let event = match event.code {
                    NotifyCode::Connect => Notification::Connect,
                    NotifyCode::Progress => Notification::Progress {
                        dl_now: event.bytes_transferred,
                        dl_size: event.bytes_max,
                    },
                    _ => return Ok(()),
                };
                notify(event).map_err(|exception| caught.keep(exception))
            })
        };
        let opened = error_handler::with_handler(
            E_ALL,
            |error| {
                let is_assumed_type = error.level == ErrorLevel::Notice
                    && error.message.as_bytes()
                        == b"fopen(): Content-type not specified assuming application/x-www-form-urlencoded";
                if is_assumed_type {
                    return Ok(true);
                }
                Err(Exception::transport(error.message.clone()).into_thrown())
            },
            || fopen(url.as_bytes(), b"r", Some(&context), Some(&notifier)),
        );
        let stream = match opened {
            Ok(Some(stream)) => stream,
            // Unreachable: a warning came first, which the handler throws.
            Ok(None) => return Err(Exception::transport(format!("fopen({url}) failed"))),
            Err(StreamError::Thrown(thrown)) => return Err(caught.exception(thrown)),
            Err(StreamError::Unsupported(what)) => {
                return Err(Exception::transport(format!(
                    "{} is not supported by this port of NativeHttpClient.",
                    what.0
                )));
            }
        };
        let options = stream::stream_context_get_options(&context)?;
        if let Some(Value::Array(ssl)) = options.get(&Key::from("ssl")) {
            self.ssl.clone_from(ssl);
        }
        Ok(NativeHandle { stream, caught })
    }
}

/// The exception that `notify` returned, while PHP's stream functions pass
/// it on as a [`Thrown`], which holds no response or callback's object.
#[derive(Debug, Clone, Default)]
struct Caught(Arc<Mutex<Option<Exception>>>);

impl Caught {
    fn keep(&self, exception: Exception) -> Thrown {
        let thrown = exception.to_thrown();
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(exception);
        thrown
    }

    fn exception(&self, thrown: Thrown) -> Exception {
        let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        kept.unwrap_or_else(|| thrown.into())
    }
}

/// `$handle`: an open stream.
#[derive(Debug)]
pub struct NativeHandle {
    stream: Resource,
    caught: Caught,
}

impl NativeHandle {
    /// The stream, for `stream_select()`.
    pub const fn stream(&self) -> &Resource {
        &self.stream
    }

    /// `stream_get_meta_data($h)['wrapper_data']`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a closed stream.
    pub fn wrapper_data(&self) -> Result<Vec<Vec<u8>>> {
        let data = stream::stream_get_meta_data(&self.stream)?;
        let lines = data.get(&Key::from("wrapper_data"));
        Ok(lines
            .and_then(Value::as_array)
            .into_iter()
            .flat_map(PhpArray::values)
            .filter_map(Value::to_php_string)
            .map(|line| line.as_bytes().to_vec())
            .collect())
    }

    /// `stream_set_blocking($h, false)`.
    ///
    /// # Errors
    ///
    /// PHP's `TypeError` for a closed stream.
    pub fn set_non_blocking(&self) -> Result<()> {
        stream::stream_set_blocking(&self.stream, false)?;
        Ok(())
    }

    /// `(string) fread($h, $length)`.
    ///
    /// # Errors
    ///
    /// What the notification callback returns.
    pub fn read(&self, length: usize) -> Result<Vec<u8>> {
        let length = i64::try_from(length).unwrap_or(i64::MAX);
        match stream::fread(&self.stream, length) {
            Ok(data) => Ok(data.map_or_default(|data| data.as_bytes().to_vec())),
            Err(thrown) => Err(self.caught.exception(thrown)),
        }
    }

    /// `feof($h)`.
    pub fn eof(&self) -> bool {
        stream::feof(&self.stream).unwrap_or(true)
    }

    /// `fclose($h)`; nothing on a closed stream.
    pub fn close(&self) {
        if self.stream.is_open() {
            drop(stream::fclose(&self.stream));
        }
    }
}
