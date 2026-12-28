//! Port of Symfony\Component\Mailer\Bridge\Mailjet\RemoteEvent\MailjetPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailjet-mailer RemoteEvent/MailjetPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class MailjetPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailjetPayloadConverter;

impl MailjetPayloadConverter {
    /// `getReason($payload)`.
    fn get_reason(payload: &PhpArray) -> String {
        let reason = match at(payload, "smtp_reply") {
            Value::Null => at(payload, "error_related_to"),
            reason => reason,
        };
        text(reason)
    }
}

impl PayloadConverterInterface for MailjetPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_name = text(at(payload, "event"));
        let message_id = text(at(payload, "MessageID"));
        let mut event: Event = if ["bounce", "sent", "blocked"].contains(&event_name.as_str()) {
            let name = match event_name.as_str() {
                "bounce" => MailerDeliveryEvent::BOUNCE,
                "sent" => MailerDeliveryEvent::DELIVERED,
                _ => MailerDeliveryEvent::DROPPED,
            };

            let mut event = MailerDeliveryEvent::new(name, message_id, payload.clone());
            event.set_reason(Self::get_reason(payload));
            event.into()
        } else {
            let name = match event_name.as_str() {
                "click" => MailerEngagementEvent::CLICK,
                "open" => MailerEngagementEvent::OPEN,
                "spam" => MailerEngagementEvent::SPAM,
                "unsub" => MailerEngagementEvent::UNSUBSCRIBE,
                _ => {
                    return Err(Exception::new(
                        ExceptionClass::Parse,
                        format!("Unsupported event \"{event_name}\"."),
                    ));
                }
            };
            MailerEngagementEvent::new(name, message_id, payload.clone()).into()
        };

        let time = text(at(payload, "time"));
        let Ok(date) = DateTimeImmutable::create_from_format("U", &time, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{time}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "email")));

            let custom_id = at(payload, "CustomID");
            if !custom_id.is_null() {
                mailer.set_tags(PhpArray::list([custom_id.clone()]));
            }

            let event_payload = at(payload, "Payload");
            if !event_payload.is_null() {
                let mut metadata = PhpArray::new();
                metadata.insert("Payload", event_payload.clone());
                mailer.set_metadata(metadata);
            }
        }

        Ok(event)
    }
}
