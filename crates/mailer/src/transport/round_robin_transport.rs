//! Port of Symfony\Component\Mailer\Transport\RoundRobinTransport.php and
//! FailoverTransport.php: transports used in turn (round robin, from a
//! random one) or one until it fails (failover); a failed transport is
//! left out for `$retryPeriod` seconds.
//!
//! `FailoverTransport` extends `RoundRobinTransport` upstream: here it is
//! a [`Kind`] of the same type, whose `getNextTransport()`,
//! `getInitialCursor()` and `getNameSymbol()` differ.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/mailer Transport/RoundRobinTransport.php Transport/FailoverTransport.php

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use psr_log::{ContextValue, LoggerInterface, NullLogger};
use symfony_mime::AnyMessage;
use symfony_mime::part::{Body, TextPart};
use symfony_mime::raw_message::RawMessage;

use crate::exception::{Error, Result};
use crate::sent_message::SentMessage;
use crate::shared::{EnvelopeRef, SharedMessage};
use crate::transport::abstract_transport::clock_microtime;
use crate::transport::transport_interface::{SharedTransport, TransportInterface};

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
    /// `$this->deadTransports` (an `SplObjectStorage`): the index of the
    /// first entry holding the transport object, and the time of failure.
    dead: Vec<(usize, f64)>,
    /// `FailoverTransport::$currentTransport`.
    current: Option<usize>,
}

/// `class RoundRobinTransport` and `class FailoverTransport`.
pub struct RoundRobinTransport {
    kind: Kind,
    transports: Vec<SharedTransport>,
    retry_period: i64,
    logger: Arc<dyn LoggerInterface>,
    state: Mutex<State>,
}

impl fmt::Debug for RoundRobinTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

impl RoundRobinTransport {
    /// `RoundRobinTransport::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Mailer\\Transport\\RoundRobinTransport";
    /// `FailoverTransport::class`.
    pub const FAILOVER_CLASS: &'static str =
        "Symfony\\Component\\Mailer\\Transport\\FailoverTransport";

    /// `new RoundRobinTransport($transports, $retryPeriod = 60, $logger)`.
    ///
    /// # Errors
    ///
    /// The `TransportException` for no transport.
    pub fn new(
        transports: Vec<SharedTransport>,
        retry_period: Option<i64>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Self::with_kind(Kind::RoundRobin, transports, retry_period, logger)
    }

    /// `new FailoverTransport($transports, $retryPeriod = 60, $logger)`.
    ///
    /// # Errors
    ///
    /// The `TransportException` for no transport.
    pub fn failover(
        transports: Vec<SharedTransport>,
        retry_period: Option<i64>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        Self::with_kind(Kind::Failover, transports, retry_period, logger)
    }

