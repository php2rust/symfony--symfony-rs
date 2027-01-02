//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\Webhook\MailchimpRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer Webhook/MailchimpRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value, base64, json, ops};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::header_bag::ResponseHeaderBag;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_http_foundation::response::Response;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::get;
use symfony_remote_event::PayloadConverterInterface;
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::{hash_equals, hash_hmac_binary};
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::MailchimpPayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `final class MailchimpRequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MailchimpRequestParser {
    converter: MailchimpPayloadConverter,
}

/// `(string) $value` of a scalar, as bytes.
fn bytes_of(value: &Value) -> Vec<u8> {
    ops::to_string(value).map_or_else(|_| Vec::new(), |s| s.as_bytes().to_vec())
}

/// `isset($value[$key])`: set and not `null`.
fn isset(value: &Value, key: impl Into<php2rs_compatibility_tools::value::Key>) -> bool {
    !get(value, key).is_null()
}

/// `new RejectWebhookException(200)`: a request without an event.
fn answered() -> Exception {
    Exception::reject(200, "")
}

impl MailchimpRequestParser {
    /// `new MailchimpRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: MailchimpPayloadConverter) -> Self {
        Self { converter }
    }

    /// `getWebhookUrl($request)`: Mandrill signs the webhook URL as
    /// configured, so the query string must be used as sent, not
    /// normalized.
    fn get_webhook_url(request: &mut Request) -> Result<Vec<u8>> {
        let mut url = request.get_scheme_and_http_host()?.as_bytes().to_vec();
        url.extend_from_slice(request.get_base_url()?.as_bytes());
        url.extend_from_slice(request.get_path_info()?.as_bytes());
        let query_string = request.server().get("QUERY_STRING", Value::from(""));
        if !query_string.is_null() {
            let query_string = bytes_of(&query_string);
            if !query_string.is_empty() {
                url.push(b'?');
                url.extend_from_slice(&query_string);
            }
        }

        Ok(url)
    }

    /// `validateSignature($content, $secret, $webhookUrl,
    /// $mandrillHeaderSignature)`.
    ///
    /// @see <https://mailchimp.com/developer/transactional/guides/track-respond-activity-webhooks/#authenticating-webhook-requests>
    fn validate_signature(
        content: &PhpArray,
        secret: &str,
        webhook_url: &[u8],
        mandrill_header_signature: Option<&[u8]>,
    ) -> Result<()> {
        let events = content.get(&"mandrill_events".into());
        let (Some(signature), Some(events)) =
            (mandrill_header_signature, events.filter(|v| !v.is_null()))
        else {
            return Err(Exception::reject(400, "Signature is wrong.").into());
        };

        // First add url to signedData.
        let mut signed_data = webhook_url.to_vec();
        // When no params is set we know it's a test and we set the key to test.
        let secret = if matches!(events, Value::String(s) if s.as_bytes() == b"[]") {
            "test-webhook"
        } else {
            secret
        };

        // Sort params and add to signed data.
        let mut content = content.clone();
        content.ksort();
        for (key, value) in content.iter() {
            // Add keys and values.
            signed_data.extend_from_slice(&key.bytes());
            match value {
                Value::Array(array) => signed_data.extend(Self::stringify_array(array)),
                value => signed_data.extend(bytes_of(value)),
            }
        }

        let expected = base64::encode(&hash_hmac_binary("sha1", &signed_data, secret.as_bytes())?);
        if !hash_equals(expected.as_bytes(), signature) {
            return Err(Exception::reject(400, "Signature is wrong.").into());
        }

        Ok(())
    }

    /// `stringifyArray($array)`: recursively converts an array to a string
    /// representation.
    fn stringify_array(array: &PhpArray) -> Vec<u8> {
        let mut array = array.clone();
        array.ksort();
        let mut result = Vec::new();
        for (key, value) in array.iter() {
            result.extend_from_slice(&key.bytes());
            match value {
                Value::Array(array) => result.extend(Self::stringify_array(array)),
                value => result.extend(bytes_of(value)),
            }
        }

        result
    }
}

impl AbstractRequestParser for MailchimpRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
        ]))
    }

    /// Mailchimp sends the events again when the status code is not 200.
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

        let content = request.request().all().clone();
        let Some(Value::String(events)) = content.get(&"mandrill_events".into()).cloned() else {
            return Err(Exception::reject(400, "Payload malformed.").into());
        };

        let webhook_url = Self::get_webhook_url(request)?;
        let signature = request.headers().get("X-Mandrill-Signature", None);
        Self::validate_signature(
            &content,
            secret,
            &webhook_url,
            signature.as_ref().map(PhpString::as_bytes),
        )?;

        // Mailchimp sends an empty array to verify the webhook URL is reachable.
        let events = json::decode_assoc(events.as_bytes(), 512, false).unwrap_or(Value::Null);
        if matches!(&events, Value::Array(array) if array.is_empty()) {
            return Err(answered().into());
        }
        let Value::Array(events) = events else {
            return Err(Exception::reject(400, "Payload malformed.").into());
        };

        let mut remote_events = Vec::new();
        let mut exception = None;
        let mut ignored = false;
        for event in events.values() {
            if !isset(event, "event") || !isset(get(event, "msg"), "_id") {
                // Sync events have a "type" but no "event", and "msg" can be empty for an old open or click.
                ignored = ignored || isset(event, "event") || isset(event, "type");

                continue;
            }
            let Value::Array(payload) = event else {
                continue;
            };

            match self.converter.convert(payload) {
                Ok(event) => remote_events.push(event),
                Err(e) => exception = exception.or(Some(e)),
            }
        }

        if !remote_events.is_empty() {
            return Ok(Some(Parsed::List(remote_events)));
        }

        if let Some(e) = exception {
            return Err(Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into());
        }

        // Mailchimp doesn't send the next batches until this one is answered with a 200.
        Err(if ignored {
            answered()
        } else {
            Exception::reject(400, "Payload malformed.")
        }
        .into())
    }
}
