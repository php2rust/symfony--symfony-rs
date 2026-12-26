//! Port of Symfony\Component\Mailer\EventListener\MessageListener.php:
//! adds default headers to the messages and renders their bodies.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer EventListener/MessageListener.php

use std::sync::Arc;

use symfony_event_dispatcher::{
    Callable, EventDispatcherInterface, EventSubscriber, Subscription, Throwable, UndefinedMethod,
};
use symfony_event_dispatcher_contracts::EventObject;
use symfony_mime::BodyRendererInterface;
use symfony_mime::header::{Header, Headers};

use crate::event::MessageEvent;
use crate::event_listener::{message_event, throwable};
use crate::exception::{Class, Error, Result};
use crate::shared::headers_mut;

const CLASS: &str = "Symfony\\Component\\Mailer\\EventListener\\MessageListener";

/// `class MessageListener implements EventSubscriberInterface`.
#[derive(Clone)]
pub struct MessageListener {
    headers: Option<Headers>,
    renderer: Option<Arc<dyn BodyRendererInterface>>,
    /// `$this->headerRules`: lowercase name and rule, in insertion order.
    header_rules: Vec<(String, i64)>,
}

impl std::fmt::Debug for MessageListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MessageListener")
            .field("headers", &self.headers)
            .field("renderer", &self.renderer.is_some())
            .field("header_rules", &self.header_rules)
            .finish()
    }
}

impl MessageListener {
    /// `MessageListener::class`.
    pub const CLASS: &'static str = CLASS;
    /// `HEADER_SET_IF_EMPTY`.
    pub const HEADER_SET_IF_EMPTY: i64 = 1;
    /// `HEADER_ADD`.
    pub const HEADER_ADD: i64 = 2;
    /// `HEADER_REPLACE`.
    pub const HEADER_REPLACE: i64 = 3;
    /// `DEFAULT_RULES`.
    pub const DEFAULT_RULES: [(&'static str, i64); 6] = [
        ("from", Self::HEADER_SET_IF_EMPTY),
        ("return-path", Self::HEADER_SET_IF_EMPTY),
        ("reply-to", Self::HEADER_ADD),
        ("to", Self::HEADER_SET_IF_EMPTY),
        ("cc", Self::HEADER_ADD),
        ("bcc", Self::HEADER_ADD),
    ];

    /// `new MessageListener($headers, $renderer, $headerRules)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` of `addHeaderRule()`.
    pub fn new(
        headers: Option<Headers>,
        renderer: Option<Arc<dyn BodyRendererInterface>>,
        header_rules: &[(&str, i64)],
    ) -> Result<Self> {
        let mut listener = Self {
            headers,
            renderer,
            header_rules: Vec::new(),
        };
        for (name, rule) in header_rules {
            listener.add_header_rule(name, *rule)?;
        }
        Ok(listener)
    }

    /// `addHeaderRule($headerName, $rule)`.
    ///
    /// # Errors
    ///
    /// The `InvalidArgumentException` for a rule that is not 1, 2 or 3.
    pub fn add_header_rule(&mut self, header_name: &str, rule: i64) -> Result<()> {
        if !(1..=3).contains(&rule) {
            return Err(Error::invalid_argument(format!(
                "The \"{rule}\" rule is not supported."
            )));
        }
        let name = header_name.to_ascii_lowercase();
        match self.header_rules.iter_mut().find(|(n, _)| *n == name) {
            Some(entry) => entry.1 = rule,
            None => self.header_rules.push((name, rule)),
        }
        Ok(())
    }

    /// `onMessage($event)`.
    ///
    /// # Errors
    ///
    /// What setting the headers and the renderer throw.
    pub fn on_message(&self, event: &mut MessageEvent) -> Result<()> {
        let message = event.get_message().clone();
        if !message.is_message() {
            return Ok(());
        }
        let mut message = message.lock();
        if let (Some(defaults), Some(headers)) = (&self.headers, headers_mut(&mut message)) {
            self.set_headers(defaults, headers)?;
        }
        if let Some(renderer) = &self.renderer {
            renderer.render(&mut message)?;
        }
        Ok(())
    }

    /// `setHeaders($message)`.
    fn set_headers(&self, defaults: &Headers, headers: &mut Headers) -> Result<()> {
        for (name, header) in defaults.all() {
            if !headers.has(name) {
                headers.add(header.clone())?;
                continue;
            }
            let rule = self
                .header_rules
                .iter()
                .find(|(n, _)| n == name)
                .map_or(Self::HEADER_SET_IF_EMPTY, |(_, rule)| *rule);
            match rule {
                Self::HEADER_REPLACE => {
                    headers.remove(name);
                    headers.add(header.clone())?;
                }
                Self::HEADER_ADD => {
                    if !Headers::is_unique_header(name) {
                        headers.add(header.clone())?;
                        continue;
                    }
                    let Some(Header::MailboxList(existing)) = headers.get_mut(name) else {
                        return Err(Error::new(
                            Class::Runtime,
                            format!("Unable to set header \"{name}\"."),
                        ));
                    };
                    Headers::check_header_class(header)?;
                    if let Header::MailboxList(header) = header {
                        existing.add_addresses(header.get_address_list().iter().cloned());
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl Callable for MessageListener {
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

impl EventSubscriber for MessageListener {
    fn subscribed_events(&self) -> Vec<(&'static str, Subscription)> {
        vec![(MessageEvent::CLASS, Subscription::Method("onMessage"))]
    }
}
