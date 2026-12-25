//! Port of Symfony\Component\Console\SignalRegistry\SignalRegistry.php:
//! the handlers of each signal, and a stack of them for nested commands.
//!
//! The registry installs its own `handle()` as the signal's pcntl handler
//! (see [`crate::pcntl`]); a clone shares the same handlers (PHP's object
//! handle). `handle()` calls a copy of the handler list, so a handler
//! may register, push or pop.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/console SignalRegistry/SignalRegistry.php

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use crate::exception::Result;
use crate::pcntl::{self, SignalCallback, SignalDisposition};

/// A handler a registry calls: `($signal, $hasNext)`.
pub type SignalHandler = Arc<dyn Fn(i64, bool) -> Result<()> + Send + Sync>;

type Handlers = BTreeMap<i64, Vec<SignalHandler>>;

#[derive(Default)]
struct State {
    /// `$signalHandlers`.
    signal_handlers: Handlers,
    /// `$stack`.
    stack: Vec<Handlers>,
    /// `$originalHandlers`.
    original_handlers: BTreeMap<i64, SignalDisposition>,
    /// `$alarmScheduled`.
    alarm_scheduled: bool,
}

/// `[$this, 'handle']` of every registry there is.
static HANDLES: Mutex<Vec<WeakCallback>> = Mutex::new(Vec::new());

/// A [`SignalCallback`] that does not keep its registry.
type WeakCallback = Weak<dyn Fn(i64) -> Result<()> + Send + Sync>;

/// `SignalRegistry`.
#[derive(Clone)]
pub struct SignalRegistry {
    state: Arc<Mutex<State>>,
    /// `[$this, 'handle']`.
    handle: SignalCallback,
}

impl std::fmt::Debug for SignalRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignalRegistry").finish_non_exhaustive()
    }
}

