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

use symfony_deprecation_contracts::trigger_deprecation;
use symfony_event_dispatcher::{EventDispatcher, EventDispatcherInterface as _, Listener};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;
use symfony_lock::LockInterface;

use crate::event::{FailureEvent, PostRunEvent, PreRunEvent};
use crate::exception::{Error, Result};
use crate::generator::checkpoint::StateCache;
use crate::recurring_message::RecurringMessage;
use crate::schedule_provider_interface::ScheduleProviderInterface;

#[derive(Clone, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the two flags of the PHP class"
)]
struct State {
    messages: Vec<(String, RecurringMessage)>,
    lock: Option<Arc<dyn LockInterface>>,
    cache: Option<StateCache>,
    listeners: Option<Arc<EventDispatcher>>,
    should_restart: bool,
    only_last_missed: bool,
}

/// `Schedule`.
pub struct Schedule {
    me: Weak<Self>,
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

    /// `new Schedule($dispatcher)`: to pass a dispatcher is deprecated
    /// since Symfony 8.2, and the schedule does not use it.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the argument of the PHP constructor"
    )]
    pub fn new(dispatcher: Option<Arc<dyn EventDispatcherInterface>>) -> Arc<Self> {
        if dispatcher.is_some() {
            trigger_deprecation(
                b"symfony/scheduler",
                b"8.2",
                format!(
                    "Passing an event dispatcher to \"{}::__construct()\" is deprecated, the argument will be removed in 9.0.",
                    Self::CLASS
                )
                .as_bytes(),
            );
        }
        Self::with_state(State::default())
    }

    fn with_state(state: State) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            state: Mutex::new(state),
        })
    }

    /// `clone $schedule`: the messages, the lock, the state and a copy of
    /// the listeners.
    #[must_use]
    pub fn duplicate(&self) -> Arc<Self> {
        let mut state = self.state().clone();
        state.listeners = state.listeners.as_deref().map(|listeners| {
            let copy = EventDispatcher::new();
            for (event, listeners) in listeners.get_listeners_with_priority() {
                for (listener, priority) in listeners {
                    // an own dispatcher refuses no listener
                    copy.add_listener(&event, listener, priority).ok();
                }
            }
            Arc::new(copy)
        });
        Self::with_state(state)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `with($message, ...$messages)`: a new schedule with only these
    /// messages. Deprecated since Symfony 8.2: use [`Self::duplicate`] or
    /// [`Self::add`] on a new schedule.
    ///
    /// # Errors
    ///
    /// A `LogicException` for a message whose id is already there.
    #[expect(
        clippy::unused_self,
        reason = "the PHP method, whose schedule is not kept"
    )]
    pub fn with(&self, messages: impl IntoIterator<Item = RecurringMessage>) -> Result<Arc<Self>> {
        trigger_deprecation(
            b"symfony/scheduler",
            b"8.2",
            format!(
                "The \"{class}::with()\" method is deprecated and will be removed in 9.0, clone the schedule or use \"add()\" on a new \"{class}\" instead.",
                class = Self::CLASS
            )
            .as_bytes(),
        );

        let schedule = Self::new(None);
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

    fn add_listener(&self, event: &str, listener: Listener, priority: i64) -> Result<&Self> {
        let listeners = Arc::clone(self.state().listeners.get_or_insert_default());
        listeners
            .add_listener(event, listener, priority)
            .map_err(|e| Error::other("BadMethodCallException", e.to_string()))?;
        Ok(self)
    }

    /// `before($listener, $priority)`: a `PreRunEvent` listener.
    ///
    /// # Errors
    ///
    /// What the dispatcher of the schedule throws.
    pub fn before(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener(PreRunEvent::CLASS, listener, priority)
    }

    /// `after($listener, $priority)`: a `PostRunEvent` listener.
    ///
    /// # Errors
    ///
    /// What the dispatcher of the schedule throws.
    pub fn after(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener(PostRunEvent::CLASS, listener, priority)
    }

    /// `onFailure($listener, $priority)`: a `FailureEvent` listener.
    ///
    /// # Errors
    ///
    /// What the dispatcher of the schedule throws.
    pub fn on_failure(&self, listener: Listener, priority: i64) -> Result<&Self> {
        self.add_listener(FailureEvent::CLASS, listener, priority)
    }

    /// `getEventDispatcher()`: the dispatcher holding the listeners
    /// registered on this schedule, if any.
    pub fn get_event_dispatcher(&self) -> Option<Arc<EventDispatcher>> {
        self.state().listeners.clone()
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
            Self::with_state(self.state().clone())
        })
    }
}

impl ScheduleProviderInterface for Schedule {
    /// `getSchedule()`: `$this`.
    fn get_schedule(&self) -> Arc<Self> {
        self.arc()
    }
}
