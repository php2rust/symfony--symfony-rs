//! Port of Symfony\Component\Mailer\Bridge\Sendgrid\RemoteEvent\SendgridPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sendgrid-mailer RemoteEvent/SendgridPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class SendgridPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SendgridPayloadConverter;

impl PayloadConverterInterface for SendgridPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_name = text(at(payload, "event"));
        // $payload['sg_message_id'] ?? $payload['sg_event_id']
        let id = text(match at(payload, "sg_message_id") {
            Value::Null => at(payload, "sg_event_id"),
            id => id,
        });
        let mut event: Event = if ["processed", "delivered", "bounce", "dropped", "deferred"]
            .contains(&event_name.as_str())
        {
            let name = match event_name.as_str() {
                "processed" => MailerDeliveryEvent::RECEIVED,
                "delivered" => MailerDeliveryEvent::DELIVERED,
                "dropped" => MailerDeliveryEvent::DROPPED,
                "deferred" => MailerDeliveryEvent::DEFERRED,
                _ => MailerDeliveryEvent::BOUNCE,
            };
            let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
            event.set_reason(text(at(payload, "reason")));
            event.into()
        } else {
            let name = match event_name.as_str() {
                "click" => MailerEngagementEvent::CLICK,
                "unsubscribe" => MailerEngagementEvent::UNSUBSCRIBE,
                "open" => MailerEngagementEvent::OPEN,
                "spamreport" => MailerEngagementEvent::SPAM,
                _ => {
                    return Err(Exception::new(
                        ExceptionClass::Parse,
                        format!("Unsupported event \"{event_name}\"."),
                    ));
                }
            };
            MailerEngagementEvent::new(name, id, payload.clone()).into()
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
            mailer.set_metadata(PhpArray::new());
            // (array) ($payload['category'] ?? [])
            mailer.set_tags(match at(payload, "category") {
                Value::Null => PhpArray::new(),
                Value::Array(categories) => categories.clone(),
                category => PhpArray::list([category.clone()]),
            });
        }

        Ok(event)
    }
}
