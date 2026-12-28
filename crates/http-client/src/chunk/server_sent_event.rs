//! Port of Symfony\Component\HttpClient\Chunk\ServerSentEvent.php: one
//! event of a `text/event-stream` body, with its `id`, `event`, `data`
//! and `retry` fields.
//!
//! Upstream: symfony/http-client Chunk/ServerSentEvent.php

use std::any::Any;
use std::sync::{Mutex, PoisonError};

use php2rs_compatibility_tools::value::numeric::float_cast;
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use crate::chunk::DataChunk;
use crate::contracts::ChunkInterface;
use crate::exception::{Exception, Result};

/// `ServerSentEvent` (a `DataChunk` at offset -1).
#[derive(Debug)]
pub struct ServerSentEvent {
    chunk: DataChunk,
    data: Vec<u8>,
    id: Vec<u8>,
    event_type: Vec<u8>,
    retry: f64,
    json_data: Mutex<Option<PhpArray>>,
}

/// `preg_split("/(?:\r\n|[\r\n])/", $content)`.
fn split_lines(content: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < content.len() {
        match content[i] {
            b'\r' => {
                lines.push(&content[start..i]);
                i += if content.get(i + 1) == Some(&b'\n') {
                    2
                } else {
                    1
                };
                start = i;
            }
            b'\n' => {
                lines.push(&content[start..i]);
                i += 1;
                start = i;
            }
            _ => i += 1,
        }
    }
    lines.push(&content[start..]);
    lines
}

/// `substr($line, $i)`: empty past the end.
fn substr(line: &[u8], i: usize) -> &[u8] {
    line.get(i..).unwrap_or_default()
}

impl ServerSentEvent {
    /// `new ServerSentEvent($content)`.
    pub fn new(content: impl Into<PhpString>) -> Self {
        let content: PhpString = content.into();
        let mut event = Self {
            chunk: DataChunk::new(-1, content.clone()),
            data: Vec::new(),
            id: Vec::new(),
            event_type: b"message".to_vec(),
            retry: 0.0,
            json_data: Mutex::new(None),
        };

        let mut content = content.as_bytes();
        // remove BOM
        if let Some(rest) = content.strip_prefix(b"\xEF\xBB\xBF") {
            content = rest;
        }

        let mut data: Option<Vec<u8>> = None;

        for line in split_lines(content) {
            let colon = line.iter().position(|&b| b == b':');
            if colon == Some(0) {
                continue;
            }

            let i = colon.unwrap_or(line.len());
            let field = &line[..i];
            let i = i + 1 + usize::from(line.get(1 + i) == Some(&b' '));

            match field {
                b"id" => event.id = substr(line, i).to_vec(),
                b"event" => {
                    let event_type = substr(line, i);
                    event.event_type = if event_type.is_empty() {
                        b"message".to_vec()
                    } else {
                        event_type.to_vec()
                    };
                }
                b"data" => {
                    let line = substr(line, i);
                    match &mut data {
                        Some(data) => {
                            data.push(b'\n');
                            data.extend_from_slice(line);
                        }
                        None => data = Some(line.to_vec()),
                    }
                }
                b"retry" => {
                    let retry = substr(line, i);

                    if !retry.is_empty() && retry.iter().all(u8::is_ascii_digit) {
                        event.retry = float_cast(&Value::String(retry.into())) / 1000.0;
                    }
                }
                _ => {}
            }
        }

        event.data = data.unwrap_or_default();
        event
    }

    /// `getId()`.
    pub fn get_id(&self) -> &[u8] {
        &self.id
    }

    /// `getType()`.
    pub fn get_type(&self) -> &[u8] {
        &self.event_type
    }

    /// `getData()`.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// `getRetry()`: the reconnection time in seconds, 0 when not given.
    pub fn get_retry(&self) -> f64 {
        self.retry
    }

    /// ` "{id}"` when the event has an id.
    fn quoted_id(&self) -> Vec<u8> {
        if self.id.is_empty() {
            Vec::new()
        } else {
            [b" \"".as_slice(), &self.id, b"\""].concat()
        }
    }

    /// `getArrayData()`: the data decoded as an array when it's a JSON
    /// payload.
    ///
    /// # Errors
    ///
    /// A `JsonException` when the data is empty, is not JSON or does not
    /// decode to an array.
    pub fn get_array_data(&self) -> Result<PhpArray> {
        let mut json_data = self
            .json_data
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(data) = &*json_data {
            return Ok(data.clone());
        }

        if self.data.is_empty() {
            let message = [
                b"Server-Sent Event".as_slice(),
                &self.quoted_id(),
                b" data is empty.",
            ]
            .concat();
            return Err(Exception::json(message, 0));
        }

        let decoded =
            match php2rs_compatibility_tools::value::json::decode_assoc(&self.data, 512, true) {
                Ok(decoded) => decoded,
                Err(e) => {
                    let message = [
                        b"Decoding Server-Sent Event".as_slice(),
                        &self.quoted_id(),
                        b" failed: ",
                        e.message().as_bytes(),
                    ]
                    .concat();
                    return Err(Exception::json(message, e.code()));
                }
            };

        let Value::Array(decoded) = decoded else {
            let message = [
                b"JSON content was expected to decode to an array, \"".as_slice(),
                decoded.debug_type().as_bytes(),
                b"\" returned in Server-Sent Event",
                &self.quoted_id(),
                b".",
            ]
            .concat();
            return Err(Exception::json(message, 0));
        };

        *json_data = Some(decoded.clone());
        Ok(decoded)
    }
}

/// PHPUnit's `assertEquals()`: the same properties.
impl PartialEq for ServerSentEvent {
    fn eq(&self, other: &Self) -> bool {
        self.chunk == other.chunk
            && self.data == other.data
            && self.id == other.id
            && self.event_type == other.event_type
            && self.retry.to_bits() == other.retry.to_bits()
            && *self
                .json_data
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                == *other
                    .json_data
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
    }
}

impl ChunkInterface for ServerSentEvent {
    fn is_timeout(&self) -> Result<bool> {
        self.chunk.is_timeout()
    }

    fn is_first(&self) -> Result<bool> {
        self.chunk.is_first()
    }

    fn is_last(&self) -> Result<bool> {
        self.chunk.is_last()
    }

    fn get_informational_status(&self) -> Result<Option<(i64, PhpArray)>> {
        self.chunk.get_informational_status()
    }

    fn get_content(&self) -> Result<PhpString> {
        self.chunk.get_content()
    }

    fn get_offset(&self) -> i64 {
        self.chunk.get_offset()
    }

    fn get_error(&self) -> Option<PhpString> {
        self.chunk.get_error()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}
