//! Port of Symfony\Component\Mailer\Bridge\Sweego\Webhook\SweegoRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-mailer Webhook/SweegoRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value, base64, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::header_request_matcher::HeaderRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::SweegoPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

/// `final class SweegoRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct SweegoRequestParser {
    converter: SweegoPayloadConverter,
    clock: RequestClock,
}

/// `$request->headers->get($name)`.
fn header(request: &Request, name: &str) -> Option<PhpString> {
    request.headers().get(name, None)
}

/// PHP's truthiness of a header value (`null`, `''` and `'0'` are false).
fn truthy(value: Option<&PhpString>) -> bool {
    value.is_some_and(|v| !v.is_empty() && v.as_bytes() != b"0")
}

/// `isset($array[$key])`: set and not `null`.
fn isset(value: &Value, key: &str) -> bool {
    matches!(value, Value::Array(array) if array.get(&key.into()).is_some_and(|v| !v.is_null()))
}

impl SweegoRequestParser {
    /// `new SweegoRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: SweegoPayloadConverter) -> Self {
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

    /// `validateSignature($request, $secret)`.
    fn validate_signature(&self, request: &mut Request, secret: &str) -> Result<()> {
        let timestamp = header(request, "webhook-timestamp").unwrap_or_default();

        if (self.clock.time() - ops::to_int(&Value::String(timestamp.clone()))).abs()
            > TIMESTAMP_TOLERANCE
        {
            return Err(
                Exception::reject(403, "Timestamp is outside the allowed time window.").into(),
            );
        }

        let content = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let mut content_to_sign = header(request, "webhook-id")
            .unwrap_or_default()
            .as_bytes()
            .to_vec();
        content_to_sign.push(b'.');
        content_to_sign.extend_from_slice(timestamp.as_bytes());
        content_to_sign.push(b'.');
        content_to_sign.extend_from_slice(content.as_bytes());

        // see https://learn.sweego.io/docs/webhooks/webhook_signature
        let computed_signature = base64::encode(&hash_hmac_binary(
            "sha256",
            &content_to_sign,
            &base64::decode(secret.as_bytes()),
        )?);

        let signature = header(request, "webhook-signature").unwrap_or_default();
        if !hash_equals(signature.as_bytes(), computed_signature.as_bytes()) {
            return Err(Exception::reject(403, "Invalid signature.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for SweegoRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
            Arc::new(HeaderRequestMatcher::new([
                "webhook-id",
                "webhook-timestamp",
                "webhook-signature",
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

        if !truthy(header(request, "webhook-id").as_ref())
            || !truthy(header(request, "webhook-timestamp").as_ref())
            || !truthy(header(request, "webhook-signature").as_ref())
        {
            return Err(Exception::reject(406, "Signature is required.").into());
        }

        self.validate_signature(request, secret)?;

        let content = Value::Array(request.to_array()?);

        if !isset(&content, "event_type")
            || !isset(&content, "timestamp")
            || !isset(&content, "headers")
            || !isset(
                symfony_mailer::transport::api_support::get(&content, "headers"),
                "x-transaction-id",
            )
            || !isset(&content, "recipient")
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        let Value::Array(content) = content else {
            return Ok(None);
        };
        match self.converter.convert(&content) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
