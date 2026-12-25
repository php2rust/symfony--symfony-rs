//! Port of Symfony\Component\Mailer\EventListener\MessengerTransportListener.php
//! (feature `messenger`): the `X-Bus-Transport` header of a queued message
//! becomes a `TransportNamesStamp`; the header is not sent.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/MessengerTransportListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_messenger::stamp::TransportNamesStamp;
use symfony_mime::header::HeaderBody;

use crate::event::MessageEvent;
use crate::event_listener::{message_event, throwable};
use crate::exception::Result;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\MessengerTransportListener";

/// `final class MessengerTransportListener implements
/// EventSubscriberInterface`.
#[derive(Debug, Clone, Copy, Default)]
pub struct MessengerTransportListener;

impl MessengerTransportListener {
    /// `MessengerTransportListener::class`.
    pub const CLASS: &'static str = CLASS;

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// None in practice: the event is queued when a stamp is added.
    pub fn on_message(event: &mut MessageEvent) -> Result<()> {
        let message = event.get_message().clone();
        if !message.is_message() {
            return Ok(());
        }
        let names = message
            .with_headers_mut(|headers| {
                if !headers.has("X-Bus-Transport") {
                    return None;
                }
                let body = match headers.get_header_body("X-Bus-Transport") {
                    Some(HeaderBody::Text(text)) => String::from_utf8_lossy(&text).into_owned(),
                    _ => String::new(),
                };
                headers.remove("X-Bus-Transport");
                // array_map('trim', explode(',', $names))
                Some(
                    body.split(',')
                        .map(|name| {
                            name.trim_matches([' ', '\n', '\r', '\t', '\x0B', '\0'])
                                .to_owned()
                        })
                        .collect::<Vec<_>>(),
                )
            })
            .flatten();
        let Some(names) = names else {
            return Ok(());
        };
        if !event.is_queued() {
            return Ok(());
        }
        event.add_stamp(Arc::new(TransportNamesStamp::new(names)))
    }
}

impl Callable for MessengerTransportListener {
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
            "onMessage" => {
                Self::on_message(message_event(CLASS, method, event)?).map_err(throwable)
            }
            other => Err(UndefinedMethod::error(CLASS, other)),
        }
    }
}

impl EventSubscriber for MessengerTransportListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(MessageEvent::CLASS, Subscription::Method("onMessage"))]
    }
}
