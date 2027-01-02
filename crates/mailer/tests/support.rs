//! Helpers of the integration tests: e-mails, envelopes and mock
//! transports (the PHPUnit mocks of upstream).
//!
//! Upstream: none

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_rustfony_mailer::event::MessageEvent;
use php2rs_rustfony_mailer::transport::smtp::SmtpTransport;
use php2rs_rustfony_mailer::transport::{
    AbstractTransport, SendmailTransport, SharedTransport, TransportInterface,
};
use php2rs_rustfony_mailer::{Envelope, EnvelopeRef, Error, Result, SentMessage, SharedMessage};
use psr_log::{Context, LogLevel, LoggerInterface};
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_mime::part::Body;
use symfony_mime::{Address, Email};

use crate::smtp::dummy_stream::DummyStream;

/// `new Address($email)`.
pub fn address(email: &str) -> Address {
    Address::new(email, "").expect("valid address")
}

/// `(new Email())->from($from)->to($to)->text($text)`.
pub fn email(from: &str, to: &str, text: &str) -> Email {
    let mut email = Email::new(None, None);
    email.from([from]).expect("from");
    email.to([to]).expect("to");
    email.text(Some(Body::from(text)), "utf-8").expect("text");
    email
}

/// `new Envelope(new Address($sender), [new Address($recipient)])`.
pub fn envelope(sender: &str, recipient: &str) -> EnvelopeRef {
    EnvelopeRef::new(Envelope::new(address(sender), vec![address(recipient)]).expect("envelope"))
}

/// `new TransportException()`.
pub fn failure() -> Behavior {
    Behavior::Throw(Error::transport(""))
}

/// What a mock runs with each message.
type OnSend = Box<dyn Fn(&SharedMessage) + Send + Sync>;

/// What a mock answers to each message.
type Decide = Box<dyn Fn(&SharedMessage) -> Behavior + Send + Sync>;

/// What a mock transport does on `send()`.
#[derive(Clone)]
pub enum Behavior {
    /// Returns `null` (what a PHPUnit mock returns).
    Null,
    /// Throws this exception.
    Throw(Error),
}

/// A mocked `TransportInterface`: records its calls, answers as told
/// (the last behavior repeats).
pub struct MockTransport {
    name: String,
    behaviors: Mutex<Vec<Behavior>>,
    calls: Mutex<Vec<SharedMessage>>,
    on_send: Option<OnSend>,
    decide: Option<Decide>,
}

impl MockTransport {
    /// A mock that returns `null` for every message.
    pub fn new(name: &str) -> Arc<Self> {
        Self::with(name, vec![Behavior::Null])
    }

    /// A mock that answers the calls in turn.
    pub fn with(name: &str, behaviors: Vec<Behavior>) -> Arc<Self> {
        Arc::new(Self {
            name: name.to_owned(),
            behaviors: Mutex::new(behaviors),
            calls: Mutex::new(Vec::new()),
            on_send: None,
            decide: None,
        })
    }

    /// A mock that runs `on_send` with each message, then answers as
    /// told.
    pub fn inspecting(
        name: &str,
        behaviors: Vec<Behavior>,
        on_send: impl Fn(&SharedMessage) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: name.to_owned(),
            behaviors: Mutex::new(behaviors),
            calls: Mutex::new(Vec::new()),
            on_send: Some(Box::new(on_send)),
            decide: None,
        })
    }

    /// A mock that answers each message with `decide`.
    pub fn deciding(
        name: &str,
        decide: impl Fn(&SharedMessage) -> Behavior + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            name: name.to_owned(),
            behaviors: Mutex::new(Vec::new()),
            calls: Mutex::new(Vec::new()),
            on_send: None,
            decide: Some(Box::new(decide)),
        })
    }

    /// How many times `send()` was called.
    pub fn calls(&self) -> usize {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Whether `transport` is this mock (`assertSame`).
    pub fn is(self: &Arc<Self>, transport: &SharedTransport) -> bool {
        std::ptr::addr_eq(Arc::as_ptr(self), Arc::as_ptr(transport))
    }

    /// The transport, as `TransportInterface`.
    pub fn shared(self: &Arc<Self>) -> SharedTransport {
        Arc::clone(self) as SharedTransport
    }
}

impl fmt::Display for MockTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl TransportInterface for MockTransport {
    fn send(
        &self,
        message: &SharedMessage,
        _envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message.clone());
        if let Some(on_send) = &self.on_send {
            on_send(message);
        }
        let behavior = if let Some(decide) = &self.decide {
            decide(message)
        } else {
            let mut behaviors = self
                .behaviors
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if behaviors.len() > 1 {
                behaviors.remove(0)
            } else {
                behaviors[0].clone()
            }
        };
        match behavior {
            Behavior::Null => Ok(None),
            Behavior::Throw(error) => Err(error),
        }
    }
}

/// A mocked `LoggerInterface`: records the `error()` calls.
#[derive(Default)]
pub struct RecordingLogger {
    records: Mutex<Vec<(LogLevel, String, Context)>>,
}

