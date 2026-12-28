//! `NativeJsonPayloadSerializer`: `json_encode()`.
//!
//! Upstream: symfony/webhook Server/NativeJsonPayloadSerializer.php

use php2rs_compatibility_tools::value::json::{EncodeFailure, JSON_THROW_ON_ERROR, encode};
use php2rs_compatibility_tools::value::{PhpArray, PhpString, Thrown, Value};

use super::payload_serializer_interface::PayloadSerializerInterface;
use crate::exception::Result;

/// `json_encode()`'s default depth.
const DEPTH: usize = 512;

/// `final class NativeJsonPayloadSerializer`.
#[derive(Clone, Copy, Debug, Default)]
pub struct NativeJsonPayloadSerializer;

impl PayloadSerializerInterface for NativeJsonPayloadSerializer {
    fn serialize(&self, payload: &PhpArray) -> Result<PhpString> {
        match encode(&Value::Array(payload.clone()), JSON_THROW_ON_ERROR, DEPTH) {
            Ok(encoded) => Ok(PhpString::from(encoded.json.unwrap_or_default())),
            Err(EncodeFailure::Thrown(thrown)) => Err(thrown.into()),
            Err(EncodeFailure::Json { error, previous }) => {
                let mut thrown = Thrown::new("JsonException", error.message(), error.code());
                thrown.previous = previous.map(Box::new);
                Err(thrown.into())
            }
        }
    }
}
