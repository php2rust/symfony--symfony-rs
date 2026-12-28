//! The error answers both Discord transports turn into a
//! `TransportException` (the same code in `DiscordTransport::doSend()`
//! and `DiscordBotTransport::doSend()`).
//!
//! Upstream: none

use std::fmt::Write as _;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use symfony_http_client::Response;
use symfony_notifier::Error;
use symfony_notifier::transport::http_support::{at, text};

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
