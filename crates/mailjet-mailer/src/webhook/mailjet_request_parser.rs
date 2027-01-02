//! Port of Symfony\Component\Mailer\Bridge\Mailjet\Webhook\MailjetRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer Webhook/MailjetRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, base64};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_mailer::transport::api_support::at;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailjetPayloadConverter;

/// `final class MailjetRequestParser extends AbstractRequestParser`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailjetRequestParser {
    converter: MailjetPayloadConverter,
}

fn malformed() -> Error {
    Exception::reject(406, "Payload is malformed.").into()
}

impl MailjetRequestParser {
    /// `new MailjetRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: MailjetPayloadConverter) -> Self {
        Self { converter }
    }
}

impl AbstractRequestParser for MailjetRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    /// Mailjet sends the events again when the status code is not 200.
    fn create_successful_response(&self, _request: Option<&Request>) -> Result<Response> {
        Ok(Response::new(Some(""), 200, ResponseHeaderBag::empty())?)
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if !secret.is_empty() && secret != "0" {
            let mut expected = b"Basic ".to_vec();
            expected.extend_from_slice(base64::encode(secret.as_bytes()).as_bytes());
            let authorization = request
                .headers()
                .get("Authorization", Some(""))
                .unwrap_or_default();
            if !hash_equals(&expected, authorization.as_bytes()) {
                return Err(Exception::reject(403, "Invalid credentials.").into());
            }
        }

        let payload = request.to_array()?;
        // Mailjet sends a list when the "Group events" option is enabled
        let is_group = payload.is_list();
        let payloads = if is_group {
            payload.values().cloned().collect()
        } else {
            vec![Value::Array(payload)]
        };
        let mut events = Vec::with_capacity(payloads.len());
        let mut exception = None;
        for payload in payloads {
            let Value::Array(payload) = payload else {
                return Err(malformed());
            };
            if at(&payload, "event").is_null() {
                return Err(malformed());
            }

            match self.converter.convert(&payload) {
                Ok(event) => events.push(event),
                Err(e) => exception = exception.or(Some(e)),
            }
        }

        if is_group && !events.is_empty() {
            return Ok(Some(Parsed::List(events)));
        }
        if let Some(event) = events.pop() {
            return Ok(Some(Parsed::Event(event)));
        }
        Err(exception.map_or_else(malformed, |e| {
            Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()
        }))
    }
}
