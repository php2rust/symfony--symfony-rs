//! Port of Symfony\Component\Mailer\Bridge\MailerSend\Webhook\MailerSendRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer Webhook/MailerSendRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpString, Value};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::{ContentValue, Request};
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::{at, get};
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::{hash_equals, hash_hmac};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailerSendPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `final class MailerSendRequestParser extends AbstractRequestParser`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailerSendRequestParser {
    converter: MailerSendPayloadConverter,
}

/// `isset($value)`: set and not `null`.
fn isset(value: &Value) -> bool {
    !value.is_null()
}

impl MailerSendRequestParser {
    /// Fixed secret that is used by `MailerSend` when doing a webhook.test
    /// request.
    ///
    /// See <https://developers.mailersend.com/api/v1/webhooks.html#webhooks-overview>.
    pub const TEST_SECRET: &'static str = "test_Am3L1GuOIc4blLUuHqAPxxwkZaJyEk8G";

    /// `new MailerSendRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: MailerSendPayloadConverter) -> Self {
        Self { converter }
    }

    /// `validateSignature($signature, $payload, $secret)`.
    fn validate_signature(signature: &[u8], payload: &[u8], secret: &str) -> Result<()> {
        // see https://developers.mailersend.com/api/v1/webhooks.html#security
        let computed_signature = hash_hmac("sha256", payload, secret.as_bytes())?;

        if !hash_equals(signature, &computed_signature) {
            return Err(Exception::reject(406, "Signature is wrong.").into());
        }
        Ok(())
    }
}

impl AbstractRequestParser for MailerSendRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        let content = request.to_array()?;
        let data = at(&content, "data");

        let is_v1 = isset(get(get(get(data, "email"), "message"), "id"))
            && isset(get(get(get(data, "email"), "recipient"), "email"));
        let is_v2 = isset(get(data, "message_id"))
            && (isset(get(data, "recipient")) || isset(get(data, "email")));

        let event_type = at(&content, "type");
        let secret = if matches!(event_type, Value::String(t) if t.as_bytes() == b"webhook.test") {
            Self::TEST_SECRET
        } else if !isset(event_type) || (!is_v1 && !is_v2) {
            return Err(Exception::reject(406, "Payload is malformed.").into());
        } else {
            secret
        };

        if secret.is_empty() || secret == "0" {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        let signature = request.headers().get("Signature", None).unwrap_or_default();
        if signature.is_empty() || signature.as_bytes() == b"0" {
            return Err(Exception::reject(406, "Signature is required.").into());
        }

        let payload = match request.get_content(false)? {
            ContentValue::String(body) => body,
            ContentValue::Resource(stream) => PhpString::from(stream.contents()),
        };
        Self::validate_signature(signature.as_bytes(), payload.as_bytes(), secret)?;

        if Self::TEST_SECRET == secret {
            return Err(Exception::reject(202, "").into());
        }

        match self.converter.convert(&content) {
            Ok(event) => Ok(Some(Parsed::Event(event))),
            Err(e) => Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()),
        }
    }
}
