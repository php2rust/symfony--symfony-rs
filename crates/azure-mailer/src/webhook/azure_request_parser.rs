//! Port of Symfony\Component\Mailer\Bridge\Azure\Webhook\AzureRequestParser.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-mailer Webhook/AzureRequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_mailer::exception::Error as MailerError;
use symfony_mailer::transport::api_support::{get, text};
use symfony_remote_event::{Event, PayloadConverterInterface};
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Error, Exception, Result};

use crate::remote_event::AzurePayloadConverter;

/// `Symfony\Component\Mailer\Exception\InvalidArgumentException`.
const INVALID_ARGUMENT_EXCEPTION: &str =
    "Symfony\\Component\\Mailer\\Exception\\InvalidArgumentException";

/// `final class AzureRequestParser extends AbstractRequestParser`: Azure
/// Event Grid sends its events as a list, and the webhook's secret is the
/// `secret` query parameter of the endpoint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AzureRequestParser {
    converter: AzurePayloadConverter,
}

impl AzureRequestParser {
    /// `new AzureRequestParser($converter)`.
    #[must_use]
    pub const fn new(converter: AzurePayloadConverter) -> Self {
        Self { converter }
    }

    /// `parseEvent($event)`.
    fn parse_event(self, event: &Value) -> Result<Event> {
        // https://learn.microsoft.com/en-us/azure/event-grid/webhook-event-delivery
        if matches!(get(event, "eventType"), Value::String(event_type)
            if event_type.as_bytes() == b"Microsoft.EventGrid.SubscriptionValidationEvent")
        {
            return Err(Exception::reject(
                400,
                "Event Grid subscription validation is not supported, use the manual validation flow to register the endpoint.",
            )
            .into());
        }

        let payload = match event {
            Value::Array(payload)
                if !get(event, "eventType").is_null()
                    && !get(get(event, "data"), "messageId").is_null() =>
            {
                payload
            }
            _ => return Err(malformed()),
        };

        self.converter.convert(payload).map_err(|e| {
            Exception::reject(406, e.message())
                .with_previous(Arc::new(e))
                .into()
        })
    }
}

fn malformed() -> Error {
    Exception::reject(406, "Payload is malformed.").into()
}

impl AbstractRequestParser for AzureRequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        // !$secret
        if secret.is_empty() || secret == "0" {
            let message = "A non-empty secret is required.";
            return Err(Error::bridge(
                INVALID_ARGUMENT_EXCEPTION,
                message,
                MailerError::invalid_argument(message),
            ));
        }

        let given = request.query().get("secret", Value::Null)?;
        if !hash_equals(secret.as_bytes(), text(&given).as_bytes()) {
            return Err(Exception::reject(401, "Invalid secret.").into());
        }

        // Azure Event Grid sends events as an array
        let payload: PhpArray = request.to_array()?;
        if payload.get(&0.into()).is_none_or(Value::is_null) {
            return Err(malformed());
        }

        payload
            .values()
            .map(|event| self.parse_event(event))
            .collect::<Result<Vec<_>>>()
            .map(|events| Some(Parsed::List(events)))
    }
}
