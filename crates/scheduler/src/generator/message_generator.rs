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

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::Object;
use symfony_clock::{Clock, SharedClock};
use symfony_lock::LockInterface;

use super::checkpoint::Checkpoint;
use super::checkpoint_interface::CheckpointInterface;
use super::message_context::MessageContext;
use super::message_generator_interface::MessageGeneratorInterface;
use super::trigger_heap::TriggerHeap;
use crate::exception::{Error, Result};
use crate::schedule::Schedule;
use crate::schedule_provider_interface::ScheduleProviderInterface;
use crate::trigger::periodical_trigger::date_error;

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

        if let Some(schedule) = &self.schedule
            && schedule.should_restart()
        {
            self.trigger_heap = None;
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
        self.heap(&last_time, &start_time, last_index, &now)?;
        let lock = self.get_schedule().get_lock();

        Ok(Some(Running {
            checkpoint,
            now,
            last_time,
            last_index,
            lock,
            current: None,
        }))
    }

    fn heap(
        &mut self,
        time: &DateTimeImmutable,
        start_time: &DateTimeImmutable,
        last_index: i64,
        now: &DateTimeImmutable,
    ) -> Result<()> {
        if let Some(heap) = &self.trigger_heap
            && heap.time <= *time
        {
            return Ok(());
        }

        let mut heap = TriggerHeap::new(time.clone());

        // On the very first heap build of this instance (a new process
        // picking up a checkpoint that already yielded part of the
        // messages due at `time`), probe one microsecond before `time` so
        // triggers, whose getNextRunDate() is strictly-after, give again
        // the entries due at exactly `time`. The skip logic of the loop
        // then filters out the indexes already given. Later rebuilds come
        // after a full yield-then-advance cycle, so probing `time` again
        // would give entries already advanced past.
        let probe_time = if !self.heap_initialized && last_index >= 0 {
            time.set_timezone(&DateTimeZone::utc())
                .modify("-1 microsecond")
                .map_err(|e| date_error(&e))?
                .set_timezone(&time.get_timezone())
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
                stateful.continue_from(start_time);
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
            added_at.insert(id, added.clone());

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
    time: DateTimeImmutable,
    index: usize,
}

/// The loop state of `getMessages()`.
struct Running {
    checkpoint: Arc<dyn CheckpointInterface>,
    now: DateTimeImmutable,
    last_time: DateTimeImmutable,
    last_index: i64,
    lock: Option<Arc<dyn LockInterface>>,
    current: Option<Current>,
}

impl Running {
    /// The `finally` block after a run: `true` when the lock was lost.
    fn finish(&self, current: &Current) -> Result<bool> {
        // When the lock expired during the run and another worker
        // acquired it, that worker continues from the checkpoint.
        let lock_lost = match &self.lock {
            Some(lock) if lock.is_expired() => !self.checkpoint.acquire(&self.now)?,
            _ => false,
        };
        if !lock_lost {
            self.checkpoint.save(
                &current.time,
                i64::try_from(current.index).unwrap_or(i64::MAX),
            )?;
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

    /// One step of the loop: `Ok(true)` to go on, `Ok(false)` when the
    /// generator returned.
    fn step(&mut self, running: &mut Running) -> Result<bool> {
        if let Some(current) = &running.current {
            // The run's messages are used up: the `finally` block.
            let lock_lost = running.finish(current)?;
            running.current = None;
            return Ok(!lock_lost);
        }

        let generator = &mut *self.generator;
        let due = generator
            .trigger_heap
            .as_ref()
            .and_then(TriggerHeap::top)
            .is_some_and(|top| top.time <= running.now);
        if !due {
            generator.wait_until = generator
                .trigger_heap
                .as_ref()
                .and_then(TriggerHeap::top)
                .map(|top| top.time.clone());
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
            time = running.last_time.clone();
            give = false;
        } else if time == running.last_time
            && i64::try_from(index).unwrap_or(i64::MAX) <= running.last_index
        {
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

            if let Some(heap) = generator.trigger_heap.as_mut() {
                heap.insert(next_time.clone(), index, recurring_message.clone());
            }

            if *next_time <= running.now
                && generator
                    .get_schedule()
                    .should_process_only_last_missed_run()
            {
                give = false;
            }
        }

        if give {
            let context =
                MessageContext::new(generator.name.clone(), id, trigger, time.clone(), next_time);
            let messages = recurring_message.get_messages(&context).into_iter();
            running.current = Some(Current {
                context,
                messages,
                time,
                index,
            });
        }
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
                    if let Some(current) = running.current.as_mut()
                        && let Some(message) = current.messages.next()
                    {
                        let context = current.context.clone();
                        self.phase = Phase::Loop(running);
                        return Some(Ok((context, message)));
                    }
                    match self.step(&mut running) {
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
        if let Phase::Loop(running) = &self.phase
            && let Some(current) = &running.current
        {
            // An exception thrown while PHP destroys a generator has no
            // caller to reach here; the state stays as it was.
            let _ = running.finish(current);
        }
    }
}
