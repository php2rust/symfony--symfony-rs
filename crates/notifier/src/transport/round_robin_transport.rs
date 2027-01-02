//! Port of symfony/notifier Transport/RoundRobinTransport.php and
//! Transport/FailoverTransport.php: one type with a [`Kind`].
//!
//! Dead transports are keyed by object, as `SplObjectStorage` keys them:
//! the same transport object twice in the list is one dead entry.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/notifier Transport/RoundRobinTransport.php Transport/FailoverTransport.php

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::transport_interface::{SharedTransport, TransportInterface};
use crate::exception::{Class, TRANSPORT_EXCEPTION_INTERFACE};
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::{Error, Result};

/// `Symfony\Contracts\HttpClient\Exception\ExceptionInterface::class`.
const HTTP_CLIENT_EXCEPTION_INTERFACE: &str =
    "Symfony\\Contracts\\HttpClient\\Exception\\ExceptionInterface";

/// Which class the transport is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// `RoundRobinTransport`.
    RoundRobin,
    /// `FailoverTransport`.
    Failover,
}

#[derive(Debug)]
struct State {
    /// `$this->cursor`: -1 before the first send.
    cursor: i64,
    /// `$this->deadTransports`: the index of the first entry holding the
    /// transport object, and the time it failed.
    dead: Vec<(usize, f64)>,
    /// `FailoverTransport::$currentTransport`.
    current: Option<usize>,
}

/// `now()`: the global clock's time with the feature `clock` (PHP's
/// `class_exists(Clock::class)`), else `microtime(true)`.
#[cfg(feature = "clock")]
#[expect(
    clippy::cast_precision_loss,
    reason = "PHP adds the int timestamp to the float fraction"
)]
fn now() -> f64 {
    let now = symfony_clock::Clock::get().now();
    now.get_timestamp() as f64 + f64::from(now.get_microsecond()) / 1e6
}

/// The same without the clock component.
#[cfg(not(feature = "clock"))]
fn now() -> f64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// What makes `send()` try the next transport: an exception of a
/// transport or of the HTTP client, or a `RuntimeException` that wraps one
/// of the HTTP client.
fn is_transport_failure(error: &Error) -> bool {
    error.is_a(TRANSPORT_EXCEPTION_INTERFACE)
        || error.is_a(HTTP_CLIENT_EXCEPTION_INTERFACE)
        || (error.is_a(Class::Runtime.name().as_str())
            && error
                .previous()
                .is_some_and(|previous| is_http_client_exception(&**previous)))
}

/// `$exception instanceof HttpClientExceptionInterface`.
fn is_http_client_exception(error: &(dyn std::error::Error + Send + Sync + 'static)) -> bool {
    #[cfg(feature = "http-client")]
    if let Some(error) = error.downcast_ref::<symfony_http_client::Exception>() {
        return error.is_a(HTTP_CLIENT_EXCEPTION_INTERFACE);
    }
    error
        .downcast_ref::<Error>()
        .is_some_and(|error| error.is_a(HTTP_CLIENT_EXCEPTION_INTERFACE))
}

/// `class RoundRobinTransport` and `class FailoverTransport`.
pub struct RoundRobinTransport {
    kind: Kind,
    transports: Vec<SharedTransport>,
    retry_period: i64,
    state: Mutex<State>,
}

impl std::fmt::Debug for RoundRobinTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&TransportInterface::to_string(self))
    }
}

/// `new FailoverTransport($transports, $retryPeriod)`.
///
/// # Errors
///
/// `LogicException` without a transport.
pub fn failover_transport(
    transports: Vec<SharedTransport>,
    retry_period: Option<i64>,
) -> Result<RoundRobinTransport> {
    RoundRobinTransport::with_kind(Kind::Failover, transports, retry_period)
}

impl RoundRobinTransport {
    /// `RoundRobinTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Notifier\\Transport\\RoundRobinTransport";
    /// `FailoverTransport::class`.
    pub const FAILOVER_CLASS: &'static str =
        "Symfony\\Component\\Notifier\\Transport\\FailoverTransport";

