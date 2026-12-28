//! Port of Symfony\Component\Messenger\Middleware\LoggingMiddleware.php:
//! measures processing time and memory consumption, then logs whether the
//! message was handled, sent to a transport, or failed.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/messenger Middleware/LoggingMiddleware.php

use std::fmt;
use std::sync::Arc;

use php2rs_compatibility_tools::value::{Value, clock};
use psr_log::{ContextValue, LoggerInterface, context};
use symfony_clock::SharedClock;

use super::{MiddlewareInterface, StackInterface};
use crate::Envelope;
use crate::exception::{Result, ThrowableError};
use crate::stamp::SentStamp;

/// Gives the memory in use, in bytes.
pub type MemoryResolver = Arc<dyn Fn() -> i64 + Send + Sync>;

/// `LoggingMiddleware`: optional; add it at whatever position in the stack
/// suits your logging needs.
pub struct LoggingMiddleware {
    logger: Arc<dyn LoggerInterface>,
    clock: Option<SharedClock>,
    memory_resolver: MemoryResolver,
}

impl fmt::Debug for LoggingMiddleware {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LoggingMiddleware").finish_non_exhaustive()
    }
}

impl LoggingMiddleware {
    pub const CLASS: &'static str = "Symfony\\Component\\Messenger\\Middleware\\LoggingMiddleware";

    /// `new LoggingMiddleware($logger, $clock, $memoryResolver)`: the
    /// resident memory of the process by default.
    pub fn new(
        logger: Arc<dyn LoggerInterface>,
        clock: Option<SharedClock>,
        memory_resolver: Option<MemoryResolver>,
    ) -> Self {
        Self {
            logger,
            clock,
            memory_resolver: memory_resolver
                .unwrap_or_else(|| Arc::new(crate::event_listener::resident_memory)),
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "PHP's int + float")]
    fn now(&self) -> f64 {
        self.clock.as_ref().map_or_else(clock::microtime, |clock| {
            let now = clock.now();
            now.get_timestamp() as f64 + f64::from(now.get_microsecond()) / 1e6
        })
    }
}

impl MiddlewareInterface for LoggingMiddleware {
    fn debug_type(&self) -> String {
        Self::CLASS.to_owned()
    }

    fn handle(&self, envelope: Envelope, stack: &dyn StackInterface) -> Result<Envelope> {
        let mut log_context = context([(
            "class",
            Value::from(Value::Object(Arc::clone(envelope.get_message())).debug_type()),
        )]);
        let start_time = self.now();
        let start_memory = (self.memory_resolver)();

        let result = stack.next().handle(envelope, stack);

        if let Err(exception) = &result {
            log_context.push((
                "exception".to_owned(),
                ContextValue::Exception(Arc::new(ThrowableError(Arc::clone(exception)))),
            ));
        }
        let end_time = self.now();
        #[expect(clippy::cast_possible_truncation, reason = "PHP's (int) of a float")]
        let duration = ((end_time - start_time) * 1000.0).round() as i64;
        log_context.extend(context([
            ("duration_ms", Value::Int(duration)),
            (
                "memory_usage",
                Value::Int((self.memory_resolver)() - start_memory),
            ),
        ]));

        match &result {
            Err(_) => self
                .logger
                .error("Unable to handle \"{class}\" message.", log_context),
            Ok(envelope) if envelope.last(SentStamp::CLASS).is_some() => self
                .logger
                .info("\"{class}\" message sent to transport.", log_context),
            Ok(_) => self
                .logger
                .info("\"{class}\" message successfully handled.", log_context),
        }

        result
    }
}
