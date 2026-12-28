//! Port of the `StopWorkerOn*Listener` classes: they stop the worker on a
//! condition.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger EventListener/StopWorkerOnCustomStopExceptionListener.php EventListener/StopWorkerOnFailureLimitListener.php EventListener/StopWorkerOnIdleListener.php EventListener/StopWorkerOnMemoryLimitListener.php EventListener/StopWorkerOnMessageLimitListener.php EventListener/StopWorkerOnTimeLimitListener.php

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use php2rs_compatibility_tools::value::{Value, clock};
use psr_log::{LoggerInterface, context};

use super::subscriber;
use crate::event::{WorkerMessageFailedEvent, WorkerRunningEvent, WorkerStartedEvent};
use crate::exception::{ExceptionClass, MessengerException, Result, wrapped_exceptions};

const STOP_WORKER_EXCEPTION_INTERFACE: &str =
    "Symfony\\Component\\Messenger\\Exception\\StopWorkerExceptionInterface";

type Logger = Option<Arc<dyn LoggerInterface>>;

fn invalid_argument(message: &str) -> crate::exception::Throwable {
    MessengerException::new(ExceptionClass::InvalidArgument, message).into()
}

/// `StopWorkerOnCustomStopExceptionListener`: stops the worker after a
/// `StopWorkerExceptionInterface` (also wrapped in a
/// `HandlerFailedException`).
#[derive(Debug, Default)]
pub struct StopWorkerOnCustomStopExceptionListener {
    stop: AtomicBool,
}

impl StopWorkerOnCustomStopExceptionListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnCustomStopExceptionListener";

    pub fn new() -> Self {
        Self::default()
    }

    /// `onMessageFailed($event)`.
    pub fn on_message_failed(&self, event: &WorkerMessageFailedEvent) {
        let th = event.get_throwable();
        if th.is_a(STOP_WORKER_EXCEPTION_INTERFACE) {
            self.stop.store(true, Ordering::SeqCst);
        }
        if let Some(wrapped) = wrapped_exceptions(th)
            && th.is_a(crate::exception::HandlerFailedException::CLASS)
            && wrapped
                .get_wrapped_exceptions(None, false)
                .iter()
                .any(|(_, e)| e.is_a(STOP_WORKER_EXCEPTION_INTERFACE))
        {
            self.stop.store(true, Ordering::SeqCst);
        }
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        if self.stop.load(Ordering::SeqCst) {
            event.get_worker().stop();
        }
    }
}

subscriber!(StopWorkerOnCustomStopExceptionListener, StopWorkerOnCustomStopExceptionListener::CLASS, [
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed;
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);

/// `StopWorkerOnFailureLimitListener`.
pub struct StopWorkerOnFailureLimitListener {
    maximum_number_of_failures: i64,
    logger: Logger,
    failed_messages: AtomicI64,
}

impl StopWorkerOnFailureLimitListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnFailureLimitListener";

    /// `new StopWorkerOnFailureLimitListener($maximumNumberOfFailures, $logger)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a limit of zero or less.
    pub fn new(maximum_number_of_failures: i64, logger: Logger) -> Result<Self> {
        if maximum_number_of_failures <= 0 {
            return Err(invalid_argument("Failure limit must be greater than zero."));
        }
        Ok(Self {
            maximum_number_of_failures,
            logger,
            failed_messages: AtomicI64::new(0),
        })
    }

    /// `onMessageFailed($event)`.
    pub fn on_message_failed(&self, _event: &WorkerMessageFailedEvent) {
        self.failed_messages.fetch_add(1, Ordering::SeqCst);
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        if !event.is_worker_idle()
            && self.failed_messages.load(Ordering::SeqCst) >= self.maximum_number_of_failures
        {
            self.failed_messages.store(0, Ordering::SeqCst);
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped due to limit of {count} failed message(s) is reached",
                    context([("count", Value::Int(self.maximum_number_of_failures))]),
                );
            }
        }
    }
}

subscriber!(StopWorkerOnFailureLimitListener, StopWorkerOnFailureLimitListener::CLASS, [
    WorkerMessageFailedEvent => "onMessageFailed" => on_message_failed;
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);

/// The memory a worker uses, in bytes.
pub type MemoryResolver = Box<dyn Fn() -> i64 + Send + Sync>;

/// `StopWorkerOnMemoryLimitListener`.
pub struct StopWorkerOnMemoryLimitListener {
    memory_limit: i64,
    logger: Logger,
    memory_resolver: MemoryResolver,
}

impl StopWorkerOnMemoryLimitListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnMemoryLimitListener";

    /// `new StopWorkerOnMemoryLimitListener($memoryLimit, $logger,
    /// $memoryResolver)`. PHP's default resolver is
    /// `memory_get_usage(true)`; here it is the process's resident memory
    /// (`memory-stats`), 0 where that cannot be read.
    pub fn new(memory_limit: i64, logger: Logger, memory_resolver: Option<MemoryResolver>) -> Self {
        Self {
            memory_limit,
            logger,
            memory_resolver: memory_resolver.unwrap_or_else(|| Box::new(resident_memory)),
        }
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        let used_memory = (self.memory_resolver)();
        if used_memory > self.memory_limit {
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped due to memory limit of {limit} bytes exceeded ({memory} bytes used)",
                    context([
                        ("limit", Value::Int(self.memory_limit)),
                        ("memory", Value::Int(used_memory)),
                    ]),
                );
            }
        }
    }
}