    /// `new RoundRobinTransport($transports, $retryPeriod = 60)`.
    ///
    /// # Errors
    ///
    /// `LogicException` without a transport.
    pub fn new(transports: Vec<SharedTransport>, retry_period: Option<i64>) -> Result<Self> {
        Self::with_kind(Kind::RoundRobin, transports, retry_period)
    }

    fn with_kind(
        kind: Kind,
        transports: Vec<SharedTransport>,
        retry_period: Option<i64>,
    ) -> Result<Self> {
        let class = match kind {
            Kind::RoundRobin => Self::CLASS,
            Kind::Failover => Self::FAILOVER_CLASS,
        };
        if transports.is_empty() {
            return Err(Error::logic(format!(
                "\"{class}\" must have at least one transport configured."
            )));
        }
        Ok(Self {
            kind,
            transports,
            retry_period: retry_period.unwrap_or(60),
            state: Mutex::new(State {
                cursor: -1,
                dead: Vec::new(),
                current: None,
            }),
        })
    }

    /// The class.
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// `$this->transports`.
    pub fn transports(&self) -> &[SharedTransport] {
        &self.transports
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The index of the first entry holding the same transport object.
    fn object_index(&self, index: usize) -> usize {
        let transport = Arc::as_ptr(&self.transports[index]);
        self.transports
            .iter()
            .position(|t| std::ptr::addr_eq(Arc::as_ptr(t), transport))
            .unwrap_or(index)
    }

    fn move_cursor(&self, cursor: i64) -> i64 {
        let next = cursor + 1;
        if usize::try_from(next).is_ok_and(|next| next >= self.transports.len()) {
            0
        } else {
            next
        }
    }

    /// `getInitialCursor()`: a random transport for round robin, the
    /// first for failover.
    fn initial_cursor(&self) -> i64 {
        match self.kind {
            Kind::RoundRobin => {
                let mut bytes = [0u8; 8];
                // random_int(0, count - 1): an unbiased draw is not needed
                // for picking a start
                let _ = getrandom::fill(&mut bytes);
                let count = u64::try_from(self.transports.len()).unwrap_or(1);
                i64::try_from(u64::from_le_bytes(bytes) % count).unwrap_or(0)
            }
            Kind::Failover => 0,
        }
    }

    /// `RoundRobinTransport::getNextTransport($message)`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP compares the float now() with the int retry period"
    )]
    fn round_robin_next(
        &self,
        state: &mut State,
        message: &dyn MessageInterface,
        tried: &[usize],
    ) -> Option<usize> {
        if state.cursor == -1 {
            state.cursor = self.initial_cursor();
        }
        let mut cursor = state.cursor;
        loop {
            let position = usize::try_from(cursor).unwrap_or(0);
            if self.transports[position].supports(message) {
                let index = self.object_index(position);
                if !tried.contains(&index) {
                    match state.dead.iter().position(|(i, _)| *i == index) {
                        None => break,
                        Some(dead) => {
                            if now() - state.dead[dead].1 > self.retry_period as f64 {
                                state.dead.remove(dead);
                                break;
                            }
                        }
                    }
                }
            }
            cursor = self.move_cursor(cursor);
            if state.cursor == cursor {
                return None;
            }
        }
        state.cursor = self.move_cursor(cursor);
        usize::try_from(cursor).ok()
    }

    /// `getNextTransport($message)`. `tried` is `$this->triedTransports`:
    /// the transports (as [`Self::object_index`] gives them) that were
    /// already tried for the message being sent. Upstream keeps them in a
    /// property and sets it back after a nested send; here each `send()`
    /// holds its own.
    fn next_transport(&self, message: &dyn MessageInterface, tried: &[usize]) -> Option<usize> {
        let mut state = self.lock();
        match self.kind {
            Kind::RoundRobin => self.round_robin_next(&mut state, message, tried),
            Kind::Failover => {
                let current = state.current;
                let dead = current.is_none_or(|c| {
                    let index = self.object_index(c);
                    tried.contains(&index)
                        || state.dead.iter().any(|(i, _)| *i == index)
                        || !self.transports[c].supports(message)
                });
                if dead {
                    state.current = self.round_robin_next(&mut state, message, tried);
                }
                state.current
            }
        }
    }
}

