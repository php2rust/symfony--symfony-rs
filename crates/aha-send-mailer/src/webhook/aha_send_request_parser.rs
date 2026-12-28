//! Port of Symfony\Component\Mailer\Bridge\AhaSend\Webhook\AhaSendRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer Webhook/AhaSendRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::numeric::{Number, numeric_value};
use php2rs_compatibility_tools::value::{PhpString, Value, base64};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::AhaSendPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

/// `final class AhaSendRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct AhaSendRequestParser {
    converter: AhaSendPayloadConverter,
    clock: RequestClock,
}

/// `empty($value)` of a header value: `""` and `"0"`.
fn empty(value: &[u8]) -> bool {
    matches!(value, b"" | b"0")
}

/// `isset($array[$key])`: set and not `null`.
fn isset(value: &Value, key: &str) -> bool {
    !get(value, key).is_null()
}

impl AhaSendRequestParser {
    /// `new AhaSendRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: AhaSendPayloadConverter) -> Self {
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

    /// `sign($eventID, $timestamp, $payload, $secret)`.
    fn sign(event_id: &[u8], timestamp: &[u8], payload: &[u8], secret: &str) -> Result<String> {
        let mut signature_payload = event_id.to_vec();
        signature_payload.push(b'.');
        signature_payload.extend_from_slice(timestamp);
        signature_payload.push(b'.');
        signature_payload.extend_from_slice(payload);
        // base64_encode(pack('H*', hash_hmac('sha256', ...)))
        let hash = hash_hmac_binary("sha256", &signature_payload, secret.as_bytes())?;

        Ok(format!("v1,{}", base64::encode(&hash)))
    }
}

impl AbstractRequestParser for AhaSendRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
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

        let event_id = request.headers().get("webhook-id", None);
        let signature = request.headers().get("webhook-signature", None);
        let timestamp = request.headers().get("webhook-timestamp", None);
        let (Some(event_id), Some(signature), Some(timestamp)) = (event_id, signature, timestamp)
        else {
            return Err(Exception::reject(406, "Signature is required.").into());
        };
        if empty(event_id.as_bytes()) || empty(signature.as_bytes()) || empty(timestamp.as_bytes())
        {
            return Err(Exception::reject(406, "Signature is required.").into());
        }
        // is_numeric(), not a float, (int) $timestamp == $timestamp and > 0
        let Some(Number::Int(seconds)) = numeric_value(timestamp.as_bytes()) else {
            return Err(Exception::reject(406, "Invalid timestamp.").into());
        };
        if seconds <= 0 {
            return Err(Exception::reject(406, "Invalid timestamp.").into());
        }
        if self.clock.time().saturating_sub(seconds).saturating_abs() > TIMESTAMP_TOLERANCE {
            return Err(
                Exception::reject(406, "Timestamp is outside the allowed time window.").into(),
            );
        }
        let content = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let expected_signature = Self::sign(
            event_id.as_bytes(),
            timestamp.as_bytes(),
            content.as_bytes(),
            secret,
        )?;
        if !hash_equals(expected_signature.as_bytes(), signature.as_bytes()) {
            return Err(Exception::reject(406, "Invalid signature").into());
        }
        let payload = request.to_array()?;
        let value = Value::Array(payload.clone());
        if !isset(&value, "type") || !isset(&value, "timestamp") || !isset(&value, "data") {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        match self.converter.convert(&payload) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
