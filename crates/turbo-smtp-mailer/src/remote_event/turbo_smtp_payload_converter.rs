//! Port of Symfony\Component\Mailer\Bridge\TurboSmtp\RemoteEvent\TurboSmtpPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/turbo-smtp-mailer RemoteEvent/TurboSmtpPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class TurboSmtpPayloadConverter implements
/// PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TurboSmtpPayloadConverter;

impl PayloadConverterInterface for TurboSmtpPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let given = text(at(payload, "status"));
        let status = given.to_ascii_lowercase();
        let id = text(at(payload, "mid"));
        let delivery = match status.as_str() {
            "processed" => Some(MailerDeliveryEvent::RECEIVED),
            "delivered" => Some(MailerDeliveryEvent::DELIVERED),
            "deferred" => Some(MailerDeliveryEvent::DEFERRED),
            "bounce" | "bounced" => Some(MailerDeliveryEvent::BOUNCE),
            "dropped" => Some(MailerDeliveryEvent::DROPPED),
            _ => None,
        };
        let mut event: Event = if let Some(name) = delivery {
            let mut event = MailerDeliveryEvent::new(name, id, payload.clone());
            // deferrals carry a plain string, drops and bounces an object
            // holding the response of the receiving server
            let reason = at(payload, "reason");
            event.set_reason(text(match reason {
                Value::Array(_) => get(reason, "response"),
                reason => reason,
            }));
            event.into()
        } else {
            let name = match status.as_str() {
                "open" | "opened" => MailerEngagementEvent::OPEN,
                "click" | "clicked" => MailerEngagementEvent::CLICK,
                "unsubscribe" | "unsubscribed" => MailerEngagementEvent::UNSUBSCRIBE,
                "report" | "spam" | "spam report" | "spamreport" => MailerEngagementEvent::SPAM,
                _ => {
                    return Err(Exception::new(
                        ExceptionClass::Parse,
                        format!("Unsupported event \"{given}\"."),
                    ));
                }
            };
            MailerEngagementEvent::new(name, id, payload.clone()).into()
        };

        let timestamp = text(match at(payload, "Timestamp") {
            Value::Null => at(payload, "timestamp"),
            timestamp => timestamp,
        });
        let Ok(date) = DateTimeImmutable::create_from_format("U", &timestamp, None) else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{timestamp}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "email")));
        }

        Ok(event)
    }
}
