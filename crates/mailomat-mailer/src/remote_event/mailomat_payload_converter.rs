//! Port of Symfony\Component\Mailer\Bridge\Mailomat\RemoteEvent\MailomatPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailomat-mailer RemoteEvent/MailomatPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class MailomatPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailomatPayloadConverter;

impl PayloadConverterInterface for MailomatPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "eventType"));
        let id = text(at(payload, "id"));
        let mut event: Event = match event_type.as_str() {
            "accepted" | "not_accepted" | "delivered" | "failure_tmp" | "failure_perm" => {
                let name = match event_type.as_str() {
                    "accepted" => MailerDeliveryEvent::RECEIVED,
                    "not_accepted" => MailerDeliveryEvent::DROPPED,
                    "delivered" => MailerDeliveryEvent::DELIVERED,
                    "failure_tmp" => MailerDeliveryEvent::DEFERRED,
                    _ => MailerDeliveryEvent::BOUNCE,
                };
                let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
                let reason = get(at(payload, "payload"), "reason");
                if !reason.is_null() {
                    event.set_reason(text(reason));
                }
                event.into()
            }
            _ => {
                let name = match event_type.as_str() {
                    "opened" => MailerEngagementEvent::OPEN,
                    "clicked" => MailerEngagementEvent::CLICK,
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

        let occurred_at = text(at(payload, "occurredAt"));
        let Ok(occurred) =
            DateTimeImmutable::create_from_format("Y-m-d\\TH:i:sP", &occurred_at, None)
        else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{occurred_at}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(occurred);
            mailer.set_recipient_email(text(at(payload, "recipient")));
        }

        Ok(event)
    }
}
