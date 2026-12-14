//! Port of Symfony\Component\Scheduler\Schedule.php: the recurring
//! messages of a schedule, its lock, its state cache and its listeners.
//!
//! A schedule is a shared object: [`Schedule::new`] gives an `Arc`, and
//! the methods change it through a lock and return it for chaining.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Schedule.php

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use symfony_event_dispatcher::{EventDispatcherInterface, Listener};
use symfony_lock::LockInterface;

use crate::event::{FailureEvent, PostRunEvent, PreRunEvent};
use crate::exception::{Error, Result};
use crate::generator::checkpoint::StateCache;
use crate::recurring_message::RecurringMessage;
use crate::schedule_provider_interface::ScheduleProviderInterface;

#[derive(Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the two flags of the PHP class"
)]
struct State {
    messages: Vec<(String, RecurringMessage)>,
    lock: Option<Arc<dyn LockInterface>>,
    cache: Option<StateCache>,
    should_restart: bool,
    only_last_missed: bool,
}

/// `Schedule`.
pub struct Schedule {
    me: Weak<Self>,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    state: Mutex<State>,
}

impl fmt::Debug for Schedule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = self.state();
        f.debug_struct("Schedule")
            .field("messages", &state.messages)
            .field("lock", &state.lock.is_some())
            .field("state", &state.cache)
            .field("should_restart", &state.should_restart)
            .field("only_last_missed", &state.only_last_missed)
            .finish_non_exhaustive()
    }
}

impl Schedule {
    /// `Schedule::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Schedule";

    /// `new Schedule($dispatcher)`.
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            dispatcher,
            state: Mutex::new(State::default()),
        })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `with($message, ...$messages)`: a new schedule with the same
    /// dispatcher and only these messages.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a message whose id is already there.
    pub fn with(&self, messages: impl IntoIterator<Item = RecurringMessage>) -> Result<Arc<Self>> {
        let schedule = Self::new(self.dispatcher.clone());
        schedule.do_add(messages)?;
        Ok(schedule)
    }

    /// `add($message, ...$messages)`.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a message whose id is already there; the
    /// messages before it stay added.
    pub fn add(&self, messages: impl IntoIterator<Item = RecurringMessage>) -> Result<&Self> {
        self.set_restart(true);
        self.do_add(messages)?;
        Ok(self)
    }

    fn do_add(&self, messages: impl IntoIterator<Item = RecurringMessage>) -> Result<()> {
        let mut state = self.state();
        for message in messages {
            let id = message.get_id();
            if state.messages.iter().any(|(i, _)| *i == id) {
                return Err(Error::logic("Duplicated schedule message."));
            }
            state.messages.push((id, message));
        }
        Ok(())
    }

    /// `remove($message)`.
    pub fn remove(&self, message: &RecurringMessage) -> &Self {
        self.remove_by_id(&message.get_id())
    }

    /// `removeById($id)`.
    pub fn remove_by_id(&self, id: &str) -> &Self {
        self.state().messages.retain(|(i, _)| i != id);
        self.set_restart(true);
        self
    }

    /// `clear()`.
    pub fn clear(&self) -> &Self {
        self.state().messages.clear();
        self.set_restart(true);
        self
    }

    /// `lock($lock)`.
    pub fn lock(&self, lock: Arc<dyn LockInterface>) -> &Self {
        self.state().lock = Some(lock);
        self
    }

    /// `getLock()`.
    pub fn get_lock(&self) -> Option<Arc<dyn LockInterface>> {
        self.state().lock.clone()
    }

    /// `stateful($state)`.
    pub fn stateful(&self, state: StateCache) -> &Self {
        self.state().cache = Some(state);
        self
    }

    /// `getState()`.
    pub fn get_state(&self) -> Option<StateCache> {
        self.state().cache.clone()
    }

    /// `processOnlyLastMissedRun($onlyLastMissed)`.
    pub fn process_only_last_missed_run(&self, only_last_missed: bool) -> &Self {
        self.state().only_last_missed = only_last_missed;
        self
    }

    /// `shouldProcessOnlyLastMissedRun()`.
    pub fn should_process_only_last_missed_run(&self) -> bool {
        self.state().only_last_missed
    }

    /// `getRecurringMessages()`.
    pub fn get_recurring_messages(&self) -> Vec<RecurringMessage> {
        self.state()
            .messages
            .iter()
            .map(|(_, m)| m.clone())
            .collect()
    }

    fn add_listener(
        &self,
        method: &str,
        event: &str,
        listener: Listener,
        priority: i64,
    ) -> Result<&Self> {
        let Some(dispatcher) = &self.dispatcher else {
            return Err(Error::logic(format!(
                "To register a listener with \"{}::{method}()\", you need to set an event dispatcher on the Schedule.",
                Self::CLASS
            )));
        };
        dispatcher
            .add_listener(event, listener, priority)
            .map_err(|e| Error::other("BadMethodCallException", e.to_string()))?;
        Ok(self)
    }

    /// `before($listener, $priority)`: a `PreRunEvent` listener.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a dispatcher.
    pub fn before(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener("before", PreRunEvent::CLASS, listener, priority)
    }

    /// `after($listener, $priority)`: a `PostRunEvent` listener.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a dispatcher.
    pub fn after(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener("after", PostRunEvent::CLASS, listener, priority)
    }

    /// `onFailure($listener, $priority)`: a `FailureEvent` listener.
    ///
    /// # Errors
    ///
    /// A `LogicException` without a dispatcher.
    pub fn on_failure(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener("onFailure", FailureEvent::CLASS, listener, priority)
    }

    /// `shouldRestart()`.
    pub fn should_restart(&self) -> bool {
        self.state().should_restart
    }

    /// `setRestart($shouldRestart)`.
    pub fn set_restart(&self, should_restart: bool) -> bool {
        self.state().should_restart = should_restart;
        should_restart
    }

    /// `$this`, as the shared schedule.
    pub fn arc(&self) -> Arc<Self> {
        self.me.upgrade().unwrap_or_else(|| {
            // Only reached while the schedule is dropped: a detached copy.
            let state = self.state();
            Arc::new_cyclic(|me| Self {
                me: me.clone(),
                dispatcher: self.dispatcher.clone(),
                state: Mutex::new(State {
                    messages: state.messages.clone(),
                    lock: state.lock.clone(),
                    cache: state.cache.clone(),
                    should_restart: state.should_restart,
                    only_last_missed: state.only_last_missed,
                }),
            })
        })
    }
}

impl ScheduleProviderInterface for Schedule {
    /// `getSchedule()`: `$this`.
    fn get_schedule(&self) -> Arc<Self> {
        self.arc()
    }
}
