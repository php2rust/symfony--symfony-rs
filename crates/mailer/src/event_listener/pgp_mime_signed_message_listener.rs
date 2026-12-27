//! Port of
//! Symfony\Component\Mailer\EventListener\PgpMimeSignedMessageListener.php:
//! signs the messages that ask for it (`X-Pgp-Sign`) with PGP/MIME.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/PgpMimeSignedMessageListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::Message;
use symfony_mime::crypto::{MessageRef, PgpSigner};

use crate::event::MessageEvent;
use crate::event_listener::signing::{message_ref, remove_header};
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;
use crate::shared::SharedMessage;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\PgpMimeSignedMessageListener";

/// `\Closure(Message): Message $signer`.
pub type PgpSignerClosure =
    Arc<dyn Fn(MessageRef<'_>) -> symfony_mime::Result<Message> + Send + Sync>;

/// `final class PgpMimeSignedMessageListener implements
/// EventSubscriberInterface`.
#[derive(Clone)]
pub struct PgpMimeSignedMessageListener {
    signer: PgpSignerClosure,
}

impl std::fmt::Debug for PgpMimeSignedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PgpMimeSignedMessageListener")
            .finish_non_exhaustive()
    }
}

impl PgpMimeSignedMessageListener {
    /// `PgpMimeSignedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `PgpMimeSignedMessageListener::PRIORITY`.
    pub const PRIORITY: i64 = -128;

    /// `new PgpMimeSignedMessageListener($signer)`.
    pub fn new(signer: PgpSignerClosure) -> Self {
        Self { signer }
    }

    /// `new PgpMimeSignedMessageListener($signer->sign(...))`.
    pub fn with_signer(signer: Arc<PgpSigner>) -> Self {
        Self::new(Arc::new(move |message| signer.sign(message)))
    }

    /// `onMessage($event)`: the signed copy of a `Message` with an
    /// `X-Pgp-Sign` header replaces it.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let signed = {
            let mut message = event.get_message().lock();
            if !remove_header(&mut message, "X-Pgp-Sign") {
                return Ok(());
            }
            let Some(message) = message_ref(&message) else {
                return Ok(());
            };
            (self.signer)(message)?
        };
        event.set_message(SharedMessage::from(signed));
        Ok(())
    }
}

impl Callable for PgpMimeSignedMessageListener {
    fn class(&self) -> &'static str {
        CLASS
    }

    fn call(
        &self,
        method: &str,
        event: &mut dyn EventObject,
        _event_name: &str,
        _dispatcher: &dyn EventDispatcherInterface,
    ) -> std::result::Result<(), Throwable> {
        match method {
            "onMessage" => self
                .on_message(message_event(CLASS, method, event)?)
                .map_err(throwable),
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for PgpMimeSignedMessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", Self::PRIORITY),
        )]
    }
}
