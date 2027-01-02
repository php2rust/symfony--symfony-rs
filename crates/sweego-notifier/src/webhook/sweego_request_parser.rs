//! Port of Symfony\Component\Notifier\Bridge\Sweego\Webhook\SweegoRequestParser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-notifier Webhook/SweegoRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value, base64, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::header_request_matcher::HeaderRequestMatcher;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_notifier::transport::http_support::{at, text};
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{AbstractRequestParser, Parsed, RequestClock, SharedClock};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

/// `Symfony\Component\Notifier\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException";

/// `TIMESTAMP_TOLERANCE`.
const TIMESTAMP_TOLERANCE: i64 = 300;

/// `final class SweegoRequestParser extends AbstractRequestParser`.
///
/// See <https://learn.sweego.io/docs/webhooks/sms_events>.
#[derive(Clone, Debug, Default)]
pub struct SweegoRequestParser {
    clock: RequestClock,
}

/// `$request->headers->get($name)`.
fn header(request: &Request, name: &str) -> Option<PhpString> {
    request.headers().get(name, None)
}

/// `isset($payload[$key])`: set and not `null`.
fn isset(payload: &php2rs_compatibility_tools::value::PhpArray, key: &str) -> bool {
    !at(payload, key).is_null()
}

impl SweegoRequestParser {
    /// `new SweegoRequestParser()`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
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

        let computed_signature = base64::encode(&hash_hmac_binary(
            "sha256",
            &content_to_sign,
            &base64::decode(secret.as_bytes()),
        )?);

        let signature = header(request, "webhook-signature").unwrap_or_default();
        if !hash_equals(computed_signature.as_bytes(), signature.as_bytes()) {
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
        if secret.is_empty() || secret == "0" {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                symfony_notifier::Error::invalid_argument(message),
            ));
        }

        self.validate_signature(request, secret)?;

        let payload = request.to_array()?;

        if !isset(&payload, "event_type")
            || !isset(&payload, "swg_uid")
            || !isset(&payload, "phone_number")
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        let name = match at(&payload, "event_type") {
            Value::String(event_type) if event_type.as_bytes() == b"sms_sent" => {
                SmsEvent::DELIVERED
            }
            Value::String(event_type) if event_type.as_bytes() == b"sms_undelivered" => {
                SmsEvent::FAILED
            }
            Value::String(event_type) if event_type.as_bytes() == b"sms_clicked" => {
                SmsEvent::CLICKED
            }
            Value::String(event_type) if event_type.as_bytes() == b"sms_stop" => {
                SmsEvent::UNSUBSCRIBED
            }
            _ => {
                return Err(Exception::reject(
                    406,
                    format!(
                        "Unsupported event \"{}\".",
                        text(at(&payload, "event_type"))
                    ),
                )
                .into());
            }
        };

        let id = text(at(&payload, "swg_uid"));
        let phone_number = text(at(&payload, "phone_number"));
        let mut event = SmsEvent::new(name, &id, payload);
        event.set_recipient_phone(&phone_number);

        Ok(Some(Parsed::Event(Event::Sms(event))))
    }
}
