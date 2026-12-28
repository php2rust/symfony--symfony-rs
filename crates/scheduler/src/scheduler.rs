//! Port of Symfony\Component\Scheduler\Scheduler.php: runs the schedules'
//! messages with their handlers, without Messenger.
//!
//! `stop()` may be called from a handler while `run()` goes on, so it is a
//! shared flag ([`Scheduler::stopper`]).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/scheduler Scheduler.php

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use php2rs_compatibility_tools::value::{Object, Value};
use symfony_clock::{Clock, SharedClock};
use symfony_event_dispatcher_contracts::EventDispatcherInterface;

use crate::event::{FailureEvent, PostRunEvent, PreRunEvent};
use crate::exception::{Error, Result};
use crate::generator::message_generator::MessageGenerator;
use crate::php::timestamp;
use crate::schedule::Schedule;

/// A message handler: `$handler($message)`.
pub type Handler = Arc<dyn Fn(&Object) -> Result<Value> + Send + Sync>;

/// A handle that stops a running scheduler (`$scheduler->stop()`).
#[derive(Debug, Clone, Default)]
pub struct Stopper(Arc<AtomicBool>);

impl Stopper {
    /// `stop()`.
    pub fn stop(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    fn should_stop(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// `Scheduler`.
pub struct Scheduler {
    handlers: HashMap<String, Handler>,
    generators: Vec<MessageGenerator>,
    index: usize,
    should_stop: Stopper,
    clock: SharedClock,
    dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
}

impl fmt::Debug for Scheduler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Scheduler")
            .field("handlers", &self.handlers.keys().collect::<Vec<_>>())
            .field("generators", &self.generators)
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

impl Scheduler {
    /// `new Scheduler($handlers, $schedules, $clock, $dispatcher)`:
    /// handlers by message class; the clock defaults to `new Clock()`.
    pub fn new(
        handlers: HashMap<String, Handler>,
        schedule_list: impl IntoIterator<Item = Arc<Schedule>>,
        clock: Option<SharedClock>,
        dispatcher: Option<Arc<dyn EventDispatcherInterface>>,
    ) -> Self {
        let mut scheduler = Self {
            handlers,
            generators: Vec::new(),
            index: 0,
            should_stop: Stopper::default(),
            clock: clock.unwrap_or_else(|| Arc::new(Clock::new(None, None))),
            dispatcher,
        };
        for schedule in schedule_list {
            scheduler.add_schedule(schedule);
        }
        scheduler
    }

    /// `addSchedule($schedule)`.
    pub fn add_schedule(&mut self, schedule: Arc<Schedule>) {
        let name = format!("schedule_{}", self.index);
        self.index += 1;
        let generator = MessageGenerator::new(schedule, name, Some(Arc::clone(&self.clock)), None);
        self.add_message_generator(generator);
    }

    /// `addMessageGenerator($generator)`.
    pub fn add_message_generator(&mut self, generator: MessageGenerator) {
        self.generators.push(generator);
    }

    /// The handle `stop()` goes through.
    pub fn stopper(&self) -> Stopper {
        self.should_stop.clone()
    }

    /// `stop()`.
    pub fn stop(&self) {
        self.should_stop.stop();
    }

    fn handle(&self, message: &Object) -> Result<Value> {
        match self.handlers.get(message.class()) {
            Some(handler) => handler(message),
            None => Err(Error::other("Error", "Value of type null is not callable")),
        }
    }

    /// `run($options)`: `sleep` is in microseconds (default `1e6`).
    ///
    /// # Errors
    ///
    /// What a generator or a handler throws (unless a failure listener
    /// ignores it), or a dispatcher error.
    pub fn run(&mut self, sleep: Option<f64>) -> Result<()> {
        let sleep_option = sleep.unwrap_or(1e6);
        let dispatcher = self.dispatcher.clone();

        while !self.should_stop.should_stop() {
            let start = self.clock.now();

            let mut ran = false;
            let mut generators = std::mem::take(&mut self.generators);
            let result = (|| -> Result<()> {
                for generator in &mut generators {
                    let mut messages = generator.get_messages();
                    while let Some(item) = messages.next() {
                        let (context, message) = item?;
                        let Some(dispatcher) = &dispatcher else {
                            self.handle(&message)?;
                            ran = true;
                            continue;
                        };

                        let schedule = messages.schedule();
                        let mut pre_run = PreRunEvent::new(
                            Arc::clone(&schedule),
                            context.clone(),
                            Arc::clone(&message),
                        );
                        dispatcher
                            .dispatch(&mut pre_run, None)
                            .map_err(|e| dispatch_error(&*e))?;
                        if pre_run.should_cancel(None) {
                            continue;
                        }

                        match self.handle(&message) {
                            Ok(result) => {
                                ran = true;
                                let mut post_run =
                                    PostRunEvent::new(schedule, context, message, result);
                                dispatcher
                                    .dispatch(&mut post_run, None)
                                    .map_err(|e| dispatch_error(&*e))?;
                            }
                            Err(error) => {
                                let mut failure =
                                    FailureEvent::new(schedule, context, message, error);
                                dispatcher
                                    .dispatch(&mut failure, None)
                                    .map_err(|e| dispatch_error(&*e))?;
                                if !failure.should_ignore(None) {
                                    return Err(failure.into_error());
                                }
                            }
                        }
                    }
                }
                Ok(())
            })();
            self.generators = generators;
            result?;

            if !ran {
                let elapsed = timestamp(&self.clock.now()) - timestamp(&start);
                #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) cast")]
                let wait = (sleep_option - 1e6 * elapsed) as i64;
                if 0 < wait {
                    #[expect(clippy::cast_precision_loss, reason = "PHP's int / float")]
                    let seconds = wait as f64 / 1e6;
                    self.clock
                        .sleep(seconds.into())
                        .map_err(|e| crate::trigger::periodical_trigger::date_error(&e))?;
                }
            }
        }
        Ok(())
    }
}

fn dispatch_error(error: &(dyn std::error::Error + Send + Sync)) -> Error {
    Error::other("Exception", error.to_string())
}