impl TransportInterface for RoundRobinTransport {
    fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
        if !self.supports(message.as_ref()) {
            let class = match self.kind {
                Kind::RoundRobin => Self::CLASS,
                Kind::Failover => Self::FAILOVER_CLASS,
            };
            return Err(Error::logic(format!(
                "None of the configured Transports of \"{class}\" supports the given message."
            )));
        }

        let mut tried = Vec::new();
        let mut next = self.next_transport(message.as_ref(), &tried);
        if next.is_none() {
            // Every transport for the message is dead: try them again.
            let supported: Vec<usize> = (0..self.transports.len())
                .filter(|index| self.transports[*index].supports(message.as_ref()))
                .map(|index| self.object_index(index))
                .collect();
            self.lock().dead.retain(|(i, _)| !supported.contains(i));
            next = self.next_transport(message.as_ref(), &tried);
        }

        while let Some(index) = next {
            tried.push(self.object_index(index));
            match self.transports[index].send(message) {
                Ok(sent) => return Ok(sent),
                Err(e) if is_transport_failure(&e) => {
                    let mut state = self.lock();
                    let index = self.object_index(index);
                    let now = now();
                    match state.dead.iter_mut().find(|(i, _)| *i == index) {
                        Some(entry) => entry.1 = now,
                        None => state.dead.push((index, now)),
                    }
                }
                Err(e) => return Err(e),
            }
            next = self.next_transport(message.as_ref(), &tried);
        }

        Err(Error::new(Class::TransportGroup, "All transports failed."))
    }

    fn supports(&self, message: &dyn MessageInterface) -> bool {
        self.transports.iter().any(|t| t.supports(message))
    }

    fn to_string(&self) -> String {
        let symbol = match self.kind {
            Kind::RoundRobin => "&&",
            Kind::Failover => "||",
        };
        self.transports
            .iter()
            .map(|t| t.to_string())
            .collect::<Vec<_>>()
            .join(&format!(" {symbol} "))
    }
}

/// Upstream: symfony/notifier Tests/Transport/RoundRobinTransportTest.php
#[cfg(test)]
#[expect(
    non_snake_case,
    clippy::expect_used,
    reason = "test code: PHPUnit's test names, and a panic is a test failure"
)]
mod tests {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use php2rs_compatibility_tools::value::PhpArray;

    use super::*;
    use crate::message::SmsMessage;

    /// A mocked transport: the message it supports (`None`: each message),
    /// and the transport of its `SentMessage` (`None`: it throws).
    #[derive(Default)]
    struct MockTransport {
        supported: Option<SharedMessage>,
        sent: Option<&'static str>,
        before_failure: Option<Box<dyn Fn() + Send + Sync>>,
        supports_calls: AtomicUsize,
        send_calls: AtomicUsize,
    }

    impl MockTransport {
        fn calls(&self) -> usize {
            self.send_calls.load(Ordering::SeqCst)
        }
    }

    impl TransportInterface for MockTransport {
        fn send(&self, message: &SharedMessage) -> Result<Option<SentMessage>> {
            self.send_calls.fetch_add(1, Ordering::SeqCst);
            if let Some(transport) = self.sent {
                return Ok(Some(SentMessage::new(
                    message.clone(),
                    transport,
                    PhpArray::new(),
                )));
            }
            if let Some(before_failure) = &self.before_failure {
                before_failure();
            }
            Err(Error::transport("", ""))
        }

        fn supports(&self, message: &dyn MessageInterface) -> bool {
            self.supports_calls.fetch_add(1, Ordering::SeqCst);
            self.supported
                .as_ref()
                .is_none_or(|supported| std::ptr::addr_eq(message, Arc::as_ptr(supported)))
        }

        fn to_string(&self) -> String {
            String::new()
        }
    }

    fn message() -> SharedMessage {
        Arc::new(SmsMessage::new("0611223344", "subject", "", None).expect("a message"))
    }

    fn transport(
        supported: Option<&SharedMessage>,
        sent: Option<&'static str>,
    ) -> Arc<MockTransport> {
        Arc::new(MockTransport {
            supported: supported.cloned(),
            sent,
            ..MockTransport::default()
        })
    }

