//! Port of Symfony\Component\Mailer\Bridge\Resend\Webhook\ResendRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/resend-mailer Webhook/ResendRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value, base64, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::{HeaderBag, ResponseHeaderBag};
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::header_request_matcher::HeaderRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::ResendPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

/// `final class ResendRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct ResendRequestParser {
    converter: ResendPayloadConverter,
    clock: RequestClock,
}

/// `isset($array[$key])`: set and not `null`.
fn isset(value: &Value, key: &str) -> bool {
    !get(value, key).is_null()
}

impl ResendRequestParser {
    /// `new ResendRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: ResendPayloadConverter) -> Self {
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

    /// `validateSignature($payload, $headers, $secret)`.
    fn validate_signature(&self, payload: &[u8], headers: &HeaderBag, secret: &str) -> Result<()> {
        let secret = Self::decode_secret(secret);
        let message_id = headers.get("svix-id", None).unwrap_or_default();
        let message_timestamp = ops::to_int(&Value::String(
            headers.get("svix-timestamp", None).unwrap_or_default(),
        ));
        let message_signature = headers.get("svix-signature", None).unwrap_or_default();

        if (self.clock.time() - message_timestamp).abs() > TIMESTAMP_TOLERANCE {
            return Err(
                Exception::reject(406, "Timestamp is outside the allowed time window.").into(),
            );
        }

        let expected_signature =
            Self::sign(&secret, message_id.as_bytes(), message_timestamp, payload)?;
        let mut signature_found = false;

        for versioned_signature in message_signature.as_bytes().split(|&b| b == b' ') {
            let mut parts = versioned_signature.splitn(2, |&b| b == b',');
            let version = parts.next().unwrap_or_default();
            let passed_signature = parts.next().unwrap_or_default();

            if b"v1" != version {
                continue;
            }

            if hash_equals(expected_signature.as_bytes(), passed_signature) {
                signature_found = true;

                break;
            }
        }

        if !signature_found {
            return Err(Exception::reject(
                406,
                "No signatures found matching the expected signature.",
            )
            .into());
        }
        Ok(())
    }

    /// `explode(',', sign($secret, $messageId, $timestamp, $payload), 2)[1]`:
    /// the signature without its `v1,` version.
    fn sign(secret: &[u8], message_id: &[u8], timestamp: i64, payload: &[u8]) -> Result<String> {
        let mut to_sign = message_id.to_vec();
        to_sign.push(b'.');
        to_sign.extend_from_slice(timestamp.to_string().as_bytes());
        to_sign.push(b'.');
        to_sign.extend_from_slice(payload);
        Ok(base64::encode(&hash_hmac_binary(
            "sha256", &to_sign, secret,
        )?))
    }

    /// `decodeSecret($secret)`.
    fn decode_secret(secret: &str) -> Vec<u8> {
        let secret = secret.strip_prefix("whsec_").unwrap_or(secret);

        base64::decode(secret.as_bytes())
    }
}

impl AbstractRequestParser for ResendRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
            Arc::new(HeaderRequestMatcher::new([
                "svix-id",
                "svix-timestamp",
                "svix-signature",
            ])),
        ]))
    }

    /// Resend sends the events again when the status code is not 200.
    fn create_successful_response(&self, _request: Option<&Request>) -> Result<Response> {
        Ok(Response::new(Some(""), 200, ResponseHeaderBag::empty())?)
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

        let content = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        self.validate_signature(content.as_bytes(), request.headers(), secret)?;

        let content = request.to_array()?;
        let value = Value::Array(content.clone());
        let data = get(&value, "data");

        if !isset(&value, "type")
            || !isset(&value, "created_at")
            || !isset(&value, "data")
            || !isset(data, "created_at")
            || !isset(data, "email_id")
            || !isset(data, "from")
            || !isset(data, "to")
            || !isset(data, "subject")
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
