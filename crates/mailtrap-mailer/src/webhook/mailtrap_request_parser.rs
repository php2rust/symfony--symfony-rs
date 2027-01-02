//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\Webhook\MailtrapRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailtrap-mailer Webhook/MailtrapRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::{at, get};
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::{hash_equals, hash_hmac};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailtrapPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `final class MailtrapRequestParser extends AbstractRequestParser`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailtrapRequestParser {
    converter: MailtrapPayloadConverter,
}

impl MailtrapRequestParser {
    /// `new MailtrapRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: MailtrapPayloadConverter) -> Self {
        Self { converter }
    }
}

impl AbstractRequestParser for MailtrapRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    /// Mailtrap sends the events again when the status code is not 200.
    fn create_successful_response(&self, _request: Option<&Request>) -> Result<Response> {
        Ok(Response::new(Some(""), 200, ResponseHeaderBag::empty())?)
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if secret.is_empty() || secret == "0" {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        let signature = request
            .headers()
            .get("Mailtrap-Signature", None)
            .unwrap_or_default();
        if signature.is_empty() || signature.as_bytes() == b"0" {
            return Err(Exception::reject(406, "Signature is required.").into());
        }

        let content = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let expected = hash_hmac("sha256", content.as_bytes(), secret.as_bytes())?;
        if !hash_equals(&expected, signature.as_bytes()) {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }

        let payload = request.to_array()?;
        let events = at(&payload, "events");
        let first = get(events, 0);
        if get(first, "event").is_null() || get(first, "message_id").is_null() {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        let Value::Array(events) = events else {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        };
        let mut exception = None;
        let mut converted = Vec::with_capacity(events.len());
        for (_, event) in events.iter() {
            let Value::Array(event) = event else {
                return Err(Exception::reject(406, "Payload is malformed.").into());
            };
            match self.converter.convert(event) {
                Ok(event) => converted.push(event),
                Err(e) => exception = exception.or(Some(e)),
            }
        }
        if converted.is_empty()
            && let Some(e) = exception
        {
            return Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into());
        }

        Ok(Some(Parsed::List(converted)))
    }
}
