//! Port of Symfony\Component\Notifier\Bridge\Twilio\Webhook\TwilioRequestParser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/twilio-notifier Webhook/TwilioRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value, base64, ops};
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_notifier::transport::http_support::{at, text};
use symfony_remote_event::Event;
use symfony_remote_event::event::SmsEvent;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

/// `Symfony\Component\Notifier\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Notifier\\Exception\\InvalidArgumentException";

/// `final class TwilioRequestParser extends AbstractRequestParser`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TwilioRequestParser;

/// `(string) $value` as bytes.
fn bytes_of(value: &Value) -> Vec<u8> {
    ops::to_string(value).map_or_else(|_| Vec::new(), |s| s.as_bytes().to_vec())
}

impl TwilioRequestParser {
    /// `verifySignature($request, $payload, $secret)`: validates the
    /// `X-Twilio-Signature` header against the documented scheme:
    /// HMAC-SHA1 over the full request URL concatenated with the POST
    /// parameters sorted by key (`key1.value1.key2.value2...`), then
    /// base64-encoded.
    ///
    /// See <https://www.twilio.com/docs/usage/webhooks/webhooks-security>.
    fn verify_signature(request: &mut Request, payload: &PhpArray, secret: &str) -> Result<()> {
        let signature = request
            .headers()
            .get("X-Twilio-Signature", None)
            .filter(|signature| !signature.is_empty() && signature.as_bytes() != b"0");
        let Some(signature) = signature else {
            return Err(Exception::reject(406, "Missing signature header.").into());
        };

        let mut payload = payload.clone();
        payload.ksort();
        // the query string must be signed as sent, getUri() would normalize it
        let mut data = request.get_scheme_and_http_host()?.as_bytes().to_vec();
        data.extend_from_slice(request.get_base_url()?.as_bytes());
        data.extend_from_slice(request.get_path_info()?.as_bytes());
        let query_string = bytes_of(&request.server().get("QUERY_STRING", Value::Null));
        if !query_string.is_empty() {
            data.push(b'?');
            data.extend_from_slice(&query_string);
        }
        for (key, value) in payload.iter() {
            match key {
                Key::Int(key) => data.extend_from_slice(key.to_string().as_bytes()),
                Key::Str(key) => data.extend_from_slice(key.as_bytes()),
            }
            data.extend_from_slice(&bytes_of(value));
        }

        let expected = base64::encode(&hash_hmac_binary("sha1", &data, secret.as_bytes())?);

        if !hash_equals(expected.as_bytes(), signature.as_bytes()) {
            return Err(Exception::reject(406, "Signature is invalid.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for TwilioRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(MethodRequestMatcher::new(["POST"]))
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

        // Statuses: https://www.twilio.com/docs/sms/api/message-resource#message-status-values
        // Payload examples: https://www.twilio.com/docs/sms/outbound-message-logging
        let payload = request.request().all().clone();
        if at(&payload, "MessageStatus").is_null()
            || at(&payload, "MessageSid").is_null()
            || at(&payload, "To").is_null()
        {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        }

        Self::verify_signature(request, &payload, secret)?;

        let status = match at(&payload, "MessageStatus") {
            Value::String(status) => status.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        let name = match status.as_str() {
            "delivered" => Some(SmsEvent::DELIVERED),
            "failed" | "undelivered" => Some(SmsEvent::FAILED),
            "accepted" | "queued" | "sending" | "sent" | "canceled" | "receiving" | "received"
            | "scheduled" => None,
            _ => {
                return Err(Exception::reject(
                    406,
                    format!(
                        "Unsupported event \"{}\".",
                        text(at(&payload, "MessageStatus"))
                    ),
                )
                .into());
            }
        };
        let Some(name) = name else {
            return Ok(None);
        };
        let id = text(at(&payload, "MessageSid"));
        let to = text(at(&payload, "To"));
        let mut event = SmsEvent::new(name, &id, payload);
        event.set_recipient_phone(&to);

        Ok(Some(Parsed::Event(Event::Sms(event))))
    }
}
