//! `HeadersConfigurator`: the event name, id and timestamp headers.
//!
//! Upstream: symfony/webhook Server/HeadersConfigurator.php

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_clock::SharedClock;
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use super::request_configurator_interface::RequestConfiguratorInterface;
use super::signature_format::SignatureFormat;
use crate::exception::Result;
use crate::standard_webhooks_signature::timestamp;

/// `final class HeadersConfigurator`.
#[derive(Clone, Debug)]
pub struct HeadersConfigurator {
    event_header_name: String,
    id_header_name: String,
    timestamp_header_name: String,
    clock: Option<SharedClock>,
    format: SignatureFormat,
}

impl Default for HeadersConfigurator {
    fn default() -> Self {
        Self::new("Webhook-Event", "Webhook-Id")
    }
}

impl HeadersConfigurator {
    /// `new HeadersConfigurator($eventHeaderName, $idHeaderName)`.
    pub fn new(event_header_name: impl Into<String>, id_header_name: impl Into<String>) -> Self {
        Self {
            event_header_name: event_header_name.into(),
            id_header_name: id_header_name.into(),
            timestamp_header_name: "Webhook-Timestamp".to_owned(),
            clock: None,
            format: SignatureFormat::Legacy,
        }
    }

    /// The constructor's `$timestampHeaderName`.
    #[must_use]
    pub fn with_timestamp_header_name(mut self, name: impl Into<String>) -> Self {
        self.timestamp_header_name = name.into();
        self
    }

    /// The constructor's `$clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Option<SharedClock>) -> Self {
        self.clock = clock;
        self
    }

    /// The constructor's `$format`.
    #[must_use]
    pub fn with_format(mut self, format: SignatureFormat) -> Self {
        self.format = format;
        self
    }
}

impl RequestConfiguratorInterface for HeadersConfigurator {
    fn configure(
        &self,
        event: &RemoteEvent,
        _secret: &str,
        options: &mut HttpOptions,
    ) -> Result<()> {
        let mut headers = PhpArray::new();
        headers.insert(self.id_header_name.as_str(), Value::from(event.get_id()));
        headers.insert(
            self.timestamp_header_name.as_str(),
            Value::from(timestamp(self.clock.as_ref()).to_string()),
        );

        // the Standard Webhooks signature covers no header, so sending the event name as one would
        // offer the receiver a value it cannot trust; JsonBodyConfigurator puts it in the payload
        if SignatureFormat::Standard != self.format {
            headers.insert(
                self.event_header_name.as_str(),
                Value::from(event.get_name()),
            );
        }

        options.set_headers(headers);
        Ok(())
    }
}
