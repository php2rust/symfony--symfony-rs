//! Port of Symfony\Component\Mailer\Bridge\Mailgun\RemoteEvent\MailgunPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailgun-mailer RemoteEvent/MailgunPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value, ops};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `MAILGUN_SPECIFIC_DROPPED_CODES`.
const MAILGUN_SPECIFIC_DROPPED_CODES: [i64; 4] = [
    605, // Not delivering to previously bounced address
    606, // Not delivering to unsubscribed address
    607, // Not delivering to a user who marked your messages as spam
    625, // Poor mailing list quality
];

/// `final class MailgunPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailgunPayloadConverter;

/// `matchFailedEvent($payload)`.
fn match_failed_event(payload: &PhpArray) -> &'static str {
    if text(at(payload, "severity")) == "temporary" {
        return MailerDeliveryEvent::DEFERRED;
    }
    // in_array(..., true): an int code only
    if let Value::Int(code) = get(at(payload, "delivery-status"), "code")
        && MAILGUN_SPECIFIC_DROPPED_CODES.contains(code)
    {
        return MailerDeliveryEvent::DROPPED;
    }

    MailerDeliveryEvent::BOUNCE
}

/// `getReason($payload)`: the first of the delivery status description and
/// message and the reason that is not `''`.
fn get_reason(payload: &PhpArray) -> String {
    let status = at(payload, "delivery-status");
    [
        get(status, "description"),
        get(status, "message"),
        at(payload, "reason"),
    ]
    .into_iter()
    .find(|value| !value.is_null() && !matches!(value, Value::String(s) if s.as_bytes().is_empty()))
    .map_or_else(String::new, text)
}

/// `$payload[$key] ?? []` as an array.
fn array_or_empty(payload: &PhpArray, key: &str) -> PhpArray {
    match at(payload, key) {
        Value::Array(array) => array.clone(),
        _ => PhpArray::new(),
    }
}

impl PayloadConverterInterface for MailgunPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_name = text(at(payload, "event"));
        let id = text(at(payload, "id"));
        let mut event: Event = match event_name.as_str() {
            "accepted" | "rejected" | "delivered" | "failed" | "blocked" => {
                let name = match event_name.as_str() {
                    "accepted" => MailerDeliveryEvent::RECEIVED,
                    "rejected" | "blocked" => MailerDeliveryEvent::DROPPED,
                    "delivered" => MailerDeliveryEvent::DELIVERED,
                    _ => match_failed_event(payload),
                };

                let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
                // reason is only available on failed messages
                event.set_reason(get_reason(payload));
                event.into()
            }
            _ => {
                let name = match event_name.as_str() {
                    "clicked" => MailerEngagementEvent::CLICK,
                    "unsubscribed" => MailerEngagementEvent::UNSUBSCRIBE,
                    "opened" => MailerEngagementEvent::OPEN,
                    "complained" => MailerEngagementEvent::SPAM,
                    _ => {
                        return Err(Exception::new(
                            ExceptionClass::Parse,
                            format!("Unsupported event \"{event_name}\"."),
                        ));
                    }
                };
                MailerEngagementEvent::new(name, id, payload.clone()).into()
            }
        };

        // \sprintf('%.6F', $payload['timestamp'])
        let timestamp = format!("{:.6}", ops::to_float(at(payload, "timestamp")));
        let Ok(date) = DateTimeImmutable::create_from_format("U.u", &timestamp, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{timestamp}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "recipient")));
            mailer.set_metadata(array_or_empty(payload, "user-variables"));
            mailer.set_tags(array_or_empty(payload, "tags"));
        }

        Ok(event)
    }
}
