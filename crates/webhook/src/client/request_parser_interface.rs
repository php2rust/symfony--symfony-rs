//! `RequestParserInterface`.
//!
//! Upstream: symfony/webhook Client/RequestParserInterface.php

use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;
use symfony_remote_event::Event;

use crate::exception::Result;

/// A remote event, or a list of them: `parse()`'s `RemoteEvent|array`.
#[derive(Clone, Debug, PartialEq)]
pub enum Parsed {
    /// One `RemoteEvent`.
    Event(Event),
    /// An array of them.
    List(Vec<Event>),
}

impl Parsed {
    /// `!$events`: an empty array.
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::List(events) if events.is_empty())
    }

    /// `is_array($events) ? $events : [$events]`.
    pub fn into_events(self) -> Vec<Event> {
        match self {
            Self::Event(event) => vec![event],
            Self::List(events) => events,
        }
    }
}

impl<E: Into<Event>> From<E> for Parsed {
    fn from(event: E) -> Self {
        Self::Event(event.into())
    }
}

/// `RequestParserInterface`.
pub trait RequestParserInterface: Send + Sync {
    /// `parse($request, $secret)`: the remote events, or `None` when the
    /// request has none.
    ///
    /// # Errors
    ///
    /// A `RejectWebhookException` when the request is rejected.
    fn parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>>;

    /// `createSuccessfulResponse($request)`.
    ///
    /// # Errors
    ///
    /// What a new `Response` throws.
    fn create_successful_response(&self, request: Option<&Request>) -> Result<Response>;

    /// `createRejectedResponse($reason, $request)`.
    ///
    /// # Errors
    ///
    /// What a new `Response` throws.
    fn create_rejected_response(&self, reason: &str, request: Option<&Request>)
    -> Result<Response>;
}
