//! Port of Symfony\Component\Mailer\Transport\AbstractTransport.php: what
//! every transport does around `doSend()`: the copy of the message and
//! envelope, the `MessageEvent`, `SentMessageEvent` and
//! `FailedMessageEvent`, and the throttling of `setMaxPerSecond()`.
//!
//! A transport holds an [`AbstractTransport`] and calls
//! [`AbstractTransport::send`] with its `doSend()` and its name
//! (`(string) $this`). A twig-bridge `TemplatedEmail` is an `Email` with
//! a subclass state ([`symfony_mime::EmailSubclass`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/AbstractTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use psr_log::{LoggerInterface, NullLogger};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_mime::{Address, AnyMessage};

use crate::envelope::Envelope;
use crate::event::{FailedMessageEvent, MessageEvent, SentMessageEvent};
use crate::exception::{Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};

/// The class of `message` when it is a twig-bridge `TemplatedEmail`
/// that is not rendered (`$message instanceof TemplatedEmail &&
/// !$message->isRendered()`).
fn unrendered_templated_email(message: &SharedMessage) -> Option<&'static str> {
    match &*message.lock() {
        AnyMessage::Email(email)
            if email.is_a(TEMPLATED_EMAIL)
                && email
                    .subclass()
                    .is_some_and(|subclass| !subclass.is_rendered()) =>
        {
            Some(email.class())
        }
        _ => None,
    }
}

/// `Symfony\Bridge\Twig\Mime\TemplatedEmail`.
const TEMPLATED_EMAIL: &str = "Symfony\\Bridge\\Twig\\Mime\\TemplatedEmail";

/// `microtime(true)`.
pub(crate) fn microtime() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

#[derive(Debug, Default)]
struct Throttle {
    rate: f64,
    last_sent: f64,
}

/// `abstract class AbstractTransport`: its state.
pub struct AbstractTransport {
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    logger: Arc<dyn LoggerInterface>,
    throttle: Mutex<Throttle>,
}

impl fmt::Debug for AbstractTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let rate = self
            .throttle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .rate;
        f.debug_struct("AbstractTransport")
            .field("dispatcher", &self.dispatcher.is_some())
            .field("rate", &rate)
            .finish_non_exhaustive()
    }
}

impl Default for AbstractTransport {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl AbstractTransport {
    /// `__construct($dispatcher, $logger)`: a `NullLogger` by default.
    pub fn new(
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Self {
        Self {
            dispatcher,
            logger: logger.unwrap_or_else(|| Arc::new(NullLogger)),
            throttle: Mutex::new(Throttle::default()),
        }
    }

    /// `setMaxPerSecond()`: 0 (or less) is no limit.
    pub fn set_max_per_second(&self, rate: f64) {
        let mut throttle = self.throttle.lock().unwrap_or_else(PoisonError::into_inner);
        throttle.rate = if rate <= 0.0 { 0.0 } else { rate };
        throttle.last_sent = 0.0;
    }

    /// `getLogger()`.
    pub fn get_logger(&self) -> &Arc<dyn LoggerInterface> {
        &self.logger
    }

    /// The dispatcher.
    pub fn dispatcher(&self) -> Option<&Arc<dyn EventDispatcherInterface>> {
        self.dispatcher.as_ref()
    }

    fn dispatch(
        dispatcher: &Arc<dyn EventDispatcherInterface>,
        event: &mut dyn symfony_event_dispatcher_contracts::EventObject,
    ) -> Result<()> {
        dispatcher
            .dispatch(event, None)
            .map_err(Error::from_throwable)
    }

    /// `send($message, $envelope)` of the transport `name`, whose
    /// `doSend()` is `do_send`.
    ///
    /// # Errors
    ///
    /// What `Envelope::create()`, a listener, `new SentMessage()` and
    /// `doSend()` throw.
    pub fn send(
        &self,
        name: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send: impl FnOnce(&mut SentMessage) -> Result<()>,
    ) -> Result<Option<SentMessage>> {
        let result = self.send_unthrottled(name, message, envelope, do_send);
        self.check_throttling();
        result
    }

    fn send_unthrottled(
        &self,
        name: &str,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
        do_send: impl FnOnce(&mut SentMessage) -> Result<()>,
    ) -> Result<Option<SentMessage>> {
        let message = message.clone_message();
        let envelope = match envelope {
            Some(envelope) => envelope.clone_envelope(),
            None => EnvelopeRef::new(Envelope::create(&message)?),
        };

        let Some(dispatcher) = &self.dispatcher else {
            let mut sent_message = SentMessage::new(&message, envelope)?;
            do_send(&mut sent_message)?;
            return Ok(Some(sent_message));
        };

        let mut event = MessageEvent::new(message, envelope, name, false);
        Self::dispatch(dispatcher, &mut event)?;
        if event.is_rejected() {
            return Ok(None);
        }
        let envelope = event.get_envelope().clone();
        let message = event.get_message().clone();

        if let Some(class) = unrendered_templated_email(&message) {
            return Err(Error::logic(format!(
                "You must configure a \"Symfony\\Component\\Mime\\BodyRendererInterface\" when a \"{class}\" instance has a text or HTML template set."
            )));
        }

        let mut sent_message = SentMessage::new(&message, envelope)?;
        if let Err(error) = do_send(&mut sent_message) {
            let mut failed = FailedMessageEvent::new(message, error.clone());
            Self::dispatch(dispatcher, &mut failed)?;
            self.check_throttling();
            return Err(error);
        }
        let mut sent = SentMessageEvent::new(sent_message);
        Self::dispatch(dispatcher, &mut sent)?;
        Ok(Some(sent.get_message().clone()))
    }

    /// `checkThrottling()`.
    fn check_throttling(&self) {
        let mut throttle = self.throttle.lock().unwrap_or_else(PoisonError::into_inner);
        if throttle.rate == 0.0 {
            return;
        }
        let sleep = (1.0 / throttle.rate) - (microtime() - throttle.last_sent);
        if sleep > 0.0 {
            self.logger.debug(
                &format!(
                    "Email transport \"Symfony\\Component\\Mailer\\Transport\\AbstractTransport\" sleeps for {sleep:.2} seconds"
                ),
                Vec::new(),
            );
            std::thread::sleep(Duration::from_secs_f64(sleep));
        }
        throttle.last_sent = microtime();
    }
}

/// `stringifyAddresses()`: `$address->toString()` of each address.
///
/// # Errors
///
/// What encoding an address throws.
pub fn stringify_addresses(addresses: &[Address]) -> Result<Vec<Vec<u8>>> {
    Ok(addresses
        .iter()
        .map(Address::to_string)
        .collect::<symfony_mime::Result<_>>()?)
}
