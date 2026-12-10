//! Port of Symfony\Component\HttpClient\Test\HarFileResponseFactory.php: a
//! `MockHttpClient` factory that answers from the entries of an HTTP
//! Archive (HAR) file.
//!
//! Upstream: symfony/http-client Test/HarFileResponseFactory.php

use std::sync::{Arc, Mutex, PoisonError};

use php_value::{Key, PhpArray, PhpString, Value, base64};

use crate::contracts::Response;
use crate::exception::{Exception, Result};
use crate::mock_http_client::{ResponseFactory, Returned};
use crate::response::{MockBody, MockResponse};

/// `HarFileResponseFactory`.
#[derive(Debug)]
pub struct HarFileResponseFactory {
    archive_file: Mutex<Vec<u8>>,
}

fn get(value: &Value, name: &str) -> Value {
    match value {
        Value::Array(array) => array.get(&Key::from(name)).cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    }
}

fn type_error(given: &Value) -> Exception {
    Exception::other(
        "TypeError",
        format!(
            "Symfony\\Component\\HttpClient\\Test\\HarFileResponseFactory::getContent(): Argument #1 ($content) must be of type array, {} given",
            given.debug_type()
        ),
    )
}

/// `getContent($content)`: the text, base64-decoded when so encoded.
fn get_content(content: &Value) -> Result<Vec<u8>> {
    if !matches!(content, Value::Array(_)) {
        return Err(type_error(content));
    }
    let text = get(content, "text");
    let text = if text.is_null() {
        Vec::new()
    } else {
        text.to_php_string().unwrap_or_default().as_bytes().to_vec()
    };

    match get(content, "encoding") {
        Value::Null => Ok(text),
        encoding => {
            let encoding = encoding.to_php_string().unwrap_or_default();
            if encoding.as_bytes() == b"base64" {
                return Ok(base64::decode(&text));
            }

            let message = [
                b"Unsupported encoding \"".as_slice(),
                encoding.as_bytes(),
                b"\", currently only base64 is supported.",
            ]
            .concat();
            Err(Exception::other(
                "InvalidArgumentException",
                PhpString::from(message),
            ))
        }
    }
}

/// `strtotime($startedDateTime)`: the time, or `false` when it does not
/// parse (as `new DateTimeImmutable()` throws).
fn strtotime(text: &Value) -> Value {
    let text = text.to_php_string().unwrap_or_default();
    let text = String::from_utf8_lossy(text.as_bytes());
    php_date::DateTimeImmutable::new(&text, None)
        .map_or(Value::Bool(false), |date| Value::Int(date.get_timestamp()))
}

impl HarFileResponseFactory {
    /// `new HarFileResponseFactory($archiveFile)`.
    pub fn new(archive_file: impl Into<Vec<u8>>) -> Self {
        Self {
            archive_file: Mutex::new(archive_file.into()),
        }
    }

    /// `setArchiveFile($archiveFile)`.
    pub fn set_archive_file(&self, archive_file: impl Into<Vec<u8>>) {
        *self
            .archive_file
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = archive_file.into();
    }

    fn archive_file(&self) -> Vec<u8> {
        self.archive_file
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// `__invoke($method, $url, $options)`: the response of the first
    /// entry with this method, URL and (when the request has one) body.
    ///
    /// # Errors
    ///
    /// An `\InvalidArgumentException` when the file does not exist, a
    /// `\JsonException` when it is not JSON, a `TransportException` when no
    /// entry matches.
    pub fn invoke(&self, method: &str, url: &[u8], options: &PhpArray) -> Result<Response> {
        let archive_file = self.archive_file();
        let path = php_value::path::to_path(&archive_file).filter(|path| path.is_file());
        let Some(path) = path else {
            let message = [
                b"Invalid file path provided: \"".as_slice(),
                &archive_file,
                b"\".",
            ]
            .concat();
            return Err(Exception::other(
                "InvalidArgumentException",
                PhpString::from(message),
            ));
        };

        // file_get_contents() gives false on a read error: json_decode('')
        let contents = std::fs::read(path).unwrap_or_default();
        let json = php_value::json::decode_assoc(&contents, 512, false).map_err(|e| {
            Exception::other("JsonException", e.message().to_owned()).with_code(e.code())
        })?;

        let entries = match get(&get(&json, "log"), "entries") {
            Value::Array(entries) => entries,
            _ => PhpArray::new(),
        };
        let method = Value::from(method);
        let url = Value::String(url.into());
        let request_body = options
            .get(&Key::from("body"))
            .cloned()
            .unwrap_or(Value::Null);

        for entry in entries.values() {
            let response = get(entry, "response");
            let request = get(entry, "request");
            let started_date_time = get(entry, "startedDateTime");

            let body = get_content(&get(&response, "content"))?;
            let entry_method = get(&request, "method");
            let entry_url = get(&request, "url");

            if !method.identical(&entry_method) || !url.identical(&entry_url) {
                continue;
            }

            if !request_body.is_null() {
                let post_data = match get(&request, "postData") {
                    Value::Null => Value::Array(PhpArray::new()),
                    post_data => post_data,
                };
                let post_data = Value::String(get_content(&post_data)?.into());
                if !request_body.identical(&post_data) {
                    continue;
                }
            }

            let mut response_headers = PhpArray::new();
            if let Value::Array(headers) = get(&response, "headers") {
                for header in headers.values() {
                    let name = get(header, "name").to_php_string().unwrap_or_default();
                    let key = Key::from(name);
                    let mut values = match response_headers.get(&key) {
                        Some(Value::Array(values)) => values.clone(),
                        _ => PhpArray::new(),
                    };
                    let _ = values.push(get(header, "value"));
                    response_headers.insert(key, Value::Array(values));
                }
            }

            let mut info = PhpArray::new();
            info.insert("http_code", get(&response, "status"));
            info.insert("http_method", entry_method);
            info.insert("response_headers", Value::Array(response_headers));
            info.insert("start_time", strtotime(&started_date_time));
            info.insert("url", entry_url);

            let response: Response = MockResponse::new(MockBody::from(body), info);
            return Ok(response);
        }

        let message = [
            b"File \"".as_slice(),
            &archive_file,
            b"\" does not contain a response for HTTP request \"",
            method.to_php_string().unwrap_or_default().as_bytes(),
            b"\" \"",
            url.to_php_string().unwrap_or_default().as_bytes(),
            b"\".",
        ]
        .concat();
        Err(Exception::transport(PhpString::from(message)))
    }
}

/// The factory as `MockHttpClient`'s callable.
impl From<Arc<HarFileResponseFactory>> for ResponseFactory {
    fn from(factory: Arc<HarFileResponseFactory>) -> Self {
        Self::callback(move |method, url, options| {
            factory.invoke(method, url, options).map(Returned::Response)
        })
    }
}
