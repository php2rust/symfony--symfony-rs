//! Port of Symfony\Component\Notifier\Bridge\Lox24\Webhook\Lox24RequestParser.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/lox24-notifier Webhook/Lox24RequestParser.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::{Key, PhpArray, Value};
use symfony_http_foundation::chain_request_matcher::ChainRequestMatcher;
use symfony_http_foundation::exception::Class as HttpClass;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::request_matcher::is_json_request_matcher::IsJsonRequestMatcher;
use symfony_http_foundation::request_matcher::method_request_matcher::MethodRequestMatcher;
use symfony_http_foundation::request_matcher_interface::RequestMatcherInterface;
use symfony_remote_event::event::SmsEvent;
use symfony_remote_event::{Event, RemoteEvent};
use symfony_webhook::client::{AbstractRequestParser, Parsed};
use symfony_webhook::hash::hash_equals;
use symfony_webhook::{Exception, Result};

/// `final class Lox24RequestParser extends AbstractRequestParser`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Lox24RequestParser;

/// `$array[$key] ?? null`.
fn at<'a>(array: &'a PhpArray, key: &str) -> &'a Value {
    array.get(&Key::from(key)).unwrap_or(&Value::Null)
}

/// `(string) $value`.
fn string(value: &Value) -> String {
    php2rs_compatibility_tools::value::ops::to_string(value)
        .map_or_default(|value| value.to_string_lossy().into_owned())
}

/// `new RejectWebhookException(406, $message)`.
fn reject(message: impl Into<String>) -> symfony_webhook::Error {
    Exception::reject(406, message).into()
}

impl Lox24RequestParser {
    /// `createEventFromPayload($eventName, $data, $payload)`.
    fn create_event_from_payload(
        event_name: &str,
        data: &PhpArray,
        payload: &PhpArray,
    ) -> Result<Option<Event>> {
        match event_name {
            "sms.delivery" | "sms.delivery.dryrun" => Self::create_delivery_event(data, payload),
            _ => Ok(Some(Event::Remote(RemoteEvent::new(
                event_name,
                string(at(payload, "id")),
                payload.clone(),
            )))),
        }
    }

    /// `createDeliveryEvent($data, $payload)`.
    fn create_delivery_event(data: &PhpArray, payload: &PhpArray) -> Result<Option<Event>> {
        if at(data, "id").is_null() {
            return Err(reject(
                "The required field \"id\" is missing from the delivery event payload.",
            ));
        }

        let status_code = at(data, "status_code");
        let dlr_code = at(data, "dlr_code");

        if !dlr_code.is_null() {
            return Ok(Self::create_event_from_dlr_code(
                php2rs_compatibility_tools::value::ops::to_int(dlr_code),
                data,
                payload,
            ));
        }
        if !status_code.is_null() {
            return Ok(Self::create_event_from_status_code(
                php2rs_compatibility_tools::value::ops::to_int(status_code),
                data,
                payload,
            ));
        }

        Err(reject(
            "The required field \"status_code\" or \"dlr_code\" is missing from the delivery event payload.",
        ))
    }

    /// `createEventFromDlrCode($dlrCode, $data, $payload)`.
    fn create_event_from_dlr_code(
        dlr_code: i64,
        data: &PhpArray,
        payload: &PhpArray,
    ) -> Option<Event> {
        let event_type = match dlr_code {
            0 | 2 | 4 => return None,
            1 => SmsEvent::DELIVERED,
            _ => SmsEvent::FAILED,
        };

        Some(Self::sms_event(event_type, data, payload))
    }

    /// `createEventFromStatusCode($statusCode, $data, $payload)`.
    fn create_event_from_status_code(
        status_code: i64,
        data: &PhpArray,
        payload: &PhpArray,
    ) -> Option<Event> {
        if 0 == status_code {
            return None;
        }

        let event_type = match status_code {
            100 => SmsEvent::DELIVERED,
            _ => SmsEvent::FAILED,
        };

        Some(Self::sms_event(event_type, data, payload))
    }

    /// `new SmsEvent($eventType, $data['id'], $payload)`.
    fn sms_event(event_type: &str, data: &PhpArray, payload: &PhpArray) -> Event {
        let id = string(at(data, "id"));
        Event::Sms(SmsEvent::new(event_type, id, payload.clone()))
    }
}

impl AbstractRequestParser for Lox24RequestParser {
    fn get_request_matcher(&self) -> Arc<dyn RequestMatcherInterface> {
        Arc::new(ChainRequestMatcher::new([
            Arc::new(MethodRequestMatcher::new(["POST"])) as Arc<dyn RequestMatcherInterface>,
            Arc::new(IsJsonRequestMatcher),
        ]))
    }

    fn do_parse(&self, request: &mut Request, secret: &str) -> Result<Option<Parsed>> {
        if !secret.is_empty() {
            let provided = request.headers().get("X-LOX24-Token", None);
            if !provided.is_some_and(|provided| hash_equals(secret.as_bytes(), provided.as_bytes()))
            {
                return Err(Exception::reject(406, "Invalid or missing webhook token.").into());
            }
        }

        let payload = match request.to_array() {
            Ok(payload) => payload,
            Err(error) if error.class() == HttpClass::Json => {
                return Err(reject("The payload must be a JSON object."));
            }
            Err(error) => return Err(error.into()),
        };

        let name = at(&payload, "name");
        let data = at(&payload, "data");
        let id = at(&payload, "id");

        let missing_fields: Vec<&str> = [("id", id), ("name", name), ("data", data)]
            .into_iter()
            .filter(|(_, value)| !value.is_truthy())
            .map(|(field, _)| field)
            .collect();

        if !missing_fields.is_empty() {
            return Err(reject(format!(
                "The required fields \"{}\" are missing from the payload.",
                missing_fields.join("\", \"")
            )));
        }

        let Value::Array(data) = data else {
            return Err(reject("The \"data\" field must be an array."));
        };

        let name = string(name);
        Ok(Self::create_event_from_payload(&name, data, &payload)?.map(Parsed::Event))
    }
}
