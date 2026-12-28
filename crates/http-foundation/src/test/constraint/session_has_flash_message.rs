//! Port of Symfony\Component\HttpFoundation\Test\Constraint\SessionHasFlashMessage.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-foundation Test/Constraint/SessionHasFlashMessage.php

use php2rs_compatibility_tools::value::{PhpArray, PhpString, Value};

use super::Constraint;
use crate::exception::{Class, Error};
use crate::request::Request;

/// `SessionHasFlashMessage`.
#[derive(Debug, Clone)]
pub struct SessionHasFlashMessage {
    message_type: String,
    messages: Value,
    /// `getExpectedMessages()`, as strings for `toString()`.
    texts: Vec<String>,
}

impl SessionHasFlashMessage {
    /// `new SessionHasFlashMessage($messageType, $messages)`: an array of
    /// messages, or one, as a string.
    ///
    /// # Errors
    ///
    /// PHP's `\Error` for an object that is not `\Stringable`, which PHP
    /// throws when the constraint is first described.
    pub fn new(message_type: &str, messages: Value) -> crate::exception::Result<Self> {
        let messages = match messages {
            Value::Array(_) => messages,
            other => Value::String(string_of(&other)?),
        };
        let texts = match &messages {
            Value::Array(array) => array
                .values()
                .map(|value| match value {
                    // implode()'s "Array" (with a warning).
                    Value::Array(_) => Ok("Array".to_owned()),
                    other => string_of(other).map(|s| s.to_string_lossy().into_owned()),
                })
                .collect::<crate::exception::Result<_>>()?,
            other => vec![string_of(other)?.to_string_lossy().into_owned()],
        };
        Ok(Self {
            message_type: message_type.to_owned(),
            messages,
            texts,
        })
    }

    /// `getExpectedMessages()`.
    fn expected_messages(&self) -> Vec<Value> {
        match &self.messages {
            Value::Array(array) => array.values().cloned().collect(),
            other => vec![other.clone()],
        }
    }

    /// `$other->getSession()`, on a copy: a session factory's session is
    /// not kept on `request`.
    fn session(
        request: &Request,
    ) -> crate::exception::Result<
        std::sync::Arc<dyn crate::session::session_interface::SessionInterface>,
    > {
        request.clone().get_session()
    }
}

/// `(string) $value`.
fn string_of(value: &Value) -> crate::exception::Result<PhpString> {
    value.to_php_string_or_stringable().ok_or_else(|| {
        Error::new(
            Class::PhpError,
            format!(
                "Object of class {} could not be converted to string",
                match value {
                    Value::Object(object) => object.class().to_string(),
                    _ => "array".to_owned(),
                }
            ),
        )
    })
}

impl Constraint<Request> for SessionHasFlashMessage {
    fn to_string(&self) -> String {
        format!(
            "session has flash message of type \"{}\" containing: {}",
            self.message_type,
            self.texts.join(", ")
        )
    }

    fn matches(&self, request: &Request) -> crate::exception::Result<bool> {
        if !request.has_session(false) {
            return Ok(false);
        }
        let session = Self::session(request)?;
        let Some(session) = session.as_flash_bag_aware() else {
            return Ok(false);
        };
        let flash_messages = session
            .get_flash_bag()?
            .peek(&self.message_type, PhpArray::new())?;
        let expected = self.expected_messages();
        Ok(flash_messages
            .values()
            .any(|message| expected.iter().any(|e| e.identical(message))))
    }

    fn failure_description(&self, request: &Request) -> String {
        let message = self.to_string();
        if !request.has_session(false) {
            return format!("{message}, because the Request does not have a Session");
        }
        if Self::session(request).is_ok_and(|session| session.as_flash_bag_aware().is_none()) {
            return format!("{message}, because the Session does not have a FlashBag");
        }
        message
    }
}
