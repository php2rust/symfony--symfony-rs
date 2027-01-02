//! Port of Symfony\Component\Scheduler\Generator\MessageGenerator.php: the
//! messages of a schedule that are due, with their context.
//!
//! PHP's `getMessages()` is a generator. Here it is [`GeneratedMessages`],
//! an iterator that does the same steps lazily: nothing runs before the
//! first `next()`, and the generator's `finally` block (check the lock,
//! save the checkpoint) runs when a run's messages are used up, or when
//! the iterator is dropped in the middle of a run, as PHP runs it when a
//! suspended generator is destroyed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Generator/MessageGenerator.php

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::{Key, Object, PhpArray, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_lock::LockInterface;

use super::checkpoint::Checkpoint;
use super::checkpoint_interface::CheckpointInterface;
use super::message_context::MessageContext;
use super::message_generator_interface::MessageGeneratorInterface;
use super::trigger_heap::TriggerHeap;
use crate::exception::{Error, Result};
use crate::recurring_message::RecurringMessage;
use crate::schedule::Schedule;
use crate::schedule_provider_interface::ScheduleProviderInterface;
use crate::trigger::message_provider_interface::Messages;
use crate::trigger::periodical_trigger::date_error;
use crate::trigger::static_message_provider::StaticMessageProvider;

/// `MessageGenerator`.
pub struct MessageGenerator {
    schedule_provider: Arc<dyn ScheduleProviderInterface>,
    name: String,
    clock: SharedClock,
    checkpoint: Option<Arc<dyn CheckpointInterface>>,
    schedule: Option<Arc<Schedule>>,
    trigger_heap: Option<TriggerHeap>,
    heap_initialized: bool,
    added_at: HashMap<String, Option<DateTimeImmutable>>,
    wait_until: Option<DateTimeImmutable>,
}

impl fmt::Debug for MessageGenerator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessageGenerator")
            .field("name", &self.name)
            .field("checkpoint", &self.checkpoint)
            .field("schedule", &self.schedule)
            .field("wait_until", &self.wait_until)
            .finish_non_exhaustive()
    }
}

/// `new \DateTimeImmutable('@0')`.
fn epoch() -> DateTimeImmutable {
    DateTimeImmutable::create_from_timestamp(0).unwrap_or_else(|_| DateTimeImmutable::now())
}

impl MessageGenerator {
    /// `MessageGenerator::class`.
    pub const CLASS: &'static str = "Symfony\\Component\\Scheduler\\Generator\\MessageGenerator";

    /// `new MessageGenerator($scheduleProvider, $name, $clock, $checkpoint)`;
    /// the clock defaults to `new Clock()`.
    pub fn new(
        schedule_provider: Arc<dyn ScheduleProviderInterface>,
        name: impl Into<String>,
        clock: Option<SharedClock>,
        checkpoint: Option<Arc<dyn CheckpointInterface>>,
    ) -> Self {
        Self {
            schedule_provider,
            name: name.into(),
            clock: clock.unwrap_or_else(|| Arc::new(Clock::new(None, None))),
            checkpoint,
            schedule: None,
            trigger_heap: None,
            heap_initialized: false,
            added_at: HashMap::new(),
            wait_until: Some(epoch()),
        }
    }

    /// The generator's name (`$name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The generator's clock (`$clock`).
    pub const fn clock(&self) -> &SharedClock {
        &self.clock
    }

