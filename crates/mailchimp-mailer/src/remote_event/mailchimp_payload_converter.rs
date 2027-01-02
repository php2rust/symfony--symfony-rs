//! Port of Symfony\Component\Mailer\Bridge\Mailchimp\RemoteEvent\MailchimpPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailchimp-mailer RemoteEvent/MailchimpPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class MailchimpPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailchimpPayloadConverter;

/// An array value, `[]` for anything else.
fn array_of(value: &Value) -> PhpArray {
    match value {
        Value::Array(array) => array.clone(),
        _ => PhpArray::new(),
    }
}

impl MailchimpPayloadConverter {
    /// `getReason($payload)`: the reason of a failed message.
    fn get_reason(payload: &PhpArray) -> String {
        let msg = at(payload, "msg");
        let diag = get(msg, "diag");
        if !diag.is_null() {
            return text(diag);
        }
        let bounce_description = get(msg, "bounce_description");
        if !bounce_description.is_null() {
            return text(bounce_description);
        }
        if let Value::Array(smtp_events) = get(msg, "smtp_events")
            && !smtp_events.is_empty()
        {
            let reasons: Vec<String> = smtp_events
                .values()
                .map(|event| {
                    format!(
                        "type: {} diag: {}",
                        text(get(event, "type")),
                        text(get(event, "diag"))
                    )
                })
                .collect();

            // Return concatenated reasons or an empty string if no reasons found
            return reasons.join(" ");
        }

        String::new()
    }
}

impl PayloadConverterInterface for MailchimpPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "event"));
        let msg = at(payload, "msg");
        let id = text(get(msg, "_id"));
        let mut event: Event = match event_type.as_str() {
            "send" | "deferral" | "soft_bounce" | "hard_bounce" | "delivered" | "reject" => {
                let name = match event_type.as_str() {
                    "send" => MailerDeliveryEvent::RECEIVED,
                    "deferral" => MailerDeliveryEvent::DEFERRED,
                    "soft_bounce" | "hard_bounce" => MailerDeliveryEvent::BOUNCE,
                    "delivered" => MailerDeliveryEvent::DELIVERED,
                    _ => MailerDeliveryEvent::DROPPED,
                };
                let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
                // reason is only available on failed messages
                event.set_reason(Self::get_reason(payload));
                event.into()
            }
            _ => {
                let name = match event_type.as_str() {
                    "click" => MailerEngagementEvent::CLICK,
                    "open" => MailerEngagementEvent::OPEN,
                    "spam" => MailerEngagementEvent::SPAM,
                    "unsub" => MailerEngagementEvent::UNSUBSCRIBE,
                    _ => {
                        return Err(Exception::new(
                            ExceptionClass::Parse,
                            format!("Unsupported event \"{event_type}\"."),
                        ));
                    }
                };
                MailerEngagementEvent::new(name, id, payload.clone()).into()
            }
        };

        let ts = text(at(payload, "ts"));
        let Ok(date) = DateTimeImmutable::create_from_format("U", &ts, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{ts}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(get(msg, "email")));
            mailer.set_metadata(array_of(get(msg, "metadata")));
            mailer.set_tags(array_of(get(msg, "tags")));
        }

        Ok(event)
    }
}
