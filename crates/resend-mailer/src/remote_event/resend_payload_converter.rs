//! Port of Symfony\Component\Mailer\Bridge\Resend\RemoteEvent\ResendPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/resend-mailer RemoteEvent/ResendPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text, truncate_fraction};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class ResendPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResendPayloadConverter;

impl PayloadConverterInterface for ResendPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "type"));
        let data = at(payload, "data");
        let id = text(get(data, "email_id"));
        let mut event: Event = match event_type.as_str() {
            "email.sent"
            | "email.delivered"
            | "email.delivery_delayed"
            | "email.bounced"
            | "email.failed"
            | "email.suppressed" => {
                let name = match event_type.as_str() {
                    "email.sent" => MailerDeliveryEvent::RECEIVED,
                    "email.delivered" => MailerDeliveryEvent::DELIVERED,
                    "email.delivery_delayed" => MailerDeliveryEvent::DEFERRED,
                    "email.bounced" => MailerDeliveryEvent::BOUNCE,
                    _ => MailerDeliveryEvent::DROPPED,
                };

                let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
                event.set_reason(match event_type.as_str() {
                    "email.bounced" => text(get(get(data, "bounce"), "message")),
                    "email.failed" => text(get(get(data, "failed"), "reason")),
                    "email.suppressed" => text(get(get(data, "suppressed"), "message")),
                    _ => String::new(),
                });
                event.into()
            }
            _ => {
                let name = match event_type.as_str() {
                    "email.clicked" => MailerEngagementEvent::CLICK,
                    "email.opened" => MailerEngagementEvent::OPEN,
                    "email.complained" => MailerEngagementEvent::SPAM,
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

        let created_at = text(at(payload, "created_at"));
        // RFC 3339 allows any number of fraction digits, PHP parses up to 6
        let truncated = truncate_fraction(&created_at);
        let created = DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s.uP", &truncated, None)
            .or_else(|_| DateTimeImmutable::create_from_format("Y-m-d\\TH:i:sP", &truncated, None));
        let Ok(created) = created else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{created_at}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(created);
            let to = match get(data, "to") {
                Value::Array(to) => to.values().map(text).collect::<Vec<_>>().join(", "),
                other => text(other),
            };
            mailer.set_recipient_email(to);
            mailer.set_metadata(match data {
                Value::Array(data) => data.clone(),
                _ => PhpArray::new(),
            });
        }

        Ok(event)
    }
}
