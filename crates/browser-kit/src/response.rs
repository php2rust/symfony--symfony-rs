//! Port of Symfony\Component\BrowserKit\Response.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Response.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::error::Error;
use crate::php;

/// `Response`: what a browser received, after a client turned its own
/// response type into it.
#[derive(Debug, Clone)]
pub struct Response {
    content: PhpString,
    status: i64,
    /// Header names to a string, or to a list of strings.
    headers: PhpArray,
}

impl Default for Response {
    fn default() -> Self {
        Self::new("", 200, PhpArray::new())
    }
}

impl Response {
    /// `new Response($content, $status, $headers)`.
    #[must_use]
    pub fn new(content: impl Into<PhpString>, status: i64, headers: PhpArray) -> Self {
        Self {
            content: content.into(),
            status,
            headers,
        }
    }

    /// `__toString()`: the headers, one per line, a blank line, then the
    /// content.
    #[must_use]
    pub fn to_php_string(&self) -> PhpString {
        let mut out = Vec::new();
        for (name, value) in self.headers.iter() {
            let name = name.bytes();
            match value {
                Value::Array(values) => {
                    for value in values.values() {
                        header_line(&mut out, &name, &php::to_text(value));
                    }
                }
                other => header_line(&mut out, &name, &php::to_text(other)),
            }
        }
        out.push(b'\n');
        out.extend_from_slice(self.content.as_bytes());
        PhpString::from(out)
    }

    /// `getContent()`.
    #[must_use]
    pub fn get_content(&self) -> &PhpString {
        &self.content
    }

    /// `getStatusCode()`.
    #[must_use]
    pub fn get_status_code(&self) -> i64 {
        self.status
    }

    /// `getHeaders()`.
    #[must_use]
    pub fn get_headers(&self) -> &PhpArray {
        &self.headers
    }

    /// `getHeader($header)` (`$first = true`): the first value of the
    /// header, `''` for an empty list, `None` when there is no such
    /// header. Names compare case-insensitively, `-` the same as `_`.
    #[must_use]
    pub fn get_header(&self, header: &str) -> Option<String> {
        let value = self.find(header)?;
        Some(match value {
            Value::Array(values) if values.is_empty() => String::new(),
            Value::Array(values) => values
                .get(&php2rs_compatibility_tools::value::Key::Int(0))
                .map_or_else(String::new, php::to_text),
            other => php::to_text(other),
        })
    }

    /// `getHeader($header, false)`: all the values of the header.
    #[must_use]
    pub fn get_header_values(&self, header: &str) -> Vec<String> {
        match self.find(header) {
            None => Vec::new(),
            Some(Value::Array(values)) => values.values().map(php::to_text).collect(),
            Some(other) => vec![php::to_text(other)],
        }
    }

    fn find(&self, header: &str) -> Option<&Value> {
        let normalized = normalize(header.as_bytes());
        self.headers
            .iter()
            .find(|(key, _)| normalize(&key.bytes()) == normalized)
            .map(|(_, value)| value)
    }

    /// `toArray()`: the content decoded as JSON, which must be an array.
    ///
    /// # Errors
    ///
    /// `JsonException`: the content is not JSON, or not a JSON array or
    /// object.
    pub fn to_array(&self) -> Result<PhpArray, Error> {
        let content = php2rs_compatibility_tools::value::json::decode_assoc(
            self.content.as_bytes(),
            512,
            true,
        )
        .map_err(|e| Error::Json {
            message: e.message().to_owned(),
            code: e.code(),
        })?;
        match content {
            Value::Array(array) => Ok(array),
            other => Err(Error::Json {
                message: format!(
                    "JSON content was expected to decode to an array, \"{}\" returned.",
                    php::get_debug_type(&other)
                ),
                code: 0,
            }),
        }
    }
}

impl std::fmt::Display for Response {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(self.to_php_string().as_bytes()))
    }
}

/// `sprintf("%s: %s\n", $name, $value)`.
fn header_line(out: &mut Vec<u8>, name: &[u8], value: &str) {
    out.extend_from_slice(name);
    out.extend_from_slice(b": ");
    out.extend_from_slice(value.as_bytes());
    out.push(b'\n');
}

/// `str_replace('-', '_', strtolower($header))`.
fn normalize(header: &[u8]) -> Vec<u8> {
    header
        .iter()
        .map(|&c| {
            if c == b'-' {
                b'_'
            } else {
                c.to_ascii_lowercase()
            }
        })
        .collect()
}