    /// A failing transport that first does `before_failure`.
    fn failing(before_failure: impl Fn() + Send + Sync + 'static) -> Arc<MockTransport> {
        Arc::new(MockTransport {
            before_failure: Some(Box::new(before_failure)),
            ..MockTransport::default()
        })
    }

    /// The round robin transport, with its cursor at 0.
    fn round_robin(
        transports: &[&Arc<MockTransport>],
        retry_period: Option<i64>,
    ) -> RoundRobinTransport {
        let transports = transports
            .iter()
            .map(|t| Arc::clone(t) as SharedTransport)
            .collect();
        let t = RoundRobinTransport::new(transports, retry_period).expect("a transport");
        t.lock().cursor = 0;
        t
    }

    fn assert_all_transports_failed(t: &RoundRobinTransport, message: &SharedMessage) {
        let error = t.send(message).expect_err("RuntimeException");
        assert!(error.is_a("Symfony\\Component\\Notifier\\Exception\\RuntimeException"));
        assert_eq!("All transports failed.", error.message());
    }

    fn sent_with(t: &RoundRobinTransport, message: &SharedMessage) -> String {
        let sent = t.send(message).expect("sent").expect("a message");
        sent.get_transport().to_owned()
    }

    #[test]
    fn testSendWhenTheOnlySupportingTransportIsDead() {
        let (sms, chat) = (message(), message());
        let sms_transport = transport(Some(&sms), None);
        let chat_transport = transport(Some(&chat), Some("chat"));
        let t = round_robin(&[&sms_transport, &chat_transport], None);

        assert_all_transports_failed(&t, &sms);
        assert_eq!("chat", sent_with(&t, &chat));
        assert_all_transports_failed(&t, &sms);

        // The transport selection stops after a full pass.
        assert!(chat_transport.supports_calls.load(Ordering::SeqCst) <= 10);
    }

    #[test]
    fn testSendKeepsSkippingDeadTransportsThatDoNotSupportTheMessage() {
        let (sms, chat) = (message(), message());
        let sms_transport = transport(Some(&sms), None);
        let dead_chat_transport = transport(Some(&chat), None);
        let chat_transport = transport(Some(&chat), Some("chat"));
        let t = round_robin(
            &[&sms_transport, &dead_chat_transport, &chat_transport],
            None,
        );

        t.send(&chat).expect("sent");
        assert_all_transports_failed(&t, &sms);
        assert_all_transports_failed(&t, &sms);
        t.send(&chat).expect("sent");

        assert_eq!(
            (2, 1, 2),
            (
                sms_transport.calls(),
                dead_chat_transport.calls(),
                chat_transport.calls()
            )
        );
    }

    #[test]
    fn testSendTriesEachTransportOnceWhenFailuresLastLongerThanTheRetryPeriod() {
        let fail = || failing(|| std::thread::sleep(Duration::from_millis(1)));
        let (t1, t2) = (fail(), fail());
        let t = round_robin(&[&t1, &t2], Some(0));

        assert_all_transports_failed(&t, &message());

        assert_eq!((1, 1), (t1.calls(), t2.calls()));
    }

    #[test]
    fn testSendRetriesADeadTransportWhenItsRetryPeriodEndsWhileTheOthersFail() {
        let shared: Arc<OnceLock<Arc<RoundRobinTransport>>> = Arc::default();
        let t1 = transport(None, None);
        let t2 = transport(None, Some("t2"));
        let of_t3 = Arc::clone(&shared);
        let t3 = failing(move || {
            // the retry period of $t2 ends
            let t = of_t3.get().expect("the transport");
            t.lock().dead.iter_mut().for_each(|(index, failed_at)| {
                if 1 == *index {
                    *failed_at = 0.0;
                }
            });
        });
        let t = round_robin(&[&t1, &t2, &t3], Some(0));
        t.lock().dead.push((1, f64::INFINITY));
        let t = shared.get_or_init(|| Arc::new(t));

        assert_eq!("t2", sent_with(t, &message()));
        assert_eq!((1, 1, 1), (t1.calls(), t2.calls(), t3.calls()));
    }
}
