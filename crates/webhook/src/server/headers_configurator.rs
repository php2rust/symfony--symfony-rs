//! `HeadersConfigurator`: the event name and id headers.
//!
//! Upstream: symfony/webhook Server/HeadersConfigurator.php

use php_value::{PhpArray, Value};
use symfony_http_client::http_options::HttpOptions;
use symfony_remote_event::RemoteEvent;

use super::request_configurator_interface::RequestConfiguratorInterface;
use crate::exception::Result;

/// `final class HeadersConfigurator`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeadersConfigurator {
    event_header_name: String,
    id_header_name: String,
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
        }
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
        headers.insert(
            self.event_header_name.as_str(),
            Value::from(event.get_name()),
        );
        headers.insert(self.id_header_name.as_str(), Value::from(event.get_id()));
        options.set_headers(headers);
        Ok(())
    }
}
