//! Port of Symfony\Component\Mailer\Bridge\MailerSend\RemoteEvent\MailerSendPayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer-send-mailer RemoteEvent/MailerSendPayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class MailerSendPayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MailerSendPayloadConverter;

/// `$a ?? $b`: the first value that is set and not `null`.
fn coalesce<'a>(values: impl IntoIterator<Item = &'a Value>) -> Option<&'a Value> {
    values.into_iter().find(|value| !value.is_null())
}

/// `$payload['data']`.
fn data(payload: &PhpArray) -> &Value {
    at(payload, "data")
}

/// `getMessageId($payload)`.
fn get_message_id(payload: &PhpArray) -> String {
    let data = data(payload);
    coalesce([
        get(data, "message_id"),
        get(get(get(data, "email"), "message"), "id"),
    ])
    .map_or_else(String::new, text)
}

/// `getRecipientEmail($payload)`.
fn get_recipient_email(payload: &PhpArray) -> String {
    let data = data(payload);
    coalesce([
        get(get(get(data, "email"), "recipient"), "email"),
        get(data, "recipient"),
        get(data, "email"),
    ])
    .map_or_else(String::new, text)
}

/// `getReason($payload)`.
fn get_reason(payload: &PhpArray) -> String {
    let data = data(payload);
    coalesce([
        get(get(data, "morph"), "readable_reason"),
        get(get(data, "morph"), "reason"),
        get(get(data, "meta"), "bounce_reason"),
        get(get(data, "meta"), "suppression_reason"),
    ])
    .map_or_else(String::new, text)
}

/// `getTags($payload)`.
fn get_tags(payload: &PhpArray) -> PhpArray {
    let data = data(payload);
    match coalesce([get(get(data, "email"), "tags"), get(data, "tags")]) {
        Some(Value::Array(tags)) => tags.clone(),
        _ => PhpArray::new(),
    }
}

/// `getMetadata($payload)`.
fn get_metadata(payload: &PhpArray) -> PhpArray {
    let data = data(payload);
    let meta = match coalesce([get(data, "morph"), get(data, "meta")]) {
        Some(Value::Array(meta)) if !meta.is_empty() => meta,
        _ => return PhpArray::new(),
    };
    let field = |key: &str| at(meta, key).clone();

    let mut metadata = PhpArray::new();
    match text(at(payload, "type")).as_str() {
        "activity.opened" | "activity.opened_unique" => {
            metadata.insert("ip", field("ip"));
        }
        "activity.clicked" | "activity.clicked_unique" => {
            metadata.insert("ip", field("ip"));
            metadata.insert("url", field("url"));
        }
        "activity.unsubscribed" => {
            metadata.insert(
                "reason",
                coalesce([at(meta, "reason"), at(meta, "unsubscribe_reason")])
                    .cloned()
                    .unwrap_or(Value::Null),
            );
            metadata.insert("readable_reason", field("readable_reason"));
        }
        _ => {}
    }
    metadata
}

impl PayloadConverterInterface for MailerSendPayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "type"));
        let mut event: Event = match event_type.as_str() {
            "activity.sent"
            | "activity.delivered"
            | "activity.soft_bounced"
            | "activity.hard_bounced"
            | "activity.deferred"
            | "activity.suppressed" => {
                let name = match event_type.as_str() {
                    "activity.sent" => MailerDeliveryEvent::RECEIVED,
                    "activity.delivered" => MailerDeliveryEvent::DELIVERED,
                    "activity.deferred" => MailerDeliveryEvent::DEFERRED,
                    "activity.suppressed" => MailerDeliveryEvent::DROPPED,
                    _ => MailerDeliveryEvent::BOUNCE,
                };
                let mut event =
                    MailerDeliveryEvent::new(name, get_message_id(payload), payload.clone());
                event.set_reason(get_reason(payload));
                event.into()
            }
            _ => {
                let name = match event_type.as_str() {
                    "activity.clicked" | "activity.clicked_unique" => MailerEngagementEvent::CLICK,
                    "activity.unsubscribed" => MailerEngagementEvent::UNSUBSCRIBE,
                    "activity.opened" | "activity.opened_unique" => MailerEngagementEvent::OPEN,
                    "activity.spam_complaint" => MailerEngagementEvent::SPAM,
                    _ => {
                        return Err(Exception::new(
                            ExceptionClass::Parse,
                            format!("Unsupported event \"{event_type}\"."),
                        ));
                    }
                };
                MailerEngagementEvent::new(name, get_message_id(payload), payload.clone()).into()
            }
        };

        let created_at = text(at(payload, "created_at"));
        let Ok(date) = DateTimeImmutable::create_from_format("Y-m-d\\TH:i:s.uP", &created_at, None)
        else {
            return Err(Exception::new(
                ExceptionClass::Parse,
                format!("Invalid date \"{created_at}\"."),
            ));
        };

        if let Some(mailer) = event.mailer_mut() {
            mailer.set_date(date);
            mailer.set_recipient_email(get_recipient_email(payload));
            mailer.set_metadata(get_metadata(payload));
            mailer.set_tags(get_tags(payload));
        }

        Ok(event)
    }
}
