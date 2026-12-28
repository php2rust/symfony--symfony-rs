//! `Controller\WebhookController`: parses the webhook of a type and
//! dispatches its remote events to the bus.
//!
//! Upstream: symfony/webhook Controller/WebhookController.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::Object;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_messenger::message_bus::MessageBusInterface;
use symfony_remote_event::messenger::ConsumeRemoteEventMessage;

use crate::client::RequestParserInterface;
use crate::exception::{Error, Result};

/// A `$parsers[$type]` entry: `['parser' => ..., 'secret' => ...]`.
#[derive(Clone)]
pub struct ParserEntry {
    /// `'parser'`.
    pub parser: Arc<dyn RequestParserInterface>,
    /// `'secret'`.
    pub secret: String,
}

impl ParserEntry {
    /// `['parser' => $parser, 'secret' => $secret]`.
    pub fn new(parser: Arc<dyn RequestParserInterface>, secret: impl Into<String>) -> Self {
        Self {
            parser,
            secret: secret.into(),
        }
    }
}

/// `final class WebhookController`.
#[derive(Clone)]
pub struct WebhookController {
    parsers: HashMap<String, ParserEntry>,
    bus: Arc<dyn MessageBusInterface>,
}

impl fmt::Debug for WebhookController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut types: Vec<&String> = self.parsers.keys().collect();
        types.sort();
        f.debug_struct("WebhookController")
            .field("parsers", &types)
            .finish_non_exhaustive()
    }
}

impl WebhookController {
    /// `new WebhookController($parsers, $bus)`.
    pub fn new(
        parsers: impl IntoIterator<Item = (String, ParserEntry)>,
        bus: Arc<dyn MessageBusInterface>,
    ) -> Self {
        Self {
            parsers: parsers.into_iter().collect(),
            bus,
        }
    }

    /// `handle($type, $request)`.
    ///
    /// # Errors
    ///
    /// What the parser and the bus throw.
    pub fn handle(&self, r#type: &str, request: &mut Request) -> Result<Response> {
        let Some(entry) = self.parsers.get(r#type) else {
            return Ok(Response::new(
                Some("No webhook parser found for the type given in the URL."),
                404,
                ResponseHeaderBag::new([("Content-Type", "text/plain")])?,
            )?);
        };
        let parser = &entry.parser;
        let events = parser.parse(request, &entry.secret)?;

        let events = match events {
            Some(events) if !events.is_empty() => events.into_events(),
            _ => {
                return parser.create_rejected_response(
                    "Unable to parse the webhook payload.",
                    Some(request),
                );
            }
        };

        for event in events {
            let message: Object = Arc::new(ConsumeRemoteEventMessage::new(r#type, event));
            self.bus
                .dispatch(message, Vec::new())
                .map_err(Error::Messenger)?;
        }

        parser.create_successful_response(Some(request))
    }
}
