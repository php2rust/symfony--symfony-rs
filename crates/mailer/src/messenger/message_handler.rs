//! Port of Symfony\Component\Mailer\Messenger\MessageHandler.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Messenger/MessageHandler.php

use std::sync::Arc;

use php_value::{PhpArray, Value};
use symfony_messenger::handler::handler_descriptor::HandlerDescriptor;

use crate::exception::{Class, Error};
use crate::messenger::send_email_message::SendEmailMessage;
use crate::messenger::throwable::MailerThrowable;
use crate::transport::SharedTransport;

/// `class MessageHandler`.
#[derive(Clone)]
pub struct MessageHandler {
    transport: SharedTransport,
}

impl std::fmt::Debug for MessageHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageHandler")
            .field("transport", &self.transport.to_string())
            .finish()
    }
}

impl MessageHandler {
    /// `MessageHandler::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Messenger\\MessageHandler";

    /// `new MessageHandler($transport)`.
    pub fn new(transport: SharedTransport) -> Self {
        Self { transport }
    }

    /// `__invoke($message)`: the sent message, or `None` when a listener
    /// rejected it.
    ///
    /// # Errors
    ///
    /// What the transport throws.
    pub fn invoke(&self, message: &SendEmailMessage) -> crate::Result<Option<crate::SentMessage>> {
        self.transport
            .send(message.get_message(), message.get_envelope())
    }

    /// The handler as a bus calls it (`[new MessageHandler($transport)]` in
    /// a `HandlersLocator`). The handled result is `null`: a
    /// `SentMessage` is not a PHP value here.
    pub fn descriptor(&self) -> HandlerDescriptor {
        let handler = self.clone();
        HandlerDescriptor::new(
            format!("{}::__invoke", Self::CLASS),
            Arc::new(move |arguments: &[Value]| {
                let message = arguments
                    .first()
                    .and_then(Value::as_object)
                    .and_then(|object| object.downcast_ref::<SendEmailMessage>())
                    .ok_or_else(|| {
                        MailerThrowable::throwable(Error::new(
                            Class::Other(vec!["TypeError".to_owned()]),
                            format!(
                                "{}::__invoke(): Argument #1 ($message) must be of type {}",
                                Self::CLASS,
                                SendEmailMessage::CLASS
                            ),
                        ))
                    })?;
                handler
                    .invoke(message)
                    .map(|_| Value::Null)
                    .map_err(MailerThrowable::throwable)
            }),
            PhpArray::new(),
        )
    }
}
