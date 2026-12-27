//! Port of Symfony\Component\Mailer\EventListener\DkimSignedMessageListener.php: signs the messages with DKIM.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/DkimSignedMessageListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::crypto::DkimSigner;

use crate::event::MessageEvent;
use crate::event_listener::signing::message_ref;
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;
use crate::shared::SharedMessage;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\DkimSignedMessageListener";

/// `class DkimSignedMessageListener implements EventSubscriberInterface`.
#[derive(Clone)]
pub struct DkimSignedMessageListener {
    signer: Arc<DkimSigner>,
}

impl std::fmt::Debug for DkimSignedMessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DkimSignedMessageListener")
            .finish_non_exhaustive()
    }
}

impl DkimSignedMessageListener {
    /// `DkimSignedMessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `DkimSignedMessageListener::PRIORITY`.
    pub const PRIORITY: i64 = -228;

    /// `new DkimSignedMessageListener($signer)`.
    pub fn new(signer: Arc<DkimSigner>) -> Self {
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
            self.signer
                .sign(message, &symfony_mime::crypto::DkimOptions::default())?
        };
        event.set_message(SharedMessage::from(signed));
        Ok(())
    }
}

impl Callable for DkimSignedMessageListener {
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

impl EventSubscriber for DkimSignedMessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(
            MessageEvent::CLASS,
            Subscription::Prioritized("onMessage", Self::PRIORITY),
        )]
    }
}
