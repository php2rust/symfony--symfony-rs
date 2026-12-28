//! Port of Symfony\Component\Mailer\Bridge\Azure\RemoteEvent\AzurePayloadConverter.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/azure-mailer RemoteEvent/AzurePayloadConverter.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_mailer::transport::api_support::{at, get, text};
use symfony_remote_event::event::{MailerDeliveryEvent, MailerEngagementEvent};
use symfony_remote_event::{Event, Exception, ExceptionClass, PayloadConverterInterface, Result};

/// `final class AzurePayloadConverter implements PayloadConverterInterface`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AzurePayloadConverter;

fn parse_exception(message: impl Into<String>) -> Exception {
    Exception::new(ExceptionClass::Parse, message)
}

/// `$data[$key]` when it is a string.
fn string_at(data: &PhpArray, key: &str) -> Option<String> {
    match at(data, key) {
        value @ Value::String(_) => Some(text(value)),
        _ => None,
    }
}

impl PayloadConverterInterface for AzurePayloadConverter {
    fn convert(&self, payload: &PhpArray) -> Result<Event> {
        let event_type = text(at(payload, "eventType"));
        let empty = PhpArray::new();
        let data = match at(payload, "data") {
            Value::Array(data) => data,
            _ => &empty,
        };

        match event_type.as_str() {
            "Microsoft.Communication.EmailDeliveryReportReceived" => convert_delivery_event(data),
            "Microsoft.Communication.EmailEngagementTrackingReportReceived" => {
                convert_engagement_event(data)
            }
            _ => Err(parse_exception(format!(
                "Unsupported event type \"{event_type}\"."
            ))),
        }
    }
}

/// `convertDeliveryEvent($data)`.
fn convert_delivery_event(data: &PhpArray) -> Result<Event> {
    let (Some(status), Some(recipient), Some(attempt)) = (
        string_at(data, "status"),
        string_at(data, "recipient"),
        string_at(data, "deliveryAttemptTimeStamp"),
    ) else {
        return Err(parse_exception(
            "Payload is missing one of the \"status\", \"recipient\" or \"deliveryAttemptTimeStamp\" keys, or holds a non-string value for one of them.",
        ));
    };

    let name = match status.as_str() {
        "Delivered" | "Expanded" => MailerDeliveryEvent::DELIVERED,
        "Bounced" => MailerDeliveryEvent::BOUNCE,
        "Suppressed" | "Quarantined" | "FilteredSpam" | "Failed" => MailerDeliveryEvent::DROPPED,
        _ => {
            return Err(parse_exception(format!(
                "Unsupported delivery status \"{status}\"."
            )));
        }
    };

    let mut event = MailerDeliveryEvent::new(name, text(at(data, "messageId")), data.clone());

    let status_message = get(at(data, "deliveryStatusDetails"), "statusMessage");
    if matches!(status_message, Value::String(_)) {
        event.set_reason(text(status_message));
    }
    event.mailer_mut().set_recipient_email(recipient);
    event.mailer_mut().set_date(parse_date(&attempt)?);

    Ok(event.into())
}

/// `convertEngagementEvent($data)`.
fn convert_engagement_event(data: &PhpArray) -> Result<Event> {
    let (Some(engagement_type), Some(recipient), Some(action)) = (
        string_at(data, "engagementType"),
        string_at(data, "recipient"),
        string_at(data, "userActionTimeStamp"),
    ) else {
        return Err(parse_exception(
            "Payload is missing one of the \"engagementType\", \"recipient\" or \"userActionTimeStamp\" keys, or holds a non-string value for one of them.",
        ));
    };

    let name = match engagement_type.to_ascii_lowercase().as_str() {
        "view" => MailerEngagementEvent::OPEN,
        "click" => MailerEngagementEvent::CLICK,
        _ => {
            return Err(parse_exception(format!(
                "Unsupported engagement type \"{engagement_type}\"."
            )));
        }
    };

    let mut event = MailerEngagementEvent::new(name, text(at(data, "messageId")), data.clone());
    event.mailer_mut().set_recipient_email(recipient);
    event.mailer_mut().set_date(parse_date(&action)?);

    Ok(event.into())
}

/// `parseDate($dateString)`: Azure uses ISO 8601 with a timezone offset and
/// 6 or 7 digits of microseconds, which become 6.
fn parse_date(date_string: &str) -> Result<DateTimeImmutable> {
    let normalized = normalize_fractions(date_string);

    // \DateTimeInterface::ATOM is upstream's third format too
    ["Y-m-d\\TH:i:sP", "Y-m-d\\TH:i:s.uP"]
        .into_iter()
        .find_map(|format| DateTimeImmutable::create_from_format(format, &normalized, None).ok())
        .ok_or_else(|| parse_exception(format!("Invalid date \"{date_string}\".")))
}

/// `preg_replace('/(\.\d{6})\d+/', '$1', $dateString)`.
fn normalize_fractions(date_string: &str) -> String {
    let mut normalized = String::with_capacity(date_string.len());
    // The digits seen after a dot; `None` outside of such a run.
    let mut digits: Option<usize> = None;
    for c in date_string.chars() {
        digits = match digits {
            _ if c == '.' => Some(0),
            Some(count) if c.is_ascii_digit() => Some(count + 1),
            _ => None,
        };
        if digits.is_none_or(|count| count <= 6) {
            normalized.push(c);
        }
    }
    normalized
}
