//! Port of Symfony\Component\Mailer\Bridge\AhaSend\RemoteEvent\AhaSendPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/aha-send-mailer RemoteEvent/AhaSendPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::PhpArray;
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

use crate::transport::without_angle_brackets;

/// `DateTimeImmutable::ATOM`.
const ATOM: &str = "Y-m-d\\TH:i:sP";

/// `final class AhaSendPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AhaSendPayloadConverter;

/// The `ParseException` of an event type the converter does not know.
fn unsupported(event_type: &str) -> Exception {
    Exception::new(
        ExceptionClass::Parse,
        format!("Unsupported event \"{event_type}\"."),
    )
}

impl PayloadConverterInterface for AhaSendPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "type"));
        let data = at(payload, "data");
        if get(data, "message_id_header").is_null() || get(data, "recipient").is_null() {
            return Err(Exception::new(
                ExceptionClass::Parse,
                "The payload is malformed.",
            ));
        }

        // Without its angle brackets, the Message-ID header is the ID of the
        // SentMessage, whether the email was sent through the v2 API or over
        // SMTP. "data.id" is AhaSend's own ID for the message, the "id" of the
        // v2 send response.
        let id = without_angle_brackets(&text(get(data, "message_id_header"))).to_owned();

        let mut event: Event =
            if ["message.clicked", "message.opened"].contains(&event_type.as_str()) {
                let name = if event_type == "message.clicked" {
                    MailerEngagementEvent::CLICK
                } else {
                    MailerEngagementEvent::OPEN
                };
                MailerEngagementEvent::new(name, id, payload.clone()).into()
            } else if event_type.starts_with("message.") {
                let name = match event_type.as_str() {
                    "message.reception" => MailerDeliveryEvent::RECEIVED,
                    "message.delivered" => MailerDeliveryEvent::DELIVERED,
                    "message.transient_error" => MailerDeliveryEvent::DEFERRED,
                    "message.failed" | "message.bounced" => MailerDeliveryEvent::BOUNCE,
                    "message.suppressed" => MailerDeliveryEvent::DROPPED,
                    _ => return Err(unsupported(&event_type)),
                };
                MailerDeliveryEvent::new(name, id, payload.clone()).into()
            } else {
                // suppressions and domain DNS problem webhooks. Ignore them for now.
                return Err(unsupported(&event_type));
            };

        // AhaSend sends timestamps with 9 decimal places for nanosecond precision,
        // truncate to 6 decimal places for microseconds.
        let timestamp = text(at(payload, "timestamp"));
        // substr($payload['timestamp'], 0, 26).'Z'
        let mut truncated = timestamp.as_bytes()[..timestamp.len().min(26)].to_vec();
        truncated.push(b'Z');
        let truncated = String::from_utf8_lossy(&truncated);
        let parsed = DateTimeImmutable::create_from_format(ATOM, &timestamp, None).or_else(|_| {
            DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s.uT", &truncated, None)
        });
        let Ok(event_date) = parsed else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{timestamp}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(event_date);
            mailer.set_recipient_email(text(get(data, "recipient")));
        }

        Ok(event)
    }
}
