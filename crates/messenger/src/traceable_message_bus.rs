//! Port of Symfony\Component\Messenger\TraceableMessageBus.php: records
//! each dispatch, with its stamps, its caller and its exception.
//!
//! PHP finds the caller in `debug_backtrace()`; here it is the location
//! of the first call that is not a `dispatch()` of a bus or
//! `HandleTrait::handle()`, which carry `#[track_caller]`.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger TraceableMessageBus.php

use std::fmt;
use std::panic::Location;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use php2rs_compatibility_tools::value::{Object, clock};

use crate::Envelope;
use crate::exception::{Result, Throwable};
use crate::message_bus::MessageBusInterface;
use crate::stamp::Stamp;

/// `array{name: string, file: string|null, line: int|null}`: where
/// `dispatch()` was called.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    /// The file name without its directory.
    pub name: String,
    pub file: Option<String>,
    pub line: Option<u32>,
}

impl Caller {
    fn of(location: &Location<'_>) -> Self {
        let file = location.file().to_owned();
        let normalized = file.replace('\\', "/");
        let name = normalized
            .rsplit_once('/')
            .map_or(normalized.as_str(), |(_, name)| name)
            .to_owned();
        Self {
            name,
            file: Some(file),
            line: Some(location.line()),
        }
    }
}

/// One entry of `getDispatchedMessages()`.
#[derive(Debug, Clone)]
pub struct DispatchedMessage {
    pub stamps: Vec<Stamp>,
    pub message: Object,
    pub caller: Caller,
    /// `microtime(true)` before the dispatch.
    pub call_time: f64,
    pub exception: Option<Throwable>,
    pub stamps_after_dispatch: Vec<Stamp>,
}

/// `$disabled`: whether tracing is off.
pub type Disabled = Arc<dyn Fn() -> bool + Send + Sync>;

/// `TraceableMessageBus`.
pub struct TraceableMessageBus {
    decorated_bus: Arc<dyn MessageBusInterface>,
    disabled: Option<Disabled>,
    dispatched_messages: Mutex<Vec<DispatchedMessage>>,
}

impl fmt::Debug for TraceableMessageBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TraceableMessageBus")
            .finish_non_exhaustive()
    }
}

/// `array_merge([], ...array_values($envelope->all()))`.
fn all_stamps(envelope: &Envelope) -> Vec<Stamp> {
    envelope
        .all()
        .iter()
        .flat_map(|(_, stamps)| stamps.iter().cloned())
        .collect()
}

impl TraceableMessageBus {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\TraceableMessageBus";

    /// `new TraceableMessageBus($decoratedBus, $disabled)`.
    pub fn new(decorated_bus: Arc<dyn MessageBusInterface>, disabled: Option<Disabled>) -> Self {
        Self {
            decorated_bus,
            disabled,
            dispatched_messages: Mutex::new(Vec::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<DispatchedMessage>> {
        self.dispatched_messages
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// `getDispatchedMessages()`.
    pub fn get_dispatched_messages(&self) -> Vec<DispatchedMessage> {
        self.lock().clone()
    }

    /// `reset()`.
    pub fn reset(&self) {
        self.lock().clear();
    }
}

impl MessageBusInterface for TraceableMessageBus {
    #[track_caller]
    fn dispatch(&self, message: Object, stamps: Vec<Stamp>) -> Result<Envelope> {
        let caller = Location::caller();
        if self.disabled.as_ref().is_some_and(|disabled| disabled()) {
            return self.decorated_bus.dispatch(message, stamps);
        }

        let envelope = Envelope::wrap(Arc::clone(&message), stamps.clone());
        let traced_stamps = all_stamps(&envelope);
        let traced_message = Arc::clone(envelope.get_message());
        let call_time = clock::microtime();

        let result = self.decorated_bus.dispatch(message, stamps);
        let (exception, after) = match &result {
            Ok(dispatched) => (None, dispatched),
            Err(e) => (Some(Arc::clone(e)), &envelope),
        };
        let entry = DispatchedMessage {
            stamps: traced_stamps,
            message: traced_message,
            caller: Caller::of(caller),
            call_time,
            exception,
            stamps_after_dispatch: all_stamps(after),
        };
        self.lock().push(entry);

        result
    }
}
