//! The test doubles: the dummy messages and PHPUnit's mocks of
//! `TransportInterface`, `MessageBusInterface` and
//! `EventDispatcherInterface`.
//!
//! Upstream: symfony/notifier Tests/Transport/DummyMessage.php Tests/Message/DummyMessageWithTransport.php Tests/Message/DummyMessageWithoutTransport.php

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use php2rs_compatibility_tools::value::{PhpArray, PhpObject};
use php2rs_rustfony_notifier::Error;
use php2rs_rustfony_notifier::bus::MessageBus;
use php2rs_rustfony_notifier::event::{FailedMessageEvent, MessageEvent, SentMessageEvent};
use php2rs_rustfony_notifier::message::{
    MessageInterface, SentMessage, SharedMessage, SharedOptions,
};
use php2rs_rustfony_notifier::transport::{SharedTransport, TransportInterface};
use symfony_event_dispatcher_contracts::{EventDispatcherInterface, EventObject, Throwable};

/// `DummyMessage`, `DummyMessageWithTransport` and
/// `DummyMessageWithoutTransport`.
#[derive(Debug)]
pub struct DummyMessage {
    class: &'static str,
    transport: Option<&'static str>,
}

impl DummyMessage {
    /// `new DummyMessage()`.
    pub fn shared() -> SharedMessage {
        Arc::new(Self {
            class: "Symfony\\Component\\Notifier\\Tests\\Transport\\DummyMessage",
            transport: None,
        })
    }

    /// `new DummyMessageWithTransport()`.
    pub fn with_transport() -> SharedMessage {
        Arc::new(Self {
            class: "Symfony\\Component\\Notifier\\Tests\\Message\\DummyMessageWithTransport",
            transport: Some("transport"),
        })
    }

    /// `new DummyMessageWithoutTransport()`.
    pub fn without_transport() -> SharedMessage {
        Arc::new(Self {
            class: "Symfony\\Component\\Notifier\\Tests\\Message\\DummyMessageWithoutTransport",
            transport: None,
        })
    }
}

impl MessageInterface for DummyMessage {
    fn recipient_id(&self) -> Option<String> {
        Some("recipient_id".to_owned())
    }

    fn subject(&self) -> String {
        "subject".to_owned()
    }

    fn options(&self) -> Option<SharedOptions> {
        None
    }

    fn transport(&self) -> Option<String> {
        self.transport.map(str::to_owned)
    }
}

impl PhpObject for DummyMessage {
    fn class(&self) -> &str {
        self.class
    }

    fn properties(&self) -> PhpArray {
        PhpArray::new()
    }
}

/// What a mocked `send()` does.
pub enum Send {
    /// `willReturn(new SentMessage($message, $transport))`.
    Sent(&'static str),
    /// `willThrowException($this->createStub(TransportExceptionInterface::class))`.
    Throw,
}

/// A mocked `TransportInterface`.
pub struct MockTransport {
    name: &'static str,
    supports: bool,
    sends: Mutex<VecDeque<Send>>,
    send_calls: AtomicUsize,
    supports_calls: AtomicUsize,
    to_string_calls: AtomicUsize,
}

impl MockTransport {
    /// A transport that supports the messages (`supports()` is `true`) and
    /// sends as `sends` says, one entry per call (the last one again).
    pub fn new(name: &'static str, supports: bool, sends: Vec<Send>) -> Arc<Self> {
        Arc::new(Self {
            name,
            supports,
            sends: Mutex::new(sends.into()),
            send_calls: AtomicUsize::new(0),
            supports_calls: AtomicUsize::new(0),
            to_string_calls: AtomicUsize::new(0),
        })
    }

    /// The transport, shared.
    pub fn shared(self: &Arc<Self>) -> SharedTransport {
        self.clone()
    }

    /// How many times `send()` was called.
    pub fn send_calls(&self) -> usize {
        self.send_calls.load(Ordering::SeqCst)
    }

    /// How many times `supports()` was called.
    pub fn supports_calls(&self) -> usize {
        self.supports_calls.load(Ordering::SeqCst)
    }

