//! Port of Symfony\Component\Mailer\Transport\AbstractApiTransport.php:
//! the base of the transports that build an API payload from an `Email`.
//!
//! A subclass holds an [`AbstractApiTransport`] and sends with
//! [`AbstractApiTransport::send`], whose closure is its `doSendApi()`.
//! `getRecipients()` is not ported: it filters the envelope's recipients
//! by object identity (`in_array(..., true)`), which the `Address` values
//! of this port do not have.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/AbstractApiTransport.php

use std::sync::Arc;

use psr_log::LoggerInterface;
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_http_client::Response;
use symfony_mime::message_converter::MessageConverter;
use symfony_mime::{Email, Message};

use crate::exception::{Class, Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_http_transport::{AbstractHttpTransport, SharedHttpClient};

/// `abstract class AbstractApiTransport extends AbstractHttpTransport`.
pub struct AbstractApiTransport {
    /// The `AbstractHttpTransport` part.
    pub http: AbstractHttpTransport,
}

impl AbstractApiTransport {
    /// `parent::__construct($client, $dispatcher, $logger)`.
    ///
    /// # Errors
    ///
    /// What `HttpClient::create()` throws.
    pub fn new(
        client: Option<SharedHttpClient>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Ok(Self {
            http: AbstractHttpTransport::new(client, dispatcher, logger)?,
        })
    }

    /// `send($message, $envelope)` of the transport `name`, of class
    /// `class` (`static::class`), whose `doSendApi()` is `do_send_api`.
    ///
    /// # Errors
    ///
    /// What `AbstractTransport::send()` and `doSendHttp()` throw.
    pub fn send(
        &self,
        name: &str,
        class: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send_api: impl FnOnce(&mut SentMessage, Email, EnvelopeRef) -> Result<Response>,
    ) -> Result<Option<SentMessage>> {
        self.http.send(name, message, envelope, |sent_message| {
            Self::do_send_http(class, sent_message, do_send_api)
        })
    }

    /// `doSendHttp($message)`: the original message as an `Email`, given
    /// to `doSendApi()`.
    ///
    /// # Errors
    ///
    /// A `RuntimeException` when the original message is not a `Message`
    /// or cannot become an `Email`; what `doSendApi()` throws.
    pub fn do_send_http(
        class: &str,
        message: &mut SentMessage,
        do_send_api: impl FnOnce(&mut SentMessage, Email, EnvelopeRef) -> Result<Response>,
    ) -> Result<Response> {
        let original_message = message.get_original_message().clone();
        if !original_message.is_message() {
            return Err(Error::new(
                Class::Runtime,
                format!(
                    "Unable to send message with the \"{class}\" transport: the message must be an instance of \"{}\" (got \"{}\"). An API transport builds its payload from the message fields; use an SMTP transport to send a raw message.",
                    Message::CLASS,
                    original_message.class()
                ),
            ));
        }

        let converted = MessageConverter::to_email(original_message.lock().clone());
        let email = match converted {
            Ok(email) => email,
            Err(error) if error.is_a("Exception") => {
                return Err(Error::new(
                    Class::Runtime,
                    format!(
                        "Unable to send message with the \"{class}\" transport: {}",
                        error.message()
                    ),
                )
                .with_previous(Arc::new(error)));
            }
            Err(error) => return Err(error.into()),
        };

        let envelope = message.get_envelope().clone();
        do_send_api(message, email, envelope)
    }
}
