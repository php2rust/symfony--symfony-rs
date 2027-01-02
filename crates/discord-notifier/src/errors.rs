//! The error answers both Discord transports turn into a
//! `TransportException` (the same code in `DiscordTransport::doSend()`
//! and `DiscordBotTransport::doSend()`).
//!
//! Upstream: none

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value, json};
use symfony_http_client::Response;
use symfony_notifier::Error;
use symfony_notifier::transport::http_support::{at, text};

/// `array_filter($options, static fn ($value) => $value || '0' === $value)`:
/// what both transports send.
pub(crate) fn non_empty(options: &PhpArray) -> PhpArray {
    let mut filtered = PhpArray::new();
    for (key, value) in options.iter() {
        if value.is_truthy() || Value::from("0").identical(value) {
            filtered.insert(key.clone(), value.clone());
        }
    }
    filtered
}

/// `json_encode($message, \JSON_UNESCAPED_UNICODE | \JSON_UNESCAPED_SLASHES)`
/// (`false`, written as an empty string, when it fails).
fn nested(message: &Value) -> String {
    json::encode(
        message,
        json::JSON_UNESCAPED_UNICODE | json::JSON_UNESCAPED_SLASHES,
        512,
    )
    .ok()
    .and_then(|encoded| encoded.json)
    .unwrap_or_default()
}

/// The exception of a non-success answer.
pub(crate) fn error(
    status_code: i64,
    result: &PhpArray,
    subject: &str,
    response: &Response,
) -> Error {
    let message = match status_code {
        401 => format!(
            "Unable to post the Discord message: \"{subject}\" ({}: \"{}\").",
            php2rs_compatibility_tools::value::ops::to_int(at(result, "code")),
            text(at(result, "message"))
        ),
        400 => {
            let mut error_message = String::new();
            for (field_name, message) in result.iter() {
                let message = match message {
                    Value::Array(parts)
                        if parts.values().any(|part| matches!(part, Value::Array(_))) =>
                    {
                        nested(message)
                    }
                    Value::Array(parts) => parts.values().map(text).collect::<Vec<_>>().join(" "),
                    message => text(message),
                };
                let _ = write!(
                    error_message,
                    "{}: {message} ",
                    text(&Value::from(field_name.clone()))
                );
            }
            format!(
                "Unable to post the Discord message: \"{subject}\" ({}).",
                error_message.trim()
            )
        }
        _ => format!(
            "Unable to post the Discord message: \"{subject}\" (Status Code: {status_code})."
        ),
    };
    Error::http_transport(message, response)
}