subscriber!(StopWorkerOnMemoryLimitListener, StopWorkerOnMemoryLimitListener::CLASS, [
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);

/// The resident memory of this process (`/proc/self/statm` on Linux,
/// `GetProcessMemoryInfo()` on Windows); 0 where it cannot be read.
pub(crate) fn resident_memory() -> i64 {
    memory_stats::memory_stats().map_or(0, |stats| {
        i64::try_from(stats.physical_mem).unwrap_or(i64::MAX)
    })
}

/// `StopWorkerOnMessageLimitListener`.
pub struct StopWorkerOnMessageLimitListener {
    maximum_number_of_messages: i64,
    logger: Logger,
    received_messages: AtomicI64,
}

impl StopWorkerOnMessageLimitListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnMessageLimitListener";

    /// `new StopWorkerOnMessageLimitListener($maximumNumberOfMessages, $logger)`.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a limit of zero or less.
    pub fn new(maximum_number_of_messages: i64, logger: Logger) -> Result<Self> {
        if maximum_number_of_messages <= 0 {
            return Err(invalid_argument("Message limit must be greater than zero."));
        }
        Ok(Self {
            maximum_number_of_messages,
            logger,
            received_messages: AtomicI64::new(0),
        })
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        if !event.is_worker_idle()
            && self.received_messages.fetch_add(1, Ordering::SeqCst) + 1
                >= self.maximum_number_of_messages
        {
            self.received_messages.store(0, Ordering::SeqCst);
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped due to maximum count of {count} messages processed",
                    context([("count", Value::Int(self.maximum_number_of_messages))]),
                );
            }
        }
    }
}

subscriber!(StopWorkerOnMessageLimitListener, StopWorkerOnMessageLimitListener::CLASS, [
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);

/// `StopWorkerOnIdleListener`: stops the worker when no message is
/// available.
#[derive(Default)]
pub struct StopWorkerOnIdleListener {
    logger: Logger,
}

impl std::fmt::Debug for StopWorkerOnIdleListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StopWorkerOnIdleListener")
            .finish_non_exhaustive()
    }
}

impl StopWorkerOnIdleListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnIdleListener";

    /// `new StopWorkerOnIdleListener($logger)`.
    pub const fn new(logger: Logger) -> Self {
        Self { logger }
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        if event.is_worker_idle() {
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped because no message was available",
                    Vec::new(),
                );
            }
        }
    }
}

subscriber!(StopWorkerOnIdleListener, StopWorkerOnIdleListener::CLASS, [
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);

/// `StopWorkerOnTimeLimitListener` (deprecated since symfony/messenger
/// 8.1: the `time_limit` worker option replaces it).
pub struct StopWorkerOnTimeLimitListener {
    time_limit_in_seconds: i64,
    logger: Logger,
    end_time: Mutex<f64>,
}

impl StopWorkerOnTimeLimitListener {
    pub const CLASS: &'static str =
        "Symfony\\Component\\Messenger\\EventListener\\StopWorkerOnTimeLimitListener";

    /// `new StopWorkerOnTimeLimitListener($timeLimitInSeconds, $logger)`:
    /// triggers the deprecation that PHP triggers when the class loads.
    ///
    /// # Errors
    ///
    /// An `InvalidArgumentException` for a limit of zero or less.
    pub fn new(time_limit_in_seconds: i64, logger: Logger) -> Result<Self> {
        symfony_deprecation_contracts::trigger_deprecation(
            b"symfony/messenger",
            b"8.1",
            format!(
                "\"{}\" is deprecated, use the \"time_limit\" worker option instead.",
                Self::CLASS
            )
            .as_bytes(),
        );
        if time_limit_in_seconds <= 0 {
            return Err(invalid_argument("Time limit must be greater than zero."));
        }
        Ok(Self {
            time_limit_in_seconds,
            logger,
            end_time: Mutex::new(0.0),
        })
    }

    /// `onWorkerStarted()`.
    pub fn on_worker_started(&self, _event: &WorkerStartedEvent) {
        let start_time = clock::microtime();
        #[expect(clippy::cast_precision_loss, reason = "PHP's float + int")]
        let end_time = start_time + self.time_limit_in_seconds as f64;
        *self.end_time.lock().unwrap_or_else(PoisonError::into_inner) = end_time;
    }

    /// `onWorkerRunning($event)`.
    pub fn on_worker_running(&self, event: &WorkerRunningEvent) {
        let end_time = *self.end_time.lock().unwrap_or_else(PoisonError::into_inner);
        if end_time < clock::microtime() {
            event.get_worker().stop();
            if let Some(logger) = &self.logger {
                logger.info(
                    "Worker stopped due to time limit of {timeLimit}s exceeded",
                    context([("timeLimit", Value::Int(self.time_limit_in_seconds))]),
                );
            }
        }
    }
}

subscriber!(StopWorkerOnTimeLimitListener, StopWorkerOnTimeLimitListener::CLASS, [
    WorkerStartedEvent => "onWorkerStarted" => on_worker_started;
    WorkerRunningEvent => "onWorkerRunning" => on_worker_running;
]);
