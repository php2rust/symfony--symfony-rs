//! Port of Symfony\Component\Mailer\Bridge\Scaleway\RemoteEvent\ScalewayPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scaleway-mailer RemoteEvent/ScalewayPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class ScalewayPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScalewayPayloadConverter;

/// `new ParseException($message)`.
fn parse_exception(message: impl Into<String>) -> Exception {
    Exception::new(ExceptionClass::Parse, message)
}

/// The first of `keys` that is set, as a string.
fn first(payload: &PhpArray, keys: &[&str]) -> Option<String> {
    keys.iter()
        .map(|key| at(payload, key))
        .find(|value| !value.is_null())
        .map(text)
}

impl PayloadConverterInterface for ScalewayPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let id = first(payload, &["email_id", "id"])
            .ok_or_else(|| parse_exception("Missing event identifier."))?;
        let event_type = text(at(payload, "type"));

        let mut event: Event = if event_type == "email_spam" {
            MailerEngagementEvent::new(MailerEngagementEvent::SPAM, id, payload.clone()).into()
        } else {
            let (name, has_reason) = match event_type.as_str() {
                "email_queued" => (MailerDeliveryEvent::RECEIVED, false),
                "email_delivered" => (MailerDeliveryEvent::DELIVERED, false),
                "email_deferred" => (MailerDeliveryEvent::DEFERRED, true),
                "email_dropped" | "email_mailbox_not_found" => (MailerDeliveryEvent::BOUNCE, true),
                "email_blocklisted" => (MailerDeliveryEvent::DROPPED, true),
                _ => {
                    return Err(parse_exception(format!(
                        "Unsupported event \"{event_type}\"."
                    )));
                }
            };
            let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
            if has_reason {
                event.set_reason(
                    first(
                        payload,
                        &["blocklist_reason", "email_response_message", "email_error"],
                    )
                    .unwrap_or_default(),
                );
            }
            event.into()
        };

        let created_at = at(payload, "created_at");
        if !created_at.is_truthy() {
            return Err(parse_exception("Missing \"created_at\" field."));
        }
        let created_at = text(created_at);
        let date = DateTimeImmutable::new(&created_at, None)
            .map_err(|_| parse_exception(format!("Invalid date \"{created_at}\".")))?;

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            if let Some(recipient) = first(payload, &["email_to"]) {
                mailer.set_recipient_email(recipient);
            }
        }

        Ok(event)
    }
}
