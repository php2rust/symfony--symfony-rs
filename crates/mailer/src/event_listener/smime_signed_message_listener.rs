//! Port of Symfony\Component\Mailer\EventListener\SmimeSignedMessageListener.php: signs the messages with S/MIME.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/SmimeSignedMessageListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::crypto::SMimeSigner;

use crate::event::MessageEvent;
use crate::event_listener::signing::message_ref;
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;
use crate::shared::SharedMessage;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\SmimeSignedMessageListener";

/// `class SmimeSignedMessageListener implements EventSubscriberInterface`.
#[derive(Clone)]
pub struct SmimeSignedMessageListener {
    signer: Arc<SMimeSigner>,
}

impl std::fmt::Debug for SmimeSignedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmimeSignedMessageListener")
            .finish_non_exhaustive()
    }
}

impl SmimeSignedMessageListener {
    /// `SmimeSignedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `SmimeSignedMessageListener::PRIORITY`.
    pub const PRIORITY: i64 = -128;

    /// `new SmimeSignedMessageListener($signer)`.
    pub fn new(signer: Arc<SMimeSigner>) -> Self {
        Self { signer }
    }

    /// `onMessage($event)`: the signed copy of a `Message` replaces it.
    ///
    /// # Errors
    ///
    /// What the signer throws.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let signed = {
            let message = event.get_message().lock();
            let Some(message) = message_ref(&message) else {
                return Ok(());
            };
            self.signer.sign(message)?
        };
        event.set_message(SharedMessage::from(signed));
        Ok(())
    }
}

impl Callable for SmimeSignedMessageListener {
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

impl EventSubscriber for SmimeSignedMessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", Self::PRIORITY),
        )]
    }
}
