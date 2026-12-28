//! Port of Symfony\Component\Mailer\Bridge\Mailtrap\RemoteEvent\MailtrapPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailtrap-mailer RemoteEvent/MailtrapPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class MailtrapPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailtrapPayloadConverter;

impl PayloadConverterInterface for MailtrapPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_name = text(at(payload, "event"));
        let r#type = match event_name.as_str() {
            "delivery" => MailerDeliveryEvent::DELIVERED,
            "open" => MailerEngagementEvent::OPEN,
            "click" => MailerEngagementEvent::CLICK,
            "unsubscribe" => MailerEngagementEvent::UNSUBSCRIBE,
            "spam" => MailerEngagementEvent::SPAM,
            "soft bounce" | "bounce" => MailerDeliveryEvent::BOUNCE,
            "suspension" | "reject" => MailerDeliveryEvent::DROPPED,
            _ => {
                return Err(Exception::new(
                    ExceptionClass::Parse,
                    format!("Unsupported event \"{event_name}\"."),
                ));
            }
        };

        let message_id = text(at(payload, "message_id"));
        let mut event: Event = if [
            MailerDeliveryEvent::DELIVERED,
            MailerDeliveryEvent::BOUNCE,
            MailerDeliveryEvent::DROPPED,
        ]
        .contains(&r#type)
        {
            let mut event = MailerDeliveryEvent::new(r#type, message_id, payload.clone());
            let reason = match at(payload, "reason") {
                Value::Null => at(payload, "response"),
                reason => reason,
            };
            event.set_reason(text(reason));
            event.into()
        } else {
            MailerEngagementEvent::new(r#type, message_id, payload.clone()).into()
        };

        let timestamp = text(at(payload, "timestamp"));
        let Ok(date) = DateTimeImmutable::create_from_format("U", &timestamp, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{timestamp}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "email")));

            let category = at(payload, "category");
            if !category.is_null() {
                mailer.set_tags(PhpArray::list([category.clone()]));
            }

            if let Value::Array(custom_variables) = at(payload, "custom_variables") {
                mailer.set_metadata(custom_variables.clone());
            }
        }

        Ok(event)
    }
}