impl RecordingLogger {
    /// The records: level, message, context.
    pub fn records(&self) -> Vec<(LogLevel, String, Context)> {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl LoggerInterface for RecordingLogger {
    fn log(&self, level: LogLevel, message: &str, context: Context) {
        self.records
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((level, message.to_owned(), context));
    }
}

/// The anonymous `AbstractTransport` subclass of testRejectMessage.
pub struct FakeTransport {
    /// The `AbstractTransport` part.
    pub base: AbstractTransport,
}

impl std::fmt::Display for FakeTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("fake://")
    }
}

impl TransportInterface for FakeTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&php2rs_rustfony_mailer::EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.base.send(&self.to_string(), message, envelope, |_| {
            panic!("This should never be called as message is rejected.")
        })
    }
}

/// A dispatcher whose first `MessageEvent` listener rejects the message;
/// the second must never run.
pub fn rejecting_dispatcher() -> Arc<EventDispatcher> {
    let dispatcher = Arc::new(EventDispatcher::new());
    dispatcher
        .add_listener(
            MessageEvent::CLASS,
            Listener::closure(|event, _, _| {
                event
                    .downcast_mut::<MessageEvent>()
                    .expect("a MessageEvent")
                    .reject();
                Ok(())
            }),
            255,
        )
        .expect("listener");
    dispatcher
        .add_listener(
            MessageEvent::CLASS,
            Listener::closure(|_, _, _| Err("Should never be called.".into())),
            0,
        )
        .expect("listener");
    dispatcher
}

/// The `AbstractTransport` subclass `fake://` of testRateLimiting: counts
/// what it sends.
pub struct CountingTransport {
    /// The `AbstractTransport` part.
    pub base: AbstractTransport,
    /// `$transport->sent`.
    pub sent: std::sync::atomic::AtomicUsize,
}

impl CountingTransport {
    /// The transport, with a dispatcher or without one.
    pub fn new(dispatcher: Option<Arc<EventDispatcher>>) -> Self {
        Self {
            base: AbstractTransport::new(dispatcher.map(|dispatcher| dispatcher as _), None),
            sent: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl fmt::Display for CountingTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("fake://")
    }
}

impl TransportInterface for CountingTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        self.base.send(&self.to_string(), message, envelope, |_| {
            self.sent.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(())
        })
    }

    fn abstract_transport(&self) -> Option<&AbstractTransport> {
        Some(&self.base)
    }
}

/// A limiter, and its factory, that never accepts.
#[derive(Clone)]
pub struct NeverLimiter(symfony_rate_limiter::RateLimit);

impl NeverLimiter {
    /// The limiter that gives `rate_limit`.
    pub const fn new(rate_limit: symfony_rate_limiter::RateLimit) -> Self {
        Self(rate_limit)
    }
}

impl symfony_rate_limiter::LimiterInterface for NeverLimiter {
    fn reserve(
        &self,
        _tokens: i64,
        _max_time: Option<f64>,
    ) -> std::result::Result<symfony_rate_limiter::Reservation, symfony_rate_limiter::Error> {
        Err(symfony_rate_limiter::Error::ReserveNotSupported(
            "NeverLimiter".to_owned(),
        ))
    }

    fn consume(
        &self,
        _tokens: i64,
    ) -> std::result::Result<symfony_rate_limiter::RateLimit, symfony_rate_limiter::Error> {
        Ok(self.0.clone())
    }

    fn reset(&self) -> std::result::Result<(), symfony_rate_limiter::Error> {
        Ok(())
    }
}

impl symfony_rate_limiter::RateLimiterFactoryInterface for NeverLimiter {
    fn create(
        &self,
        _key: Option<&str>,
    ) -> std::result::Result<
        Arc<dyn symfony_rate_limiter::LimiterInterface>,
        symfony_rate_limiter::Error,
    > {
        Ok(Arc::new(self.clone()))
    }
}

/// The anonymous transport of `MessageHandlerTest`: `send()` throws a
/// `RateLimitExceededException`.
pub struct RateLimitedTransport;

impl RateLimitedTransport {
    /// A transport that throws for `rate_limit` at each message.
    pub fn always(rate_limit: symfony_rate_limiter::RateLimit) -> SharedTransport {
        let transport = CountingTransport::new(None);
        transport
            .base
            .set_rate_limiter_factory(Arc::new(NeverLimiter(rate_limit)));
        Arc::new(transport)
    }
}

/// `new SmtpTransport($stream)`.
pub fn smtp(stream: &DummyStream) -> SharedTransport {
    Arc::new(SmtpTransport::new(Some(stream.boxed()), None, None))
}

/// A `SendmailTransport` in the interactive mode, whose `$transport` is
/// `new SmtpTransport($stream)`.
pub fn interactive_sendmail(stream: &DummyStream) -> SendmailTransport {
    let mut transport =
        SendmailTransport::new(Some("sendmail -bs"), None, None).expect("a transport");
    transport.set_transport(smtp(stream));
    transport
}
