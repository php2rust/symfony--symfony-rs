//! Port of Symfony\Component\Messenger\Middleware\FlowContextMiddleware.php:
//! carries the context of the message being handled over to the messages
//! dispatched while handling it.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/FlowContextMiddleware.php

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::{Middleware, MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{Result, thrown};
use crate::stamp::{
    CausationStamp, CorrelationStamp, DispatchAfterCurrentBusStamp, MessageIdStamp,
    PROPAGATED_STAMP_INTERFACE, ReceivedStamp,
};

/// Generates the message ids.
pub type GenerateId = Arc<dyn Fn() -> Result<String> + Send + Sync>;

/// The envelopes being handled, the innermost last.
#[derive(Clone, Default)]
struct Handling(Arc<Mutex<Vec<Envelope>>>);

impl Handling {
    fn last(&self) -> Option<Envelope> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .cloned()
    }

    /// `track($envelope, $stack, $next)`.
    fn track(
        &self,
        envelope: Envelope,
        stack: &dyn StackInterface,
        next: &Middleware,
    ) -> Result<Envelope> {
        struct Pop<'a>(&'a Handling);
        impl Drop for Pop<'_> {
            fn drop(&mut self) {
                self.0
                    .0
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .pop();
            }
        }

        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(envelope.clone());
        let _pop = Pop(self);
        next.handle(envelope, stack)
    }
}

/// `FlowContextMiddleware` (final). A nested dispatch inherits the
/// `PropagatedStampInterface` stamps of the message being handled, except
/// for the stamp classes it already carries. With identity stamps enabled,
/// each message also gets a `MessageIdStamp`, and a `CorrelationStamp` or
/// a `CausationStamp`. One instance shared by several buses propagates
/// across them.
pub struct FlowContextMiddleware {
    generate_id: Option<GenerateId>,
    handling: Handling,
}

impl fmt::Debug for FlowContextMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FlowContextMiddleware")
            .finish_non_exhaustive()
    }
}

/// `bin2hex(random_bytes(16))`.
pub(crate) fn random_id() -> Result<String> {
    use std::fmt::Write as _;

    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|_| thrown("Random\\RandomException", "Failed to read random bytes"))?;
    Ok(bytes.iter().fold(String::new(), |mut id, byte| {
        // writing to a string cannot fail
        let _ = write!(id, "{byte:02x}");
        id
    }))
}

impl FlowContextMiddleware {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\Middleware\\FlowContextMiddleware";

    /// `new FlowContextMiddleware($identityStamps, $generateId)`: 32
    /// random hexadecimal characters by default.
    pub fn new(identity_stamps: bool, generate_id: Option<GenerateId>) -> Self {
        Self {
            generate_id: identity_stamps
                .then(|| generate_id.unwrap_or_else(|| Arc::new(random_id))),
            handling: Handling::default(),
        }
    }

    /// `FlowContextMiddleware::propagate($envelope, $from)`: gives an
    /// envelope the `PropagatedStampInterface` stamps of another one,
    /// except for the stamp classes it already carries.
    pub fn propagate(mut envelope: Envelope, from: &Envelope) -> Envelope {
        for (class, stamps) in from.all() {
            if stamps
                .first()
                .is_some_and(|stamp| stamp.instance_of(PROPAGATED_STAMP_INTERFACE))
                && envelope.last(class).is_none()
            {
                envelope = envelope.with(stamps.iter().cloned());
            }
        }
        envelope
    }

    fn identify(
        mut envelope: Envelope,
        handled: Option<&Envelope>,
        generate_id: &GenerateId,
    ) -> Result<Envelope> {
        let id_of = |envelope: &Envelope| {
            envelope
                .last_of::<MessageIdStamp>(MessageIdStamp::CLASS)
                .map(|stamp| stamp.get_id().clone())
        };
        let message_id = if let Some(id) = id_of(&envelope) {
            id
        } else {
            let id = generate_id()?;
            envelope = envelope.with_stamp(MessageIdStamp::new(id.clone()));
            id
        };

        match handled {
            None => {
                if envelope.last(CorrelationStamp::CLASS).is_none() {
                    envelope = envelope.with_stamp(CorrelationStamp::new(message_id));
                }
            }
            // a message dispatched again while it is handled, as the sync transport does, is not its own cause
            Some(handled) => {
                if envelope.last(CausationStamp::CLASS).is_none()
                    && let Some(caused_by) = id_of(handled).filter(|id| *id != message_id)
                {
                    envelope = envelope.with_stamp(CausationStamp::new(caused_by));
                }
            }
        }
        Ok(envelope)
    }
}

impl MiddlewareInterface for FlowContextMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, mut envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let handled = self.handling.last();

        if let Some(generate_id) = &self.generate_id {
            envelope = Self::identify(envelope, handled.as_ref(), generate_id)?;
        }

        if let Some(handled) = &handled
            && envelope.last(ReceivedStamp::CLASS).is_none()
        {
            envelope = Self::propagate(envelope, handled);
        }

        if envelope.last(DispatchAfterCurrentBusStamp::CLASS).is_some() {
            let stack = ResumeStack {
                stack: stack.fork(),
                handling: self.handling.clone(),
                tracking: Arc::default(),
            };

            return stack.next().handle(envelope, &stack);
        }

        let next = stack.next();
        self.handling.track(envelope, stack, &next)
    }
}

/// The stack of `trackOnResume()`: tracks the envelope each time the rest
/// of the stack starts handling it, also when
/// `DispatchAfterCurrentBusMiddleware` resumes it later.
struct ResumeStack {
    stack: Box<dyn StackInterface>,
    handling: Handling,
    /// Shared with the forks: they stand for the same PHP object.
    tracking: Arc<AtomicBool>,
}

impl StackInterface for ResumeStack {
    fn next(&self) -> Middleware {
        let next = self.stack.next();
        if self.tracking.load(Ordering::SeqCst) {
            return next;
        }

        Arc::new(ResumeMiddleware {
            next,
            handling: self.handling.clone(),
            tracking: Arc::clone(&self.tracking),
        })
    }

    fn fork(&self) -> Box<dyn StackInterface> {
        Box::new(Self {
            stack: self.stack.fork(),
            handling: self.handling.clone(),
            tracking: Arc::clone(&self.tracking),
        })
    }
}

/// The next middleware of a `ResumeStack` that is not tracking yet.
struct ResumeMiddleware {
    next: Middleware,
    handling: Handling,
    tracking: Arc<AtomicBool>,
}

impl MiddlewareInterface for ResumeMiddleware {
    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        struct Stop<'a>(&'a AtomicBool);
        impl Drop for Stop<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::SeqCst);
            }
        }

        self.tracking.store(true, Ordering::SeqCst);
        let _stop = Stop(&self.tracking);
        self.handling.track(envelope, stack, &self.next)
    }
}
