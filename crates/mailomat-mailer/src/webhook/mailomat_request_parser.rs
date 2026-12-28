//! Port of Symfony\Component\Mailer\Bridge\Mailomat\Webhook\MailomatRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailomat-mailer Webhook/MailomatRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::HeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::header_request_matcher::HeaderRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailomatPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

const HEADER_EVENT: &str = "X-MOM-Webhook-Event";
const HEADER_ID: &str = "X-MOM-Webhook-Id";
const HEADER_TIMESTAMP: &str = "X-MOM-Webhook-Timestamp";
const HEADER_SIGNATURE: &str = "X-MOM-Webhook-Signature";

/// `final class MailomatRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug)]
pub struct MailomatRequestParser {
    converter: MailomatPayloadConverter,
    clock: RequestClock,
    timestamp_tolerance: i64,
}

impl Default for MailomatRequestParser {
    fn default() -> Self {
        Self::new(MailomatPayloadConverter, 43200)
    }
}

/// `isset($array[$key])`: set and not `null`.
fn isset(value: &Value, key: &str) -> bool {
    !get(value, key).is_null()
}

impl MailomatRequestParser {
    /// `new MailomatRequestParser($converter, $timestampTolerance)`
    /// ([`MailomatRequestParser::default`] for the default tolerance,
    /// 43200 s).
    #[must_use]
    pub const fn new(converter: MailomatPayloadConverter, timestamp_tolerance: i64) -> Self {
        Self {
            converter,
            clock: RequestClock::SYSTEM,
            timestamp_tolerance,
        }
    }

    /// The `$clock` argument: the clock that a timestamp is compared with,
    /// in place of the system's time.
    #[must_use]
    pub fn with_clock(mut self, clock: SharedClock) -> Self {
        self.clock = clock.into();
        self
    }

    /// `validateSignature($headers, $secret)`.
    fn validate_signature(&self, headers: &HeaderBag, secret: &str) -> Result<()> {
        // see https://api.mailomat.swiss/docs/#tag/webhook-security
        let signature_header = headers.get(HEADER_SIGNATURE, None).unwrap_or_default();
        let signature_header = signature_header.as_bytes();
        if signature_header.is_empty()
            || signature_header == b"0"
            || !signature_header.contains(&b'=')
        {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }

        let mut parts = signature_header.splitn(2, |&b| b == b'=');
        let algo = parts.next().unwrap_or_default();
        let signature = parts.next().unwrap_or_default();

        let timestamp = headers.get(HEADER_TIMESTAMP, None).unwrap_or_default();
        let digits = !timestamp.is_empty() && timestamp.as_bytes().iter().all(u8::is_ascii_digit);
        if self.timestamp_tolerance > 0
            && (!digits
                || (self.clock.time() - ops::to_int(&Value::String(timestamp.clone()))).abs()
                    > self.timestamp_tolerance)
        {
            return Err(
                Exception::reject(406, "Timestamp is outside the tolerance window.").into(),
            );
        }

        let mut data = headers
            .get(HEADER_ID, None)
            .unwrap_or_default()
            .as_bytes()
            .to_vec();
        data.push(b'.');
        data.extend_from_slice(
            headers
                .get(HEADER_EVENT, None)
                .unwrap_or_default()
                .as_bytes(),
        );
        data.push(b'.');
        data.extend_from_slice(timestamp.as_bytes());

        if b"sha256" != algo
            || !hash_equals(&hash_hmac("sha256", &data, secret.as_bytes())?, signature)
        {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for MailomatRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
            Arc::new(HeaderRequestMatcher::new([
                HEADER_EVENT,
                HEADER_TIMESTAMP,
                HEADER_ID,
                HEADER_SIGNATURE,
            ])),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if secret.is_empty() {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        self.validate_signature(request.headers(), secret)?;

        let content = request.to_array()?;
        let value = Value::Array(content.clone());

        if !isset(&value, "id")
            || !isset(&value, "eventType")
            || !isset(&value, "occurredAt")
            || !isset(&value, "messageId")
            || !isset(&value, "recipient")
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        match self.converter.convert(&content) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
