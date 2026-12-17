//! Port of Symfony\Component\Mailer\Bridge\Sweego\RemoteEvent\SweegoPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/sweego-mailer RemoteEvent/SweegoPayloadConverter.php

use php_date::DateTimeImmutable;
use php_value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{
    AbstractMailerEvent, MailerDeliveryEvent, MailerEngagementEvent,
};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class SweegoPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SweegoPayloadConverter;

/// `\DateTimeImmutable::createFromFormat($format, $timestamp)`, `None`
/// where PHP gives `false`.
fn create_from_format(format: &str, timestamp: &Value) -> Option<DateTimeImmutable> {
    DateTimeImmutable::create_from_format(format, &text(timestamp), None).ok()
}

impl PayloadConverterInterface for SweegoPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "event_type"));
        let id = text(get(at(payload, "headers"), "x-transaction-id"));
        let mut event: Event = match event_type.as_str() {
            "email_sent" | "delivered" | "soft-bounce" | "hard_bounce" => {
                let name = match event_type.as_str() {
                    "email_sent" => MailerDeliveryEvent::RECEIVED,
                    "delivered" => MailerDeliveryEvent::DELIVERED,
                    _ => MailerDeliveryEvent::BOUNCE,
                };
                MailerDeliveryEvent::new(name, id, payload.clone()).into()
            }
            _ => {
                let name = match event_type.as_str() {
                    "list_unsub" => MailerEngagementEvent::UNSUBSCRIBE,
                    "complaint" => MailerEngagementEvent::SPAM,
                    "email_clicked" => MailerEngagementEvent::CLICK,
                    "email_opened" => MailerEngagementEvent::OPEN,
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

        let timestamp = at(payload, "timestamp");
        let Some(date) = create_from_format("Y-m-d\\TH:i:s.uP", timestamp)
            .or_else(|| create_from_format("Y-m-d\\TH:i:sP", timestamp))
        else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{}\".", text(timestamp)),
            ));
        };

        if let Some(mailer) = mailer_part(&mut event) {
            mailer.set_date(date);
            mailer.set_recipient_email(text(at(payload, "recipient")));
            mailer.set_metadata(match at(payload, "headers") {
                Value::Array(headers) => headers.clone(),
                _ => PhpArray::new(),
            });
        }

        Ok(event)
    }
}

/// The `AbstractMailerEvent` part of a mailer event.
fn mailer_part(event: &mut Event) -> Option<&mut AbstractMailerEvent> {
    match event {
        Event::MailerDelivery(event) => Some(event.mailer_mut()),
        Event::MailerEngagement(event) => Some(event.mailer_mut()),
        Event::Remote(_) | Event::Sms(_) => None,
    }
}
