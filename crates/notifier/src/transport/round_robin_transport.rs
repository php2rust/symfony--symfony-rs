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
use crate::exception::TRANSPORT_EXCEPTION_INTERFACE;
use crate::message::{MessageInterface, SentMessage, SharedMessage};
use crate::{Error, Result};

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
    fn round_robin_next(&self, state: &mut State, message: &dyn MessageInterface) -> Option<usize> {
        if state.cursor == -1 {
            state.cursor = self.initial_cursor();
        }
        let mut cursor = state.cursor;
        loop {
            let position = usize::try_from(cursor).unwrap_or(0);
            if !self.transports[position].supports(message) {
                cursor = self.move_cursor(cursor);
                continue;
            }
            let index = self.object_index(position);
            match state.dead.iter().position(|(i, _)| *i == index) {
                None => break,
                Some(dead) => {
                    if now() - state.dead[dead].1 > self.retry_period as f64 {
                        state.dead.remove(dead);
                        break;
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

    /// `getNextTransport($message)`.
    fn next_transport(&self, message: &dyn MessageInterface) -> Option<usize> {
        let mut state = self.lock();
        match self.kind {
            Kind::RoundRobin => self.round_robin_next(&mut state, message),
            Kind::Failover => {
                let current = state.current;
                let dead = current.is_none_or(|c| {
                    let index = self.object_index(c);
                    state.dead.iter().any(|(i, _)| *i == index)
                });
                if dead {
                    state.current = self.round_robin_next(&mut state, message);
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
        while let Some(index) = self.next_transport(message.as_ref()) {
            match self.transports[index].send(message) {
                Ok(sent) => return Ok(sent),
                Err(e) if e.is_a(TRANSPORT_EXCEPTION_INTERFACE) => {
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
        }
        Err(Error::runtime("All transports failed."))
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