    /// How many times `__toString()` was called.
    pub fn to_string_calls(&self) -> usize {
        self.to_string_calls.load(Ordering::SeqCst)
    }
}

impl TransportInterface for MockTransport {
    fn send(
        &self,
        message: &SharedMessage,
    ) -> php2rs_rustfony_notifier::Result<Option<SentMessage>> {
        self.send_calls.fetch_add(1, Ordering::SeqCst);
        let mut sends = self.sends.lock().expect("lock");
        let send = if sends.len() > 1 {
            sends.pop_front()
        } else {
            None
        };
        let send = send.as_ref().or_else(|| sends.front());
        match send {
            None => Ok(None),
            Some(Send::Sent(transport)) => Ok(Some(SentMessage::new(
                message.clone(),
                *transport,
                PhpArray::new(),
            ))),
            Some(Send::Throw) => Err(Error::transport("", "")),
        }
    }

    fn supports(&self, _message: &dyn MessageInterface) -> bool {
        self.supports_calls.fetch_add(1, Ordering::SeqCst);
        self.supports
    }

    fn to_string(&self) -> String {
        self.to_string_calls.fetch_add(1, Ordering::SeqCst);
        self.name.to_owned()
    }
}

/// A mocked `MessageBusInterface`: it keeps the dispatched messages.
#[derive(Default)]
pub struct MockBus {
    pub messages: Mutex<Vec<SharedMessage>>,
}

impl MessageBus for MockBus {
    fn dispatch(&self, message: &SharedMessage) -> php2rs_rustfony_notifier::Result<()> {
        self.messages.lock().expect("lock").push(message.clone());
        Ok(())
    }
}

/// A mocked `EventDispatcherInterface`: it keeps the Debug text of the
/// dispatched events.
#[derive(Default)]
pub struct MockDispatcher {
    pub events: Mutex<Vec<String>>,
}

impl EventDispatcherInterface for MockDispatcher {
    fn dispatch(&self, event: &mut dyn EventObject, _name: Option<&str>) -> Result<(), Throwable> {
        let text = if let Some(e) = event.downcast_mut::<MessageEvent>() {
            format!("{e:?}")
        } else if let Some(e) = event.downcast_mut::<SentMessageEvent>() {
            format!("{e:?}")
        } else if let Some(e) = event.downcast_mut::<FailedMessageEvent>() {
            format!("{e:?}")
        } else {
            event.class().to_owned()
        };
        self.events.lock().expect("lock").push(text);
        Ok(())
    }
}

type Supports = dyn Fn(&dyn MessageInterface) -> bool + std::marker::Send + Sync;
type Sends = dyn Fn(&SharedMessage) -> php2rs_rustfony_notifier::Result<SentMessage>
    + std::marker::Send
    + Sync;

/// A mocked `TransportInterface` with `willReturnCallback()`.
pub struct CallbackTransport {
    supports: Box<Supports>,
    send: Box<Sends>,
    send_calls: AtomicUsize,
}

impl CallbackTransport {
    /// A transport that supports the messages `supports` accepts.
    pub fn with_supports(
        supports: impl Fn(&dyn MessageInterface) -> bool + std::marker::Send + Sync + 'static,
        send: impl Fn(&SharedMessage) -> php2rs_rustfony_notifier::Result<SentMessage>
        + std::marker::Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            supports: Box::new(supports),
            send: Box::new(send),
            send_calls: AtomicUsize::new(0),
        })
    }

    /// A transport that supports each message.
    pub fn new(
        send: impl Fn(&SharedMessage) -> php2rs_rustfony_notifier::Result<SentMessage>
        + std::marker::Send
        + Sync
        + 'static,
    ) -> Arc<Self> {
        Self::with_supports(|_| true, send)
    }

    /// The transport, shared.
    pub fn shared(self: &Arc<Self>) -> SharedTransport {
        self.clone()
    }

    /// How many times `send()` was called.
    pub fn send_calls(&self) -> usize {
        self.send_calls.load(Ordering::SeqCst)
    }
}

impl TransportInterface for CallbackTransport {
    fn send(
        &self,
        message: &SharedMessage,
    ) -> php2rs_rustfony_notifier::Result<Option<SentMessage>> {
        self.send_calls.fetch_add(1, Ordering::SeqCst);
        (self.send)(message).map(Some)
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        (self.supports)(message)
    }

    fn to_string(&self) -> String {
        String::new()
    }
}

/// `new SentMessage($message, $transport)`.
pub fn sent(message: &SharedMessage, transport: &str) -> SentMessage {
    SentMessage::new(message.clone(), transport, PhpArray::new())
}

/// `$message === $expected`.
pub fn is_same(message: &dyn MessageInterface, expected: &SharedMessage) -> bool {
    std::ptr::addr_eq(message, Arc::as_ptr(expected))
}