    /// `getMessages()`: the due messages, as `(context, message)` pairs.
    /// An error ends the iteration.
    pub fn get_messages(&mut self) -> GeneratedMessages<'_> {
        GeneratedMessages {
            generator: self,
            phase: Phase::Start,
        }
    }

    /// `getSchedule()`.
    pub fn get_schedule(&mut self) -> Arc<Schedule> {
        Arc::clone(
            self.schedule
                .get_or_insert_with(|| self.schedule_provider.get_schedule()),
        )
    }

    fn checkpoint(&mut self) -> Arc<dyn CheckpointInterface> {
        if let Some(checkpoint) = &self.checkpoint {
            return Arc::clone(checkpoint);
        }
        let schedule = self.get_schedule();
        let checkpoint: Arc<dyn CheckpointInterface> = Arc::new(Checkpoint::new(
            format!("scheduler_checkpoint_{}", self.name),
            schedule.get_lock(),
            schedule.get_state(),
        ));
        self.checkpoint = Some(Arc::clone(&checkpoint));
        checkpoint
    }

    /// The first steps of `getMessages()`, up to the loop: `None` when
    /// nothing is due yet or another worker holds the lock.
    fn start(&mut self) -> Result<Option<Running>> {
        let checkpoint = self.checkpoint();

        let mut previous_heap = None;
        if let Some(schedule) = &self.schedule
            && schedule.should_restart()
        {
            previous_heap = self.trigger_heap.take();
            self.wait_until = Some(epoch());
            schedule.set_restart(false);
        }

        let Some(wait_until) = &self.wait_until else {
            return Ok(None);
        };
        let now = self.clock.now();
        if *wait_until > now || !checkpoint.acquire(&now)? {
            return Ok(None);
        }

        let start_time = checkpoint.from();
        // The checkpoint has the timezone of the last run, and triggers
        // without one use the timezone of the date they get.
        let last_time = checkpoint.time().set_timezone(&now.get_timezone());
        let last_index = checkpoint.index();
        let done = checkpoint.progress().unwrap_or_else(|| {
            // All runs that were due at the checkpoint are done, or an
            // older version only saved the index of the last one.
            let mut done = PhpArray::new();
            for (index, recurring_message) in self
                .get_schedule()
                .get_recurring_messages()
                .iter()
                .enumerate()
            {
                if i64::try_from(index).unwrap_or(i64::MAX) <= last_index {
                    done.insert(recurring_message.get_id(), Value::Bool(true));
                }
            }
            done
        });

        let checkpoint_time = CheckpointTime {
            last: &last_time,
            start: &start_time,
            index: last_index,
            done: &done,
        };
        self.heap(&checkpoint_time, &now, previous_heap)?;
        let lock = self.get_schedule().get_lock();

        Ok(Some(Running {
            checkpoint,
            now,
            last_time,
            last_index,
            done,
            lock,
            current: None,
        }))
    }

    fn heap(
        &mut self,
        checkpoint: &CheckpointTime<'_>,
        now: &DateTimeImmutable,
        previous_heap: Option<TriggerHeap>,
    ) -> Result<()> {
        let time = checkpoint.last;
        if let Some(heap) = &self.trigger_heap
            && heap.time <= *time
        {
            return Ok(());
        }

        let mut heap = TriggerHeap::new(time.clone());
        let mut pending = HashSet::new();

        if let Some(mut previous_heap) = previous_heap {
            while previous_heap.top().is_some_and(|top| top.time == *time) {
                let Some(entry) = previous_heap.extract() else {
                    break;
                };
                let id = entry.message.get_id();
                if !is_done(checkpoint.done, &id) {
                    pending.insert(id);
                }
            }
        }

        // On startup, probe just before the checkpoint to recover
        // unfinished runs.
        let probe_time = if !self.heap_initialized && checkpoint.index >= 0 {
            just_before(time)?
        } else {
            time.clone()
        };
        let rebuilt = self.heap_initialized;
        self.heap_initialized = true;
        let mut added_at = HashMap::new();

        for (index, recurring_message) in self
            .get_schedule()
            .get_recurring_messages()
            .into_iter()
            .enumerate()
        {
            let trigger = recurring_message.get_trigger();
            let id = recurring_message.get_id();

            if let Some(stateful) = trigger.as_stateful() {
                stateful.continue_from(checkpoint.start);
            }

            // A message added to a running schedule starts from the time
            // it was added: its earlier runs were never due.
            let added = if rebuilt {
                self.added_at
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| Some(now.clone()))
            } else {
                None
            };
            let is_pending = pending.contains(&id);
            added_at.insert(id, added.clone());

            if is_pending {
                heap.insert(time.clone(), index, recurring_message);
                continue;
            }

            let from = match &added {
                Some(added) if *added > probe_time => added,
                _ => &probe_time,
            };
            let Some(next_time) = trigger.get_next_run_date(from)? else {
                continue;
            };

            heap.insert(next_time, index, recurring_message);
        }

        self.added_at = added_at;
        self.trigger_heap = Some(heap);
        Ok(())
    }

    /// `$heap->insert([$time, $index, $recurringMessage])`.
    fn schedule_run(&mut self, time: DateTimeImmutable, index: usize, message: RecurringMessage) {
        if let Some(heap) = self.trigger_heap.as_mut() {
            heap.insert(time, index, message);
        }
    }

    /// `$heap->top()[0]`, `None` when the heap is empty.
    fn next_run(&self) -> Option<&DateTimeImmutable> {
        self.trigger_heap
            .as_ref()
            .and_then(TriggerHeap::top)
            .map(|top| &top.time)
    }
}

/// What the checkpoint says about the last run.
struct CheckpointTime<'a> {
    last: &'a DateTimeImmutable,
    start: &'a DateTimeImmutable,
    index: i64,
    done: &'a PhpArray,
}

/// `true === ($done[$id] ?? null)`.
fn is_done(done: &PhpArray, id: &str) -> bool {
    matches!(done.get(&Key::from(id)), Some(Value::Bool(true)))
}

