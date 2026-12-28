//! `JsonBodyConfigurator`: the payload as a JSON body.
//!
//! Upstream: symfony/webhook Server/JsonBodyConfigurator.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;
use symfony_serializer::SerializerInterface;

use super::payload_serializer_interface::PayloadSerializerInterface;
use super::request_configurator_interface::RequestConfiguratorInterface;
use super::serializer_payload_serializer::SerializerPayloadSerializer;
use super::signature_format::SignatureFormat;
use crate::exception::Result;

/// `final class JsonBodyConfigurator`.
#[derive(Clone)]
pub struct JsonBodyConfigurator {
    payload_serializer: Arc<dyn PayloadSerializerInterface>,
    format: SignatureFormat,
}

impl JsonBodyConfigurator {
    /// `new JsonBodyConfigurator($payloadSerializer)` with a
    /// `PayloadSerializerInterface`.
    pub fn new(payload_serializer: Arc<dyn PayloadSerializerInterface>) -> Self {
        Self {
            payload_serializer,
            format: SignatureFormat::Legacy,
        }
    }

    /// The constructor's `$format`.
    #[must_use]
    pub fn with_format(mut self, format: SignatureFormat) -> Self {
        self.format = format;
        self
    }

    /// `new JsonBodyConfigurator($serializer)` with a
    /// `SerializerInterface`: a `SerializerPayloadSerializer` of it.
    pub fn with_serializer(serializer: Arc<dyn SerializerInterface>) -> Self {
        Self::new(Arc::new(SerializerPayloadSerializer::new(serializer)))
    }
}

impl fmt::Debug for JsonBodyConfigurator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JsonBodyConfigurator")
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl RequestConfiguratorInterface for JsonBodyConfigurator {
    fn configure(
        &self,
        event: &RemoteEvent,
        _secret: &str,
        options: &mut HttpOptions,
    ) -> Result<()> {
        let mut payload = event.get_payload().clone();

        // the Standard Webhooks signature covers the body, so the event name is carried there,
        // under the key the specification reserves for it
        if SignatureFormat::Legacy != self.format {
            payload.insert("type", Value::from(event.get_name()));
        }

        let body = self.payload_serializer.serialize(&payload)?;
        options.set_body(Value::String(body));
        let mut headers = match options.to_array().get(&"headers".into()) {
            Some(Value::Array(headers)) => headers.clone(),
            _ => PhpArray::new(),
        };
        headers.insert("Content-Type", Value::from("application/json"));
        options.set_headers(headers);
        Ok(())
    }
}
