//! Port of Symfony\Component\Mailer\Bridge\Brevo\RemoteEvent\BrevoPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/brevo-mailer RemoteEvent/BrevoPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class BrevoPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrevoPayloadConverter;

impl PayloadConverterInterface for BrevoPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let id = match at(payload, "message-id") {
            Value::Null => text(at(payload, "camp_id")),
            id => text(id),
        };
        let event_name = text(at(payload, "event"));

        let mut event: Event = match event_name.as_str() {
            "request" | "deferred" | "delivered" | "soft_bounce" | "hard_bounce"
            | "invalid_email" | "blocked" | "error" => {
                let name = match event_name.as_str() {
                    "request" => MailerDeliveryEvent::RECEIVED,
                    "deferred" => MailerDeliveryEvent::DEFERRED,
                    "delivered" => MailerDeliveryEvent::DELIVERED,
                    "soft_bounce" | "hard_bounce" => MailerDeliveryEvent::BOUNCE,
                    _ => MailerDeliveryEvent::DROPPED,
                };

                MailerDeliveryEvent::new(name, id, payload.clone()).into()
            }
            _ => {
                let name = match event_name.as_str() {
                    "click" => MailerEngagementEvent::CLICK,
                    "unsubscribed" | "unsubscribe" => MailerEngagementEvent::UNSUBSCRIBE,
                    "unique_opened" | "opened" | "proxy_open" | "unique_proxy_open" => {
                        MailerEngagementEvent::OPEN
                    }
                    "complaint" | "spam" => MailerEngagementEvent::SPAM,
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

        let ts_event = text(at(payload, "ts_event"));
        let Ok(date) = DateTimeImmutable::create_from_format("U", &ts_event, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{ts_event}\"."),
            ));
        };

        if let Event::MailerDelivery(delivery) = &mut event
            && [
                "deferred",
                "soft_bounce",
                "hard_bounce",
                "invalid_email",
                "blocked",
                "error",
            ]
            .contains(&event_name.as_str())
            && !at(payload, "reason").is_null()
        {
            delivery.set_reason(text(at(payload, "reason")));
        }

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "email")));

            if let Value::Array(tags) = at(payload, "tags") {
                mailer.set_tags(tags.clone());
            }
        }

        Ok(event)
    }
}