/// `justBefore($time)`: one microsecond earlier.
fn just_before(time: &DateTimeImmutable) -> Result<DateTimeImmutable> {
    Ok(time
        .set_timezone(&DateTimeZone::utc())
        .modify("-1 microsecond")
        .map_err(|e| date_error(&e))?
        .set_timezone(&time.get_timezone()))
}

impl MessageGeneratorInterface for MessageGenerator {
    fn messages(&mut self) -> Box<dyn Iterator<Item = Result<(MessageContext, Object)>> + '_> {
        Box::new(self.get_messages())
    }
}

/// The run whose messages are being given.
struct Current {
    context: MessageContext,
    messages: Box<dyn Iterator<Item = Object> + Send>,
    message: RecurringMessage,
    index: usize,
    /// `$sent`: how many messages of the run were given.
    sent: usize,
    /// `$size`: how many messages the run has, 0 when that is not known.
    size: usize,
}

/// The loop state of `getMessages()`.
struct Running {
    checkpoint: Arc<dyn CheckpointInterface>,
    now: DateTimeImmutable,
    last_time: DateTimeImmutable,
    last_index: i64,
    /// `$done`: what was done at `last_time`, by recurring message id.
    done: PhpArray,
    lock: Option<Arc<dyn LockInterface>>,
    current: Option<Current>,
}

impl Running {
    /// Whether the lock expired and another worker did the run: it holds
    /// the lock, or `taken` says so of how the order of the checkpoint
    /// compares with the run.
    fn lock_lost(&self, current: &Current, taken: fn(Ordering) -> bool) -> Result<bool> {
        if !self.lock.as_ref().is_some_and(|lock| lock.is_expired()) {
            return Ok(false);
        }
        if !self.checkpoint.acquire(&self.now)? {
            return Ok(true);
        }
        let index = i64::try_from(current.index).unwrap_or(i64::MAX);
        Ok(self
            .checkpoint
            .time()
            .partial_cmp(&current.context.triggered_at)
            .map(|order| order.then_with(|| self.checkpoint.index().cmp(&index)))
            .is_some_and(taken))
    }

    /// The `finally` block after a run: `true` when the lock was lost.
    fn finish(
        &mut self,
        generator: &mut MessageGenerator,
        current: Current,
        lock_lost: bool,
    ) -> Result<bool> {
        // When the lock expired during the run and another worker
        // acquired it, that worker continues from the checkpoint.
        let lock_lost = lock_lost || self.lock_lost(&current, Ordering::is_gt)?;
        let id = current.context.id.as_str();
        let time = &current.context.triggered_at;
        let is_done = current.sent >= current.size;
        self.done.insert(
            id,
            if is_done {
                Value::Bool(true)
            } else {
                Value::Int(i64::try_from(current.sent).unwrap_or(i64::MAX))
            },
        );
        let is_last = generator.next_run().is_none_or(|next| next > time);
        if lock_lost || !is_done {
            generator.schedule_run(time.clone(), current.index, current.message);
        } else if let Some(next_time) = &current.context.next_trigger_at {
            generator.schedule_run(next_time.clone(), current.index, current.message);
        }
        if !lock_lost {
            // The index of the messages can change with the next
            // deployment, so it does not tell which ones are left.
            if is_last && is_done {
                self.checkpoint.save(time, i64::MAX)?;
            } else {
                self.checkpoint.save_progress(
                    time,
                    i64::try_from(current.index).unwrap_or(i64::MAX),
                    Some(&self.done),
                )?;
            }
        }
        Ok(lock_lost)
    }
}

enum Phase {
    Start,
    Loop(Box<Running>),
    Done,
}

/// The iterator `MessageGenerator::getMessages()` gives.
pub struct GeneratedMessages<'a> {
    generator: &'a mut MessageGenerator,
    phase: Phase,
}

impl fmt::Debug for GeneratedMessages<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeneratedMessages")
            .field("generator", &self.generator)
            .finish_non_exhaustive()
    }
}