    fn with_kind(
        kind: Kind,
        transports: Vec<SharedTransport>,
        retry_period: Option<i64>,
        logger: Option<Arc<dyn LoggerInterface>>,
    ) -> Result<Self> {
        let class = match kind {
            Kind::RoundRobin => Self::CLASS,
            Kind::Failover => Self::FAILOVER_CLASS,
        };
        if transports.is_empty() {
            return Err(Error::transport(format!(
                "\"{class}\" must have at least one transport configured."
            )));
        }
        Ok(Self {
            kind,
            transports,
            retry_period: retry_period.unwrap_or(60),
            logger: logger.unwrap_or_else(|| Arc::new(NullLogger)),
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

    /// `$this->retryPeriod`.
    pub fn retry_period(&self) -> i64 {
        self.retry_period
    }

    /// `$this->cursor` (tests read and set it by reflection).
    pub fn cursor(&self) -> i64 {
        self.lock().cursor
    }

    /// Sets `$this->cursor`.
    pub fn set_cursor(&self, cursor: i64) {
        self.lock().cursor = cursor;
    }

    /// `$this->deadTransports`: the dead transports, in the order they
    /// failed.
    pub fn dead_transports(&self) -> Vec<SharedTransport> {
        self.lock()
            .dead
            .iter()
            .map(|(i, _)| Arc::clone(&self.transports[*i]))
            .collect()
    }

    /// Sets the time at which the transport `index` failed (upstream's tests
    /// set `$this->deadTransports` by reflection).
    #[doc(hidden)]
    pub fn set_dead_transport(&self, index: usize, time: f64) {
        let mut state = self.lock();
        state.dead.retain(|(i, _)| *i != index);
        state.dead.push((index, time));
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The index of the first entry that holds the same transport object
    /// (`SplObjectStorage` keys by object).
    fn object_index(&self, index: usize) -> usize {
        let transport = Arc::as_ptr(&self.transports[index]);
        self.transports
            .iter()
            .position(|t| std::ptr::addr_eq(Arc::as_ptr(t), transport))
            .unwrap_or(index)
    }

    /// `isTransportDead()`: the transport failed, or it was tried for the
    /// message being sent.
    fn is_transport_dead(state: &State, tried: &[usize], index: usize) -> bool {
        tried.contains(&index) || state.dead.iter().any(|(i, _)| *i == index)
    }

    fn move_cursor(&self, cursor: i64) -> i64 {
        let next = cursor + 1;
        if usize::try_from(next).is_ok_and(|next| next >= self.transports.len()) {
            0
        } else {
            next
        }
    }

    /// `getInitialCursor()`: a random transport for round robin (so that,
    /// outside a daemon, the transports still rotate), the first for
    /// failover.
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

    /// `RoundRobinTransport::getNextTransport()`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "PHP compares the float microtime() with the int retry period"
    )]
    fn round_robin_next(&self, state: &mut State, tried: &[usize]) -> Option<usize> {
        if state.cursor == -1 {
            state.cursor = self.initial_cursor();
        }
        let mut cursor = state.cursor;
        loop {
            let index = self.object_index(usize::try_from(cursor).unwrap_or(0));
            if !tried.contains(&index) {
                let Some(position) = state.dead.iter().position(|(i, _)| *i == index) else {
                    break;
                };
                if clock_microtime() - state.dead[position].1 > self.retry_period as f64 {
                    state.dead.remove(position);
                    break;
                }
            }
            cursor = self.move_cursor(cursor);
            if state.cursor == cursor {
                return None;
            }
        }
        state.cursor = self.move_cursor(cursor);
        Some(usize::try_from(cursor).unwrap_or(0))
    }

    /// `stop()`: closes the connections of the transports.
    ///
    /// # Errors
    ///
    /// What the first `stop()` that fails throws.
    pub fn stop(&self) -> Result<()> {
        self.transports
            .iter()
            .try_for_each(|transport| transport.stop_connection())
    }

    /// `getNextTransport()`. `tried` is upstream's `$triedTransports`: the
    /// transports already tried for the message being sent. A nested send
    /// has its own list, which upstream restores after the nested send.
    fn next_transport(&self, tried: &[usize]) -> Option<usize> {
        let mut state = self.lock();
        match self.kind {
            Kind::RoundRobin => self.round_robin_next(&mut state, tried),
            Kind::Failover => {
                let current = state.current;
                if current
                    .is_none_or(|c| Self::is_transport_dead(&state, tried, self.object_index(c)))
                {
                    state.current = self.round_robin_next(&mut state, tried);
                }
                state.current
            }
        }
    }
}

/// The message that each transport can read: a generator and a stream that
/// is not seekable give their content only one time.
fn replayable(message: &SharedMessage) -> Result<SharedMessage> {
    let mut copy = message.lock().clone();
    match &mut copy {
        AnyMessage::Raw(raw) => return Ok(RawMessage::new(raw.to_string()?).into()),
        AnyMessage::Email(email) => {
            if let Some(text) = forward_body(email.get_text_body())? {
                let charset = email.get_text_charset().unwrap_or("utf-8").to_owned();
                email.text(Some(text), &charset)?;
            }
            if let Some(html) = forward_body(email.get_html_body())? {
                let charset = email.get_html_charset().unwrap_or("utf-8").to_owned();
                email.html(Some(html), &charset)?;
            }
        }
        AnyMessage::Message(_) => {}
    }
    Ok(SharedMessage::new(copy))
}

/// The content of a body that is a stream that is not seekable.
fn forward_body(body: Option<&Body>) -> Result<Option<Body>> {
    match body {
        Some(body @ Body::Stream(stream)) if !stream.is_seekable() => {
            let part = TextPart::new(body.clone(), None, "plain", None)?;
            Ok(Some(Body::String(part.get_body()?)))
        }
        _ => Ok(None),
    }
}

impl TransportInterface for RoundRobinTransport {
    fn send(
        &self,
        message: &SharedMessage,
        envelope: Option<&EnvelopeRef>,
    ) -> Result<Option<SentMessage>> {
        let message = if self.transports.len() > 1 {
            &replayable(message)?
        } else {
            message
        };
        let mut exception: Option<Error> = None;
        let mut tried = Vec::new();

        let mut next = self.next_transport(&tried);
        if next.is_none() {
            self.lock().dead.clear();
            next = self.next_transport(&tried);
        }

        while let Some(index) = next {
            tried.push(self.object_index(index));
            let transport = &self.transports[index];
            match transport.send(&message.clone_message(), envelope) {
                Ok(sent) => return Ok(sent),
                Err(e) if e.is_transport_exception() => {
                    let exception =
                        exception.get_or_insert_with(|| Error::transport("All transports failed."));
                    exception.append_debug(&format!("Transport \"{transport}\": {}\n", e.debug()));
                    self.logger.error(
                        &format!("Transport \"{transport}\" failed."),
                        vec![("exception".to_owned(), ContextValue::Exception(Arc::new(e)))],
                    );
                    let mut state = self.lock();
                    let now = clock_microtime();
                    let index = self.object_index(index);
                    match state.dead.iter_mut().find(|(i, _)| *i == index) {
                        Some(entry) => entry.1 = now,
                        None => state.dead.push((index, now)),
                    }
                    drop(state);
                    next = self.next_transport(&tried);
                }
                Err(e) => return Err(e),
            }
        }
        Err(exception.unwrap_or_else(|| Error::transport("No transports found.")))
    }

    fn stop_connection(&self) -> Result<()> {
        self.stop()
    }
}

impl fmt::Display for RoundRobinTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let symbol = match self.kind {
            Kind::RoundRobin => "roundrobin",
            Kind::Failover => "failover",
        };
        let names: Vec<String> = self.transports.iter().map(ToString::to_string).collect();
        write!(f, "{symbol}({})", names.join(" "))
    }
}
