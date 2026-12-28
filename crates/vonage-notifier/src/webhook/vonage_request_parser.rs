//! Port of Symfony\Component\Notifier\Bridge\Vonage\Webhook\VonageRequestParser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/vonage-notifier Webhook/VonageRequestParser.php

use std::fmt::Write as _;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, ops};
use sha2::{Digest, Sha256};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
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

/// `final class VonageRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default)]
pub struct VonageRequestParser {
    clock: RequestClock,
}

/// `hash('sha256', $data)`.
fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// `base64EncodeUrl($string)`.
fn base64_encode_url(string: &[u8]) -> String {
    base64::encode(string)
        .replace('+', "-")
        .replace('/', "_")
        .replace('=', "")
}

/// A `406` `RejectWebhookException`.
fn reject(message: &str) -> Error {
    Exception::reject(406, message).into()
}

impl VonageRequestParser {
    /// `new VonageRequestParser()`.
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

    /// `validateSignature($jwt, $secret)`: the claims of the token.
    fn validate_signature(&self, jwt: &[u8], secret: &str) -> Result<PhpArray> {
        let token_parts: Vec<&[u8]> = jwt.split(|&b| b == b'.').collect();
        let [header, payload, signature] = token_parts[..] else {
            return Err(reject("Signature is wrong."));
        };

        let signed = [header, b".".as_slice(), payload].concat();
        let expected = base64_encode_url(&hash_hmac_binary("sha256", &signed, secret.as_bytes())?);
        if !hash_equals(expected.as_bytes(), signature) {
            return Err(reject("Signature is wrong."));
        }

        let decoded: Vec<u8> = payload
            .iter()
            .map(|&b| match b {
                b'-' => b'+',
                b'_' => b'/',
                b => b,
            })
            .collect();
        let claims = php2rs_compatibility_tools::value::json::decode_assoc(
            &base64::decode(&decoded),
            512,
            false,
        );
        let Ok(Value::Array(claims)) = claims else {
            return Err(reject("Signature is wrong."));
        };

        let iat = match at(&claims, "iat") {
            Value::Null => 0,
            iat => ops::to_int(iat),
        };
        if (self.clock.time() - iat).abs() > TIMESTAMP_TOLERANCE {
            return Err(reject("Timestamp is outside the allowed time window."));
        }

        Ok(claims)
    }
}

impl AbstractRequestParser for VonageRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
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

        // Signed webhooks: https://developer.vonage.com/en/getting-started/concepts/webhooks#validating-signed-webhooks
        if !request.headers().has("Authorization") {
            return Err(reject("Missing \"Authorization\" header."));
        }
        let authorization = request
            .headers()
            .get("Authorization", None)
            .unwrap_or_default();
        let jwt = authorization
            .as_bytes()
            .get("Bearer ".len()..)
            .unwrap_or_default();
        let claims = self.validate_signature(jwt, secret)?;

        let content = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        let Value::String(payload_hash) = at(&claims, "payload_hash") else {
            return Err(reject("Payload hash is wrong."));
        };
        if !hash_equals(
            sha256_hex(content.as_bytes()).as_bytes(),
            payload_hash.as_bytes(),
        ) {
            return Err(reject("Payload hash is wrong."));
        }

        // Statuses: https://developer.vonage.com/en/api/messages-olympus#message-status
        let payload = request.to_array()?;
        if ["status", "message_uuid", "to", "channel"]
            .iter()
            .any(|key| at(&payload, key).is_null())
        {
            return Err(reject("Payload is malformed."));
        }

        if !at(&payload, "channel").identical(&Value::from("sms")) {
            return Err(reject(&format!(
                "Unsupported channel \"{}\".",
                text(at(&payload, "channel"))
            )));
        }

        let status = match at(&payload, "status") {
            Value::String(status) => status.to_string_lossy().into_owned(),
            _ => String::new(),
        };
        let name = match status.as_str() {
            "delivered" => Some(SmsEvent::DELIVERED),
            "rejected" | "undeliverable" => Some(SmsEvent::FAILED),
            "submitted" => None,
            _ => {
                return Err(reject(&format!(
                    "Unsupported event \"{}\".",
                    text(at(&payload, "status"))
                )));
            }
        };
        let Some(name) = name else {
            return Ok(None);
        };

        let id = text(at(&payload, "message_uuid"));
        let to = text(at(&payload, "to"));
        let mut event = SmsEvent::new(name, &id, payload);
        event.set_recipient_phone(&to);

        Ok(Some(Parsed::Event(Event::Sms(event))))
    }
}
