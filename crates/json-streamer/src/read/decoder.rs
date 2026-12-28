//! Port of symfony/json-streamer Read/Decoder.php: `json_decode()` of a
//! string or of a part of a stream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Decoder.php

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::json::{JsonError, decode_assoc, decode_object};

use crate::exception::Previous;
use crate::stream::Stream;
use crate::{Error, Result};

/// `json_decode()`'s default `$depth`.
const DEPTH: usize = 512;

/// `Decoder::decodeString($json)`.
pub fn decode_string(json: &[u8]) -> Result<Value> {
    decode_assoc(json, DEPTH, false)
        .map_err(|error| Error::unexpected_value(format!("JSON is not valid: {}", error.message())))
}

/// The bytes of a part of a stream.
fn contents(stream: &Stream, offset: usize, length: Option<usize>) -> Result<Vec<u8>> {
    stream
        .get_contents(length, Some(offset))
        .ok_or_else(|| Error::runtime("Failed to read JSON stream."))
}

fn invalid_stream(error: JsonError) -> Error {
    Error::invalid_stream(format!("JSON is not valid: {}", error.message()))
}

/// `Decoder::decodeStream($stream, $offset, $length)`.
///
/// # Errors
///
/// `InvalidStreamException` for a JSON that is not valid, and
/// `RuntimeException` when the stream cannot be read.
pub fn decode_stream(stream: &Stream, offset: usize, length: Option<usize>) -> Result<Value> {
    decode_assoc(&contents(stream, offset, length)?, DEPTH, false)
        .map_err(|error| invalid_stream(error).with_previous(Previous::Json(error)))
}

/// `Decoder::decodeStream($stream, $offset, $length, false)`: JSON objects
/// are read as `\stdClass` objects.
///
/// # Errors
///
/// `InvalidStreamException` for a JSON that is not valid or that has a key
/// that starts with a NUL byte, and `RuntimeException` when the stream
/// cannot be read.
pub fn decode_stream_objects(
    stream: &Stream,
    offset: usize,
    length: Option<usize>,
) -> Result<Value> {
    decode_object(&contents(stream, offset, length)?, DEPTH, false)
        .map_err(|error| invalid_stream(error).with_previous(Previous::Json(error)))
}

/// `Decoder::validateStream($stream, $offset, $length)`.
///
/// # Errors
///
/// `InvalidStreamException` for a JSON that is not valid, and
/// `RuntimeException` when the stream cannot be read.
pub fn validate_stream(stream: &Stream, offset: usize, length: usize) -> Result<()> {
    decode_assoc(&contents(stream, offset, Some(length))?, DEPTH, false)
        .map(|_| ())
        .map_err(invalid_stream)
}

/// `Decoder::hasDuplicateKeys($stream, $offset, $length, $data)`: whether a
/// part of a stream holds an object key twice, as `json_decode()` silently
/// keeps the last value.
///
/// Objects must have been decoded as `\stdClass` in `data`: arrays lead to
/// false positives only.
///
/// # Errors
///
/// `RuntimeException` when the stream cannot be read.
pub fn has_duplicate_keys(
    stream: &Stream,
    offset: usize,
    length: usize,
    data: &Value,
) -> Result<bool> {
    let contents = contents(stream, offset, Some(length))?;
    Ok(count_json_keys(&contents) != count_keys(data))
}

/// As the JSON is valid, every string followed by a colon is a key.
fn count_json_keys(json: &[u8]) -> usize {
    let mut keys = 0;
    let mut bytes = json.iter();
    while let Some(byte) = bytes.next() {
        if *byte != b'"' {
            continue;
        }
        while let Some(byte) = bytes.next() {
            match byte {
                b'"' => break,
                b'\\' => {
                    bytes.next();
                }
                _ => {}
            }
        }
        let next = bytes.clone().find(|byte| !byte.is_ascii_whitespace());
        keys += usize::from(next == Some(&b':'));
    }
    keys
}

/// `countKeys($data)`.
fn count_keys(data: &Value) -> usize {
    let (count, values) = match data {
        Value::Object(object) => {
            let properties = object.properties();
            (properties.len(), properties)
        }
        Value::Array(array) => (0, array.clone()),
        _ => return 0,
    };
    count
        + values
            .iter()
            .map(|(_, value)| count_keys(value))
            .sum::<usize>()
}

/// `Decoder::isNull($stream, $offset)`: "n" can only start a JSON null.
pub fn is_null(stream: &Stream, offset: usize) -> bool {
    stream
        .get_contents(Some(1), Some(offset))
        .is_some_and(|c| c == b"n")
}
