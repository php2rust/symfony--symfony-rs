//! `RequestParser`: the webhooks this component's own `Transport` sends,
//! signed with an HMAC of the event name, id and body.
//!
//! Upstream: symfony/webhook Client/RequestParser.php

use std::sync::Arc;

use php_value::PhpString;
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::HeaderBag;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_remote_event::RemoteEvent;

use super::abstract_request_parser::AbstractRequestParser;
use super::request_parser_interface::Parsed;
use crate::exception::{Exception, ExceptionClass, Result};
use crate::hash::{hash_equals, hash_hmac};

/// `RequestParser`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestParser {
    algo: String,
    signature_header_name: String,
    event_header_name: String,
    id_header_name: String,
}

impl Default for RequestParser {
    fn default() -> Self {
        Self::new("sha256", "Webhook-Signature", "Webhook-Event", "Webhook-Id")
    }
}

impl RequestParser {
    /// `new RequestParser($algo, $signatureHeaderName, $eventHeaderName,
    /// $idHeaderName)`; [`RequestParser::default`] for the defaults.
    pub fn new(
        algo: impl Into<String>,
        signature_header_name: impl Into<String>,
        event_header_name: impl Into<String>,
        id_header_name: impl Into<String>,
    ) -> Self {
        Self {
            algo: algo.into(),
            signature_header_name: signature_header_name.into(),
            event_header_name: event_header_name.into(),
            id_header_name: id_header_name.into(),
        }
    }

    fn validate_signature(&self, headers: &HeaderBag, body: &[u8], secret: &str) -> Result<()> {
        let signature = header(headers, &self.signature_header_name);
        let event = header(headers, &self.event_header_name);
        let id = header(headers, &self.id_header_name);

        let mut data = Vec::with_capacity(event.len() + id.len() + body.len());
        data.extend_from_slice(event.as_bytes());
        data.extend_from_slice(id.as_bytes());
        data.extend_from_slice(body);
        let mut expected = format!("{}=", self.algo).into_bytes();
        expected.extend(hash_hmac(&self.algo, &data, secret.as_bytes())?);

        if !hash_equals(signature.as_bytes(), &expected) {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }
        Ok(())
    }
}

/// `$headers->get($name)`, `''` for `null`.
fn header(headers: &HeaderBag, name: &str) -> PhpString {
    headers.get(name, None).unwrap_or_default()
}

impl AbstractRequestParser for RequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if secret.is_empty() {
            return Err(Exception::new(
                ExceptionClass::InvalidArgument,
                "A non-empty secret is required.",
            )
            .into());
        }

        for header in [
            &self.signature_header_name,
            &self.event_header_name,
            &self.id_header_name,
        ] {
            if !request.headers().has(header) {
                return Err(Exception::reject(
                    406,
                    format!("Missing \"{header}\" HTTP request signature header."),
                )
                .into());
            }
        }

        let body = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        self.validate_signature(request.headers(), body.as_bytes(), secret)?;

        let name = header(request.headers(), &self.event_header_name);
        let id = header(request.headers(), &self.id_header_name);
        Ok(Some(Parsed::from(RemoteEvent::new(
            String::from_utf8_lossy(name.as_bytes()),
            String::from_utf8_lossy(id.as_bytes()),
            request.to_array()?,
        ))))
    }
}