impl GeneratedMessages<'_> {
    /// `$generator->getSchedule()`.
    pub fn schedule(&mut self) -> Arc<Schedule> {
        self.generator.get_schedule()
    }

    /// The next message of the current run, `None` after the run's
    /// `finally` block; `false` there when the generator returns.
    fn advance(
        &mut self,
        running: &mut Running,
        mut current: Current,
    ) -> Result<std::result::Result<(MessageContext, Object), bool>> {
        let mut lock_lost = false;
        if let Some(message) = current.messages.next() {
            match running.lock_lost(&current, Ordering::is_ge) {
                Ok(false) => {
                    current.sent += 1;
                    let context = current.context.clone();
                    running.current = Some(current);
                    return Ok(Ok((context, message)));
                }
                Ok(true) => lock_lost = true,
                Err(error) => {
                    // The `finally` block runs, and can throw its own.
                    running.finish(self.generator, current, false)?;
                    return Err(error);
                }
            }
        }
        let lock_lost = running.finish(self.generator, current, lock_lost)?;
        Ok(Err(!lock_lost))
    }

    /// One step of the loop: `Ok(true)` to go on, `Ok(false)` when the
    /// generator returned.
    fn step(&mut self, running: &mut Running) -> Result<bool> {
        let generator = &mut *self.generator;
        if generator.next_run().is_none_or(|next| *next > running.now) {
            generator.wait_until = generator.next_run().cloned();
            running
                .checkpoint
                .release(&running.now, generator.wait_until.as_ref())?;
            return Ok(false);
        }
        let Some(entry) = generator
            .trigger_heap
            .as_mut()
            .and_then(TriggerHeap::extract)
        else {
            return Ok(false);
        };
        let recurring_message = entry.message;
        let index = entry.index;
        let mut time = entry.time;
        let id = recurring_message.get_id();
        let trigger = Arc::clone(recurring_message.get_trigger());
        let mut give = true;

        if time < running.last_time {
            // Another worker did these runs, but it might have left some
            // of the ones that are due at the checkpoint.
            time = if 0 <= running.last_index {
                just_before(&running.last_time)?
            } else {
                running.last_time.clone()
            };
            give = false;
        } else if time > running.last_time {
            running.last_time = time.clone();
            running.done = PhpArray::new();
        } else if is_done(&running.done, &id) {
            give = false;
        }

        let next_time = trigger.get_next_run_date(&time)?;
        if let Some(next_time) = &next_time {
            if *next_time <= time {
                return Err(Error::logic(format!(
                    "The \"{}\" trigger does not move the run date forward. Its \"getNextRunDate()\" method must return a date strictly after the given one.",
                    trigger.to_php_string()
                )));
            }

            if *next_time <= running.now
                && generator
                    .get_schedule()
                    .should_process_only_last_missed_run()
            {
                give = false;
            }
        }

        if !give {
            if let Some(next_time) = next_time {
                generator.schedule_run(next_time, index, recurring_message);
            }
            return Ok(true);
        }

        let sent = match running.done.get(&Key::from(id.as_str())) {
            Some(Value::Int(sent)) => usize::try_from(*sent).unwrap_or(0),
            _ => 0,
        };
        let context = MessageContext::new(generator.name.clone(), id, trigger, time, next_time);
        let mut messages = recurring_message.get_messages(&context);
        let mut size = 0;
        // Other providers might not return the same messages after a
        // restart.
        if let Messages::List(list) = &mut messages
            && recurring_message
                .get_provider()
                .downcast_ref::<StaticMessageProvider>()
                .is_some()
        {
            size = list.len();
            list.drain(..sent.min(size));
        }
        running.current = Some(Current {
            context,
            messages: messages.into_iter(),
            message: recurring_message,
            index,
            sent,
            size,
        });
        Ok(true)
    }
}

impl Iterator for GeneratedMessages<'_> {
    type Item = Result<(MessageContext, Object)>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            match std::mem::replace(&mut self.phase, Phase::Done) {
                Phase::Done => return None,
                Phase::Start => match self.generator.start() {
                    Ok(Some(running)) => self.phase = Phase::Loop(Box::new(running)),
                    Ok(None) => return None,
                    Err(error) => return Some(Err(error)),
                },
                Phase::Loop(mut running) => {
                    let go_on = match running.current.take() {
                        Some(current) => match self.advance(&mut running, current) {
                            Ok(Ok(message)) => {
                                self.phase = Phase::Loop(running);
                                return Some(Ok(message));
                            }
                            Ok(Err(go_on)) => Ok(go_on),
                            Err(error) => Err(error),
                        },
                        None => self.step(&mut running),
                    };
                    match go_on {
                        Ok(true) => self.phase = Phase::Loop(running),
                        Ok(false) => return None,
                        Err(error) => return Some(Err(error)),
                    }
                }
            }
        }
    }
}

impl Drop for GeneratedMessages<'_> {
    /// A generator destroyed while suspended in a run runs its `finally`
    /// block.
    fn drop(&mut self) {
        if let Phase::Loop(running) = &mut self.phase
            && let Some(current) = running.current.take()
        {
            // An exception thrown while PHP destroys a generator has no
            // caller to reach here; the state stays as it was.
            let _ = running.finish(self.generator, current, false);
        }
    }
}
