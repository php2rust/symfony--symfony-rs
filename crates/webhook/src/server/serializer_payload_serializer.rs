//! `SerializerPayloadSerializer`: the serializer's `json` format.
//!
//! Upstream: symfony/webhook Server/SerializerPayloadSerializer.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};
use symfony_serializer::{Context, SerializerInterface};

use super::payload_serializer_interface::PayloadSerializerInterface;
use crate::exception::Result;

/// `final class SerializerPayloadSerializer`.
#[derive(Clone)]
pub struct SerializerPayloadSerializer {
    serializer: Arc<dyn SerializerInterface>,
}

impl SerializerPayloadSerializer {
    /// `new SerializerPayloadSerializer($serializer)`.
    pub fn new(serializer: Arc<dyn SerializerInterface>) -> Self {
        Self { serializer }
    }
}

impl fmt::Debug for SerializerPayloadSerializer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SerializerPayloadSerializer")
            .finish_non_exhaustive()
    }
}

impl PayloadSerializerInterface for SerializerPayloadSerializer {
    fn serialize(&self, payload: &PhpArray) -> Result<PhpString> {
        Ok(self
            .serializer
            .serialize(&Value::Array(payload.clone()), "json", &Context::new())?)
    }
}
