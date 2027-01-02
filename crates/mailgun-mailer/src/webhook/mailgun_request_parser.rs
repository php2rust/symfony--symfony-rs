//! Port of Symfony\Component\Mailer\Bridge\Mailgun\Webhook\MailgunRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer Webhook/MailgunRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::{at, get};
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailgunPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

/// `final class MailgunRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct MailgunRequestParser {
    converter: MailgunPayloadConverter,
    clock: RequestClock,
}

/// The bytes of a string value (`is_string()`), or `None`.
fn string_of(value: &Value) -> Option<&[u8]> {
    match value {
        Value::String(s) => Some(s.as_bytes()),
        _ => None,
    }
}

impl MailgunRequestParser {
    /// `new MailgunRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: MailgunPayloadConverter) -> Self {
        Self {
            converter,
            clock: RequestClock::SYSTEM,
        }
    }

    /// The `$clock` argument: the clock that a timestamp is compared with,
    /// in place of the system's time.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock.into();
        self
    }

    /// `validateSignature($signature, $secret)`.
    fn validate_signature(
        timestamp: &[u8],
        token: &[u8],
        signature: &[u8],
        secret: &str,
    ) -> Result<()> {
        // see https://documentation.mailgun.com/en/latest/user_manual.html#webhooks-1
        let mut data = timestamp.to_vec();
        data.extend_from_slice(token);
        if !hash_equals(signature, &hash_hmac("sha256", &data, secret.as_bytes())?) {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for MailgunRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    /// Mailgun sends the events again when the status code is not 200.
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

        let content = request.to_array()?;
        let signature = at(&content, "signature");
        let event_data = at(&content, "event-data");
        let (Some(timestamp), Some(token), Some(hash), Value::Array(event_data)) = (
            string_of(get(signature, "timestamp")),
            string_of(get(signature, "token")),
            string_of(get(signature, "signature")),
            event_data,
        ) else {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        };
        if at(event_data, "event").is_null() {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        // (int) $content['signature']['timestamp']
        let sent = ops::to_int(get(signature, "timestamp"));
        if (self.clock.time() - sent).abs() > TIMESTAMP_TOLERANCE {
            return Err(
                Exception::reject(406, "Timestamp is outside the allowed time window.").into(),
            );
        }

        Self::validate_signature(timestamp, token, hash, secret)?;

        match self.converter.convert(event_data) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
