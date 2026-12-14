//! Port of symfony/json-streamer Read/Decoder.php: `json_decode()` of a
//! string or of a part of a stream.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Read/Decoder.php

use php_value::Value;
use php_value::json::decode_assoc;

use crate::stream::Stream;
use crate::{Error, Result};

/// `Decoder::decodeString($json)`.
pub fn decode_string(json: &[u8]) -> Result<Value> {
    decode_assoc(json, 512, false)
        .map_err(|error| Error::unexpected_value(format!("JSON is not valid: {}", error.message())))
}

/// `Decoder::decodeStream($stream, $offset, $length)`.
pub fn decode_stream(stream: &Stream, offset: usize, length: Option<usize>) -> Result<Value> {
    let Some(contents) = stream.get_contents(length, Some(offset)) else {
        return Err(Error::runtime("Failed to read JSON stream."));
    };
    decode_string(&contents)
}

/// `Decoder::isNull($stream, $offset)`: "n" can only start a JSON null.
pub fn is_null(stream: &Stream, offset: usize) -> bool {
    stream
        .get_contents(Some(1), Some(offset))
        .is_some_and(|c| c == b"n")
}