impl Default for SignalRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SignalRegistry {
    /// `new SignalRegistry()`: turns on asynchronous signals.
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(State::default()));
        let weak: Weak<Mutex<State>> = Arc::downgrade(&state);
        let handle: SignalCallback = Arc::new(move |signal| match weak.upgrade() {
            Some(state) => handle(&state, signal),
            None => Ok(()),
        });
        {
            let mut handles = HANDLES.lock().unwrap_or_else(PoisonError::into_inner);
            handles.retain(|handle| handle.strong_count() > 0);
            handles.push(Arc::downgrade(&handle));
        }
        pcntl::pcntl_async_signals(Some(true));
        Self { state, handle }
    }

    /// `\is_array($handler) && $handler[0] instanceof SignalRegistry`:
    /// whether the handler is a registry's.
    pub fn is_handler(handler: &SignalDisposition) -> bool {
        handler.callback().is_some_and(|callback| {
            HANDLES
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
                .filter_map(Weak::upgrade)
                .any(|handle| pcntl::same_callback(&handle, callback))
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn handle_disposition(&self) -> SignalDisposition {
        SignalDisposition::Handler(Arc::clone(&self.handle))
    }

    /// `register($signal, $signalHandler)`.
    ///
    /// # Errors
    ///
    /// What `pcntl_signal()` throws for `signal`.
    pub fn register(&self, signal: i64, signal_handler: SignalHandler) -> Result<()> {
        let previous = pcntl::pcntl_signal_get_handler(signal)?;
        {
            let mut state = self.state();
            state
                .original_handlers
                .entry(signal)
                .or_insert_with(|| previous.clone());

            let handlers = state.signal_handlers.entry(signal).or_insert_with(|| {
                let mut handlers: Vec<SignalHandler> = Vec::new();
                if let Some(previous) = previous.callback()
                    && !pcntl::same_callback(previous, &self.handle)
                {
                    let previous = Arc::clone(previous);
                    handlers.push(Arc::new(move |signal, _| previous(signal)));
                }
                handlers
            });
            handlers.push(signal_handler);
        }

        pcntl::pcntl_signal(signal, self.handle_disposition())?;
        Ok(())
    }

    /// `SignalRegistry::isSupported()`: this port's pcntl emulation is
    /// always there.
    pub fn is_supported() -> bool {
        true
    }

    /// `handle($signal)`.
    ///
    /// # Errors
    ///
    /// What a handler throws.
    pub fn handle(&self, signal: i64) -> Result<()> {
        handle(&self.state, signal)
    }

    /// `pushCurrentHandlers()`: pushes the current active handlers onto
    /// the stack and clears the active list.
    ///
    /// # Errors
    ///
    /// What `pcntl_signal()` throws.
    pub fn push_current_handlers(&self) -> Result<()> {
        let restore: Vec<(i64, SignalDisposition)> = {
            let state = self.state();
            state
                .signal_handlers
                .keys()
                .filter_map(|signal| {
                    state
                        .original_handlers
                        .get(signal)
                        .map(|original| (*signal, original.clone()))
                })
                .collect()
        };
        // Restore the original OS-level disposition while the active map is empty,
        // so signals are not routed through handle() without a registered handler.
        for (signal, original) in restore {
            pcntl::pcntl_signal(signal, original)?;
        }

        let mut state = self.state();
        let current = std::mem::take(&mut state.signal_handlers);
        state.stack.push(current);
        Ok(())
    }

    /// `popPreviousHandlers()`: restores the previous handlers from the
    /// stack, and the original handler of a signal no scope owns anymore.
    ///
    /// # Errors
    ///
    /// What `pcntl_signal()` throws.
    pub fn pop_previous_handlers(&self) -> Result<()> {
        let (previous, popped_only) = {
            let mut state = self.state();
            let popped = std::mem::take(&mut state.signal_handlers);
            let previous = state.stack.pop().unwrap_or_default();

            // Expose a transitional superset so handle() never reads a missing key
            // if a signal lands while the OS-level handlers below are being swapped.
            let mut superset = previous.clone();
            for (signal, handlers) in &popped {
                superset.entry(*signal).or_insert_with(|| handlers.clone());
            }
            state.signal_handlers = superset;

            let popped_only: Vec<(i64, SignalDisposition)> = popped
                .keys()
                .filter(|signal| !previous.contains_key(signal))
                .filter_map(|signal| {
                    state
                        .original_handlers
                        .get(signal)
                        .map(|original| (*signal, original.clone()))
                })
                .collect();
            (previous, popped_only)
        };

        // Reinstall the registry handler for signals owned by the restored scope.
        for signal in previous.keys() {
            pcntl::pcntl_signal(*signal, self.handle_disposition())?;
        }

        // Restore the original OS-level handler for signals no scope owns anymore.
        for (signal, original) in popped_only {
            // The default action of SIGALRM kills the process, so an alarm must not outlive the last handler.
            // The signal is ignored first so that an alarm raised meanwhile is neither fatal nor rescheduled.
            if pcntl::SIGALRM == signal && matches!(original, SignalDisposition::Default) {
                let is_last = {
                    let mut state = self.state();
                    let is_last = state.alarm_scheduled
                        && !state.stack.iter().any(|h| h.contains_key(&signal));
                    if is_last {
                        state.alarm_scheduled = false;
                    }
                    is_last
                };
                if is_last {
                    pcntl::pcntl_signal(signal, SignalDisposition::Ignore)?;
                    pcntl::pcntl_alarm(0);
                }
            }

            pcntl::pcntl_signal(signal, original)?;
        }

        self.state().signal_handlers = previous;
        Ok(())
    }

    /// `scheduleAlarm($seconds)`.
    pub fn schedule_alarm(&self, seconds: i64) {
        pcntl::pcntl_alarm(seconds);
        self.state().alarm_scheduled = seconds > 0;
    }

    /// The active handlers of `signal` (`$signalHandlers[$signal] ?? []`,
    /// which the upstream tests read by reflection).
    pub fn handlers_for_signal(&self, signal: i64) -> Vec<SignalHandler> {
        self.state()
            .signal_handlers
            .get(&signal)
            .cloned()
            .unwrap_or_default()
    }
}

/// `handle($signal)` on a registry's state. (PHP delays an alarm that is
/// raised while a class is autoloaded; Rust loads no class.)
fn handle(state: &Mutex<State>, signal: i64) -> Result<()> {
    let handlers = state
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .signal_handlers
        .get(&signal)
        .cloned()
        .unwrap_or_default();
    let count = handlers.len();
    for (i, signal_handler) in handlers.iter().enumerate() {
        let has_next = i + 1 != count;
        signal_handler(signal, has_next)?;
    }
    Ok(())
}
