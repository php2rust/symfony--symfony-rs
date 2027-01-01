//! A mailer whose `send()` an application's PHP-style code calls by name.
//!
//! An envelope (`$envelope`) is refused: it has no PHP object that such
//! code can make.
//!
//! Upstream: symfony/mailer MailerInterface.php

use php2rs_compatibility_tools::value::{PhpString, Thrown, Value};
use symfony_mime::objects::EmailObject;

use crate::exception::Error;
use crate::mailer::MailerInterface;
use crate::shared::SharedMessage;

const METHOD: &str = "Symfony\\Component\\Mailer\\MailerInterface::send()";

fn thrown(error: &Error) -> Thrown {
    let message = PhpString::from(error.message());
    Thrown::new(error.class().name(), message, error.code())
}

fn type_error(argument: &str, class: &str, given: &Value) -> Thrown {
    let message = format!(
        "{METHOD}: Argument {argument} must be of type {class}, {} given",
        given.debug_type()
    );
    Thrown::new("TypeError", message, 0)
}

/// `$mailer->send($message, $envelope = null)`.
pub fn send(mailer: &dyn MailerInterface, arguments: &[Value]) -> Result<Value, Thrown> {
    let message = arguments.first().unwrap_or(&Value::Null);
    let Some(message) = EmailObject::message_of(message) else {
        let class = "Symfony\\Component\\Mime\\RawMessage";
        return Err(type_error("#1 ($message)", class, message));
    };
    if let Some(envelope) = arguments.get(1).filter(|envelope| !envelope.is_null()) {
        return Err(type_error("#2 ($envelope)", "null", envelope));
    }
    mailer
        .send(&SharedMessage::from(message), None)
        .map(|()| Value::Null)
        .map_err(|error| thrown(&error))
}
