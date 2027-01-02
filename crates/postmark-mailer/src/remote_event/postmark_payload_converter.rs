//! Port of Symfony\Component\Mailer\Bridge\Postmark\RemoteEvent\PostmarkPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/postmark-mailer RemoteEvent/PostmarkPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class PostmarkPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PostmarkPayloadConverter;

fn unsupported(record_type: &str) -> Exception {
    Exception::new(
        ExceptionClass::Parse,
        format!("Unsupported event \"{record_type}\"."),
    )
}

/// `DateTimeImmutable::createFromFormat('Y-m-d\TH:i:s.u?P', $date)`.
///
/// The php-date port refuses the `?` format character (any one byte), so
/// this does what it does here: `u` reads up to six digits after the
/// seconds, `?` skips the next byte, and `P` reads the rest.
fn seven_digit_microseconds(date: &str) -> Option<DateTimeImmutable> {
    // where the fraction starts in a date like 2022-09-02T14:29:19.1234567Z
    const FRACTION: usize = "2022-09-02T14:29:19.".len();
    let bytes = date.as_bytes();
    if bytes.get(FRACTION - 1) != Some(&b'.') {
        return None;
    }
    let digits = bytes[FRACTION..]
        .iter()
        .take(6)
        .take_while(|b| b.is_ascii_digit())
        .count();
    let skipped = FRACTION + digits;
    if digits == 0 || skipped >= bytes.len() {
        return None;
    }
    let mut without = bytes[..skipped].to_vec();
    without.extend_from_slice(&bytes[skipped + 1..]);
    let without = String::from_utf8(without).ok()?;
    DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s.uP", &without, None).ok()
}

impl PayloadConverterInterface for PostmarkPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let record_type = text(at(payload, "RecordType"));
        if record_type == "SubscriptionChange"
            && matches!(at(payload, "SuppressSending"), Value::Bool(false))
        {
            return Err(Exception::new(
                ExceptionClass::Parse,
                "Unsupported subscription reactivation.",
            ));
        }

        let message_id = text(at(payload, "MessageID"));
        let mut event: Event = match record_type.as_str() {
            "Delivery" | "Bounce" => {
                let name = if record_type == "Delivery" {
                    MailerDeliveryEvent::DELIVERED
                } else {
                    MailerDeliveryEvent::BOUNCE
                };
                let mut event = MailerDeliveryEvent::new(name, message_id, payload.clone());
                event.set_reason(text(at(payload, "Description")));
                event.into()
            }
            _ => {
                let name = match record_type.as_str() {
                    "Click" => MailerEngagementEvent::CLICK,
                    "SubscriptionChange" => MailerEngagementEvent::UNSUBSCRIBE,
                    "Open" => MailerEngagementEvent::OPEN,
                    "SpamComplaint" => MailerEngagementEvent::SPAM,
                    _ => return Err(unsupported(&record_type)),
                };
                MailerEngagementEvent::new(name, message_id, payload.clone()).into()
            }
        };
        let payload_date = text(at(
            payload,
            match record_type.as_str() {
                "Delivery" => "DeliveredAt",
                "Bounce" | "SpamComplaint" => "BouncedAt",
                "Click" | "Open" => "ReceivedAt",
                "SubscriptionChange" => "ChangedAt",
                _ => return Err(unsupported(&record_type)),
            },
        ));

        let date = [
            // \DateTimeInterface::ATOM
            "Y-m-d\\TH:i:sP",
            // microseconds, 6 digits
            "Y-m-d\\TH:i:s.uP",
        ]
        .into_iter()
        .find_map(|format| DateTimeImmutable::create_from_format(format, &payload_date, None).ok())
        // microseconds, 7 digits
        .or_else(|| seven_digit_microseconds(&payload_date));
        let Some(date) = date else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{payload_date}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            let recipient = match at(payload, "Recipient") {
                Value::Null => at(payload, "Email"),
                recipient => recipient,
            };
            mailer.set_recipient_email(text(recipient));

            if let Value::Array(metadata) = at(payload, "Metadata") {
                mailer.set_metadata(metadata.clone());
            }
            let tag = at(payload, "Tag");
            if !tag.is_null() {
                mailer.set_tags(PhpArray::list([tag.clone()]));
            }
        }

        Ok(event)
    }
}
